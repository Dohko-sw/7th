use super::*;
use crate::homes::page::{Desk, desk};
use seventh_house::base64;
use seventh_house::page::{FromPage, Mode, Said};
use seventh_house::plan::{Plan, Stash};
use seventh_house::talk::{self, Id, Key, Put, StashGet, StashPage, StashTake, VOID, What};
use seventh_proto::phone::{Call, Says};
use seventh_proto::roster::Ask;
use seventh_proto::Pose;
use serde_json::{Value, json};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PISTOL: u32 = 0x362C_337E;
const KIT: u32 = 0xD280_1C3F;

pub(super) struct Player {
    pub g: FakeGame,
    pub m: Machine,
    pub shared: Arc<Mutex<Shared>>,
    pub tx: Sender<Outgoing>,
    /// Said by the client to its page.
    pub told: String,
}

impl Player {
    pub fn until(&mut self, what: &str, is: &mut dyn FnMut(&Player) -> bool) {
        let begin = Instant::now();
        while !is(self) {
            let last = &self.told[self.told.len().saturating_sub(900)..];
            assert!(begin.elapsed() < Duration::from_secs(15), "{what}: {:?} at {:?}, {:?}, {last}", self.m.phase, self.g.coords[&self.g.player.unwrap()], self.g.weapons);
            let net = self.shared.lock().unwrap().clone();
            self.g.frame += 1;
            let mut out = Vec::new();
            self.m.step(&mut self.g, crate::now_ms(), &net, &mut out);
            out.into_iter().for_each(|o| self.tx.send(o).unwrap());
            for t in desk().take_out() {
                if let larp_phone::Tell::Say(s) = t {
                    self.told = std::mem::take(&mut self.told) + &s + "\n";
                }
            }
            std::thread::sleep(Duration::from_millis(16));
        }
    }

    /// What the client answers the page's message.
    pub fn page(&mut self, n: u32, what: FromPage) -> Result<Value, String> {
        desk().hear(&serde_json::to_string(&Said { n, what }).unwrap(), &mut 0);
        let mut answer = None;
        self.until("an answer for the page", &mut |p| {
            let mut all = p.told.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok());
            answer = all.find(|v| v["n"] == n);
            answer.is_some()
        });
        let v = answer.unwrap();
        v["error"].as_str().map_or(Ok(v["answer"].clone()), |e| Err(e.to_string()))
    }

    fn put(&mut self, n: u32, what: Value) -> Result<Value, String> {
        self.page(n, FromPage::StashPut { what })
    }

    fn take(&mut self, n: u32, what: Value) -> Result<Value, String> {
        self.page(n, FromPage::StashTake { what })
    }

    /// The page's last word on the storage: kits on the player, kits and pistols stored.
    fn sees(&self) -> Option<(i64, i64, i64)> {
        let last = self.told.lines().rev().find(|l| l.starts_with("{\"push\":\"stash\""))?;
        let v: Value = serde_json::from_str(last).unwrap();
        let n = |side: &str, hash: u32| v["stash"][side].as_array().unwrap().iter().filter(|g| g["hash"] == hash).map(|g| g["n"].as_i64().unwrap()).sum();
        Some((n("me", KIT), n("there", KIT), n("there", PISTOL)))
    }

    fn kits(&self) -> i64 {
        self.g.bag.as_ref().unwrap().stacks.iter().filter(|s| s.0 == KIT).map(|s| s.2).sum()
    }
}

