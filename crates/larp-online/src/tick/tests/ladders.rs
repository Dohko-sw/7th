use super::stash::{Player, raw};
use super::*;
use crate::homes::page::{Desk, desk};
use seventh_house::base64;
use seventh_house::page::{FromPage, Mode, Said};
use seventh_house::plan::{Flight, Plan, Stair};
use seventh_house::talk::{self, Id, Key, Put, VOID, What};
use seventh_proto::roster::Ask;
use seventh_proto::{F_CLIMB, Pose};
use serde_json::json;
use std::time::{Duration, Instant};

const BODY: f32 = 1.0;
const UP: f32 = 3.05;

/// A ladder in a home over a real server: one climbs it, and the other is told of it all the way;
/// then the other does, and their copy hangs where they are. As [`super::stash`], on a new database.
#[test]
#[ignore]
fn a_ladder_over_a_server() {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let server = env("SEVENTH_TEST_SERVER");
    let who = |name: &str| {
        let s = env(name);
        let (ticket, id) = s.trim().split_once(' ').unwrap();
        (Config { server: server.clone(), token: crate::config::parse_token(Some(ticket)).unwrap(), ..cfg() }, id.parse::<i64>().unwrap())
    };
    let ((ana_cfg, ana_id), (beto_cfg, beto_id)) = (who("SEVENTH_TEST_ADMIN"), who("SEVENTH_TEST_OTHER"));
    *desk() = Desk::new();
    let (shared, tx) = crate::net::start(&ana_cfg).unwrap();
    let mut g = world(&[]);
    g.bag = Some(Default::default());
    let mut p = Player { g, m: Machine::new(&ana_cfg), shared, tx, told: String::new() };
    p.g.loaded_models.extend([seventh_proto::wardrobe::MAN, seventh_proto::wardrobe::WOMAN]);
    p.m.homes.scene = Some(crate::house::scene::tests::fake().0);
    p.until("welcomed", &mut |p| p.shared.lock().unwrap().state.is_welcomed());
    p.tx.send(Outgoing::Ask { number: 1, ask: Ask::Play { id: ana_id } }).unwrap();
    desk().ready = true;
    p.until("freeroam", &mut |p| p.m.phase == Phase::Freeroam && p.m.body.settled());
    p.until("an administrator", &mut |_| crate::homes::is_admin());

    let mut plan = Plan::default();
    plan.stairs = vec![Stair { at: [0, 200], turn: 0, flight: Flight::Straight, wide: 80, finish: 16, ladder: true }];
    plan.put(1, Plan::default());
    let data = plan.write();
    let put = Put { what: What::Shell { id: 0, name: "Loft".into() }, at: 0, of: data.len(), data: base64::encode(&data) };
    raw(&p.shared, &p.tx, 900_001, talk::PUT, &put).unwrap();
    desk().hear(&serde_json::to_string(&Said { n: 0, what: FromPage::ShellPlace { id: 1 } }).unwrap(), &mut 0);
    p.until("the form", &mut |_| desk().mode() == Mode::HomeEdit);
    p.page(2, FromPage::HomeSave { id: 0, shell: 1, name: "Le Phare".into(), about: String::new(), price: 500, here: true, base: false, tier: None, rent: None, sale: None, block: None }).unwrap();
    let door = p.g.coords[&p.g.player.unwrap()];
    p.until("for sale", &mut |_| desk().offer.is_some());
    p.page(3, FromPage::HomeBuy { id: 1, card: true }).unwrap();
    desk().hear(&serde_json::to_string(&Said { n: 0, what: FromPage::HomeEnter { id: 1 } }).unwrap(), &mut 0);
    p.until("in it", &mut |p| (p.g.coords[&p.g.player.unwrap()][0] - VOID[0]).abs() < 100.0 && desk().offer.as_deref() == Some("Sortir"));

    // The other one, without a game behind.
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
    let stand = |at: [f32; 3], flags: u8| tx.send(Outgoing::Move(Pose { pos: at, flags, ..Pose::default() })).unwrap();
    stand(door, 0);
    std::thread::sleep(Duration::from_millis(300));
    raw(&theirs, &tx, 1, talk::HELLO, &json!({})).unwrap();
    raw(&p.shared, &p.tx, 900_002, talk::KEY_GIVE, &Key { home: 1, who: "Beto".into() }).unwrap();
    raw(&theirs, &tx, 3, talk::ENTER, &Id { id: 1 }).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let aside = [VOID[0] - 3.0, VOID[1] - 2.0, VOID[2] + BODY];
    stand(aside, 0);

    // Up it, from its foot.
    let me = p.g.player.unwrap();
    p.g.coords.insert(me, [VOID[0], VOID[1] + 1.38, VOID[2] + BODY]);
    p.until("the prompt", &mut |_| desk().offer.as_deref() == Some("Monter"));
    for held in [false, true, false] {
        let _ = desk().act(held, b'E', true);
    }
    let mut seen: Vec<Pose> = Vec::new();
    let mut last = 0;
    p.until("up there", &mut |p| {
        stand(aside, 0);
        let s = theirs.lock().unwrap();
        for r in s.remotes.values().filter(|r| r.kind == ENTITY_PLAYER) {
            if let Some(t) = r.timeline.last_t().filter(|t| *t != last) {
                last = t;
                seen.extend(r.timeline.at(t));
            }
        }
        !p.m.homes.climbs() && (p.g.coords[&me][2] - VOID[2] - UP - BODY).abs() < 0.01 && seen.last().is_some_and(|q| (q.pos[2] - VOID[2] - UP - BODY).abs() < 0.02)
    });
    let hangs: Vec<&Pose> = seen.iter().filter(|q| q.flags & F_CLIMB != 0).collect();
    assert!(hangs.len() >= 8 && hangs.iter().all(|q| q.vel == [0.0; 3]), "{} of {}", hangs.len(), seen.len());
    assert!(hangs.windows(2).all(|w| w[1].pos[2] >= w[0].pos[2] - 0.07), "up, in order");
    assert!(hangs.iter().any(|q| (1.0..2.5).contains(&(q.pos[2] - VOID[2] - BODY))));
    assert!(seen.last().unwrap().flags & F_CLIMB == 0);

    // The other one climbs: their copy is held where they are, then stands on the floor above.
    let begin = Instant::now();
    let copy = |p: &Player| {
        let net = *p.shared.lock().unwrap().remotes.values().find(|r| r.kind == ENTITY_PLAYER).map(|r| &r.net)?;
        let ped = p.m.peds.get(net)?.ped?;
        Some((net, ped, *p.g.coords.get(&ped)?))
    };
    let (mut held, mut off) = (0, 0.0f32);
    p.until("their copy up there", &mut |p| {
        let k = begin.elapsed().as_secs_f32() / 2.0 - 0.5;
        let at = |k: f32| [VOID[0], VOID[1] + 1.66 + 0.4 * k, VOID[2] + BODY + UP * k];
        match k {
            k if k < 0.0 => stand([VOID[0], VOID[1] + 1.38, VOID[2] + BODY], 0),
            k if k < 1.0 => stand(at(k), F_CLIMB),
            _ => stand([VOID[0], VOID[1] + 2.9, VOID[2] + BODY + UP], 0),
        }
        let Some((net, ped, is)) = copy(p) else { return false };
        if p.m.peds.resting.contains(&net) && p.g.frozen.contains(&ped) {
            held += 1;
            off = off.max((is[0] - VOID[0]).hypot(is[1] - VOID[1] - 1.86));
        }
        k > 1.5 && !p.g.frozen.contains(&ped) && (is[2] - VOID[2] - BODY - UP).abs() < 0.3
    });
    assert!(held > 20 && off < 0.5, "held {held} frames, {off} m off the ladder at most");
    tx.send(Outgoing::Bye).unwrap();
    p.tx.send(Outgoing::Bye).unwrap();
    std::thread::sleep(Duration::from_millis(200));
}