/// What a client says by itself, without a game behind it.
pub(super) fn raw(shared: &Mutex<Shared>, tx: &Sender<Outgoing>, number: u32, route: &str, body: &impl serde::Serialize) -> Result<Value, String> {
    tx.send(Outgoing::Home(Call { number, route: route.into(), body: serde_json::to_string(body).unwrap() })).unwrap();
    let begin = Instant::now();
    loop {
        let found: Option<Says> = shared.lock().unwrap().homes.iter().map(|s| &s.1).find(|s| s.number == number).cloned();
        if let Some(s) = found {
            return if s.ok { Ok(serde_json::from_str(&s.body).unwrap()) } else { Err(s.body) };
        }
        assert!(begin.elapsed() < Duration::from_secs(10), "{route} is not answered");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The storage of a home over a real server, an owner and one with a double of the keys:
/// `SEVENTH_TEST_SERVER=127.0.0.1:port SEVENTH_TEST_ADMIN="<ticket> <character>"`, and the other
/// in `SEVENTH_TEST_OTHER`, on a new database.
#[test]
#[ignore]
fn a_storage_over_a_server() {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let server = env("SEVENTH_TEST_SERVER");
    let (admin, other) = (env("SEVENTH_TEST_ADMIN"), env("SEVENTH_TEST_OTHER"));
    let who = |s: &str| {
        let (ticket, id) = s.trim().split_once(' ').unwrap();
        (Config { server: server.clone(), token: crate::config::parse_token(Some(ticket)).unwrap(), ..cfg() }, id.parse::<i64>().unwrap())
    };
    let ((ana_cfg, ana_id), (beto_cfg, beto_id)) = (who(&admin), who(&other));
    let join = || {
        *desk() = Desk::new();
        let (shared, tx) = crate::net::start(&ana_cfg).unwrap();
        let mut g = world(&[]);
        g.bag = Some(Default::default());
        let mut p = Player { g, m: Machine::new(&ana_cfg), shared, tx, told: String::new() };
        p.g.loaded_models.extend([seventh_proto::wardrobe::JASON, seventh_proto::wardrobe::LUCIA]);
        p.m.homes.scene = Some(crate::house::scene::tests::fake().0);
        p.until("welcomed", &mut |p| p.shared.lock().unwrap().state.is_welcomed());
        p.tx.send(Outgoing::Ask { number: 1, ask: Ask::Play { id: ana_id } }).unwrap();
        desk().ready = true;
        p.until("freeroam", &mut |p| p.m.phase == Phase::Freeroam && p.m.body.settled());
        p
    };
    let kept = |p: &mut Player| p.until("kept", &mut |p| p.m.things.is_settled(ana_id) && p.m.sender.of(ana_id).is_none());
    let void = |p: &Player| (p.g.coords[&p.g.player.unwrap()][0] - VOID[0]).abs() < 100.0;

    let mut p = join();
    p.until("an administrator", &mut |_| crate::homes::is_admin());
    let mut plan = Plan::default();
    plan.stashes = vec![Stash { at: [plan.entry[0], plan.entry[1] + 300] }];
    let data = plan.write();
    let put = Put { what: What::Shell { id: 0, name: "Studio".into() }, at: 0, of: data.len(), data: base64::encode(&data) };
    assert_eq!(raw(&p.shared, &p.tx, 900_001, talk::PUT, &put).unwrap()["id"], 1);
    desk().hear(&serde_json::to_string(&Said { n: 0, what: FromPage::ShellPlace { id: 1 } }).unwrap(), &mut 0);
    p.until("the form", &mut |_| desk().mode() == Mode::HomeEdit);
    p.page(2, FromPage::HomeSave { id: 0, shell: 1, name: "Le Phare".into(), about: String::new(), price: 500, here: true, base: false, tier: None, rent: None, sale: None, block: None }).unwrap();
    let door = p.g.coords[&p.g.player.unwrap()];
    p.until("for sale", &mut |_| desk().offer.is_some());
    p.page(3, FromPage::HomeBuy { id: 1, card: true }).unwrap();
    kept(&mut p);
    p.g.weapons.insert(PISTOL, 24);
    p.g.bag.as_mut().unwrap().stacks.push((KIT, 7, 5));
    p.until("told", &mut |p| p.shared.lock().unwrap().things_kept.is_some_and(|k| k.1));
    kept(&mut p);
    desk().hear(&serde_json::to_string(&Said { n: 0, what: FromPage::HomeEnter { id: 1 } }).unwrap(), &mut 0);
    p.until("in it", &mut |p| void(p) && desk().offer.as_deref() == Some("Sortir"));

    let to_the_point = |p: &mut Player| {
        let me = p.g.player.unwrap();
        p.g.coords.get_mut(&me).unwrap()[1] += 3.0;
        p.until("the prompt", &mut |_| desk().offer.as_deref() == Some("Ouvrir le stockage"));
        for held in [false, true, false] {
            let _ = desk().act(held, b'E', true);
        }
        p.until("the screen", &mut |p| desk().mode() == Mode::Stash && p.sees().is_some());
    };
    to_the_point(&mut p);
    assert_eq!(p.sees(), Some((5, 0, 0)));
    p.put(10, json!({ "item": KIT, "n": 3 })).unwrap();
    p.until("three less", &mut |p| p.kits() == 2 && p.sees() == Some((2, 3, 0)));
    p.put(11, json!({ "weapon": PISTOL })).unwrap();
    p.until("off the body", &mut |p| p.g.weapons.is_empty() && p.sees() == Some((2, 3, 1)));
    assert_eq!(p.put(12, json!({ "item": KIT, "n": 3 })), Err("tu n'en as que 2".into()));

    // The other one: a stranger, then with a double of the keys.
    let (theirs, tx) = crate::net::start(&beto_cfg).unwrap();
    let wait = |is: &dyn Fn(&Shared) -> bool| {
        let begin = Instant::now();
        while !is(&theirs.lock().unwrap()) {
            assert!(begin.elapsed() < Duration::from_secs(10), "the other one");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    wait(&|s| s.state.is_welcomed());
    tx.send(Outgoing::Ask { number: 1, ask: Ask::Play { id: beto_id } }).unwrap();
    wait(&|s| s.playing.as_ref().is_some_and(|c| c.id == beto_id));
    let stand = |at: [f32; 3]| {
        tx.send(Outgoing::Move(Pose { pos: at, ..Pose::default() })).unwrap();
        std::thread::sleep(Duration::from_millis(300));
    };
    stand(door);
    raw(&theirs, &tx, 1, talk::HELLO, &json!({})).unwrap();
    assert!(raw(&theirs, &tx, 2, talk::STASH, &StashGet::START).is_err());
    raw(&p.shared, &p.tx, 900_002, talk::KEY_GIVE, &Key { home: 1, who: "Beto".into() }).unwrap();
    raw(&theirs, &tx, 3, talk::ENTER, &Id { id: 1 }).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    stand([VOID[0], VOID[1], VOID[2] + 1.0]);
    let page: StashPage = serde_json::from_value(raw(&theirs, &tx, 4, talk::STASH, &StashGet::START).unwrap()).unwrap();
    assert_eq!((&page.items[..], page.weapons.len(), page.take), (&[(KIT, 3)][..], 1, true));

    // What they take goes from the screen that is open, and is not there for its owner any more.
    raw(&theirs, &tx, 5, talk::STASH_TAKE, &StashTake::Item { item: KIT, n: 2 }).unwrap();
    p.until("the screen follows", &mut |p| p.sees() == Some((2, 1, 1)));
    assert_eq!(p.take(13, json!({ "item": KIT, "n": 3 })), Err("il n'en reste que 1".into()));
    let id = page.weapons[0].0;
    raw(&theirs, &tx, 6, talk::STASH_TAKE, &StashTake::Weapon { id }).unwrap();
    assert_eq!(p.take(14, json!({ "id": id })), Err("quelqu'un l'a déjà pris".into()));
    p.until("the list again", &mut |p| p.sees() == Some((2, 1, 0)));
    assert!(p.g.weapons.is_empty() && p.kits() == 2);

    // Taken, and gone at once: the next game has it, once.
    p.take(15, json!({ "item": KIT, "n": 1 })).unwrap();
    p.tx.send(Outgoing::Bye).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    let mut p = join();
    p.until("given back", &mut |p| p.kits() == 3);
    kept(&mut p);
    // In what is behind the door it was left, or in front of it.
    if !void(&p) {
        p.until("the door", &mut |_| desk().offer.is_some());
        desk().hear(&serde_json::to_string(&Said { n: 0, what: FromPage::HomeEnter { id: 1 } }).unwrap(), &mut 0);
    }
    p.until("in it", &mut |p| void(p) && desk().offer.as_deref() == Some("Sortir"));
    to_the_point(&mut p);
    assert_eq!(p.sees(), Some((3, 0, 0)));
    p.put(16, json!({ "item": KIT, "n": 3 })).unwrap();
    p.until("all of it in", &mut |p| p.kits() == 0 && p.sees() == Some((0, 3, 0)));
    raw(&p.shared, &p.tx, 900_003, talk::HOME_DELETE, &Id { id: 1 }).expect("an administrator deletes any home");
    p.until("put out of it", &mut |p| !void(p));
    for tx in [&p.tx, &tx] {
        tx.send(Outgoing::Bye).unwrap();
    }
    std::thread::sleep(Duration::from_millis(200));
}
