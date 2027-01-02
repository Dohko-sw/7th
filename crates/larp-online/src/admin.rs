//! The administrators' panel (F6, or what the player bound), in the look of the online menu
//! ([`crate::hub`]): what their own body can do ([`crate::powers`]), the players online, the
//! vehicle beside them, the server, the makers of homes and of the activities' maps. For anybody
//! else it does not exist.
//!
//! What is done to a player is one of the chat's commands, with their number for a name (`/ban
//! #12 24h`): the server alone decides, and its answer comes in the chat, beside the panel. The
//! lists come by the phone's lane, under `admin.` routes; a server that does not know them leaves
//! the players close by.

use std::sync::{Mutex, MutexGuard};

use serde::Deserialize;
use seventh_house::loot::{Bag, Loot, Tool};
use seventh_house::sack::{self, Give};
use seventh_house::skies::{self, Skies, Turn};
use seventh_house::deal;
use seventh_house::yas;
use seventh_proto::phone::{Call, Says};
use seventh_proto::roster::Entry;

use crate::film::{self, Cut};
use crate::finder::{self, Found};
use crate::homes::{Sort, Wish};
use crate::hub::{KEYS, Note, Presses, Taken, moved};
use crate::menu::vk;
use crate::net::{CALL_ADMIN, Outgoing, Shared};
use crate::powers::{self, Order, Shown};

/// The numbers of this panel's questions, after the server's own one; those of [`crate::powers`]
/// follow.
const ASKS: u32 = 0x0800_0000;
const PLAYERS_EVERY_MS: u64 = 3_000;
/// After something was done to one of them.
const SOON_MS: u64 = 600;
const ANSWER_MS: u64 = 10_000;
/// Bytes of an announcement: the chat takes no longer a line.
const MOST_SAID: usize = 180;
/// Of a search.
const MOST_FIND: usize = 40;
/// Lines a search gives at most.
const MOST_FOUND: usize = 300;
const MORE: Row = Row::Nothing("D'autres encore : précise le nom");
/// So many of a kind of loot at once, or as many as the bag takes.
const LOOT: u32 = 10;
const GIFTS: [i64; 5] = [1_000, 10_000, 100_000, 1_000_000, 10_000_000];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Term {
    Hour,
    Day,
    Week,
    Ever,
}

impl Term {
    const ALL: [Term; 4] = [Term::Hour, Term::Day, Term::Week, Term::Ever];

    fn name(self) -> &'static str {
        ["1 heure", "24 heures", "7 jours", "Définitif"][self as usize]
    }

    /// As the command takes it.
    fn word(self) -> &'static str {
        ["1h", "24h", "7j", "perm"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Root,
    Go,
    Players,
    Player(u16),
    Kick(u16),
    /// For how long.
    BanFor(u16),
    Ban(u16, Term),
    Me,
    Money,
    /// A bag, loot and tools, to try what one steals with.
    Kit,
    /// The two one searches in.
    Items,
    Cars,
    Car,
    Server,
    Bans,
    Homes,
    Film,
    /// The fence and his people.
    Crimes,
    Deal,
    /// The hour and the weather of everyone, and what is chosen for them.
    Sky,
    DayHours,
    DaySkies,
    /// What is chosen for the film.
    Lasts,
    Hours,
    Skies,
}

impl Page {
    fn finds(self) -> bool {
        matches!(self, Page::Items | Page::Cars)
    }
}

/// Done to a player by a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    GoTo,
    Bring,
    Heal,
    Freeze,
    Kick,
    Ban(Term),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Open(Page),
    Power(Order),
    Film(Cut),
    Do(u16, Deed),
    /// Not that, after all.
    Back,
    Write,
    /// One of the list of bans, lifted.
    Unban(usize),
    Homes(Wish),
    /// Money, on the account or in the hand.
    Bank,
    Gift(i64),
    Kit(Give),
    /// The fence, or someone of his, put where one stands.
    Fence,
    Help,
    /// Jason or Lucia, put where one stands; and both sent away.
    Dealer(deal::Who),
    Dealers,
    /// The nearest of his people, sent away.
    Unhelp,
    /// The hour or the weather, for everyone.
    Sky(Turn),
    Item(&'static Found),
    Vehicle(&'static Found),
    Nothing(&'static str),
}

/// Someone online.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Who {
    pub id: u16,
    pub name: String,
    at: Option<[f32; 3]>,
    #[serde(default)]
    pub frozen: bool,
    /// Metres from here.
    #[serde(skip)]
    pub far: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Banned {
    pub name: String,
    /// `None`: for good.
    pub until: Option<String>,
    pub why: String,
}

/// What the client knows, read under its lock.
#[derive(Clone, Debug, Default)]
pub struct Known {
    pub me: Option<Entry>,
    pub my_id: Option<u16>,
    pub my_pos: Option<[f32; 3]>,
    /// Those close by, the closest first.
    pub near: Vec<(u16, String)>,
    pub shown: Shown,
    pub film: film::Shown,
    /// What the server said since the last look.
    pub said: Vec<(u64, Says)>,
    /// The vehicles that have their photos and all of them, while some have not.
    pub cars: Option<(usize, usize)>,
    /// The same of what the shops sell: the articles, then the clothes.
    pub goods: [Option<(usize, usize)>; 2],
}

impl Known {
    fn of(sh: &Shared, my_pos: Option<[f32; 3]>, heard: u64) -> Known {
        Known {
            me: sh.playing.clone(),
            my_id: sh.my_id,
            my_pos,
            near: crate::hub::near_by(sh, my_pos),
            shown: powers::shown(),
            film: film::shown(),
            said: sh.admin.iter().filter(|s| s.0 > heard).cloned().collect(),
            cars: crate::homes::cars_left(),
            goods: [Sort::Things, Sort::Clothes].map(crate::homes::goods_left),
        }
    }
}

fn hour(h: Option<u8>) -> String {
    h.map_or("Celle du serveur".into(), |h| format!("{h} h"))
}

fn weather(w: Option<u8>) -> String {
    w.and_then(|w| film::SKIES.get(usize::from(w))).copied().unwrap_or("Celle du serveur").into()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum List {
    Players,
    Bans,
    Sky,
}

#[derive(Debug, Default)]
pub struct Panel {
    pub open: bool,
    path: Vec<(Page, usize)>,
    pub page: Page,
    pub focus: usize,
    /// The announcement being written, or what is searched for.
    pub typing: Option<String>,
    /// What the search gives.
    found: Vec<Row>,
    /// The money given goes on the account.
    bank: bool,
    /// Asked for: the number of the question, how much (0: no money), and until when it is waited for.
    gift: Option<(u32, i64, u64)>,
    /// The same of something put where one stands, and what to say of it.
    put: Option<(u32, &'static str)>,
    /// As the server said last; whether it knows nothing of it.
    sky: Option<Skies>,
    no_sky: bool,
    pub known: Known,
    players: Option<Vec<Who>>,
    pub bans: Option<Vec<Banned>>,
    presses: Presses,
    waiting: Option<(u32, List, u64)>,
    next: u64,
    count: u32,
    heard: u64,
    /// The server does not know the panel's routes.
    old: bool,
    note: Option<Note>,
    pub key: u8,
    pub opened_at: u64,
    pub scroll: f32,
}

static PANEL: Mutex<Option<Panel>> = Mutex::new(None);

pub(crate) fn panel() -> MutexGuard<'static, Option<Panel>> {
    PANEL.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn is_open() -> bool {
    panel().as_ref().is_some_and(|p| p.open)
}

pub(crate) fn is_typing() -> bool {
    panel().as_ref().is_some_and(|p| p.open && p.typing.is_some())
}

pub(crate) fn close() {
    if let Some(p) = panel().as_mut() {
        p.close();
    }
}

/// The panel's turn with the keys. `may`: nothing else has the screen.
pub(crate) fn keys(down: &[u8], open_keys: &[u8], may: bool, now: u64) -> Taken {
    let may = may && crate::homes::is_admin();
    if !may && panel().is_none() {
        return Taken::default();
    }
    let Some(shared) = crate::shared() else { return Taken::default() };
    let my_pos = crate::my_position();
    let mut panel = panel();
    let p = panel.get_or_insert_default();
    let known = {
        let sh = shared.lock().unwrap_or_else(|e| e.into_inner());
        let may = may && sh.state.is_welcomed() && sh.playing.is_some();
        may.then(|| Known::of(&sh, my_pos, p.heard))
    };
    let mut out = Vec::new();
    let taken = p.poll(down, open_keys, now, known, &mut out);
    if let Some((text, good)) = powers::take_said().or_else(film::take_said) {
        if p.open {
            p.note = Some(Note::new(text, good, now));
        } else {
            crate::shops::tell_player(&text);
        }
    }
    drop(panel);
    for o in out {
        match o {
            Want::Send(o) => crate::send(o),
            Want::Power(o) => powers::order(o),
            Want::Film(c) => film::order(c),
            Want::Homes(w) => crate::homes::wish(w),
        }
    }
    taken
}

/// What the panel wants done.
#[derive(Debug)]
pub enum Want {
    Send(Outgoing),
    Power(Order),
    Film(Cut),
    Homes(Wish),
}

impl Panel {
    pub fn title(&self) -> String {
        match self.page {
            Page::Root => "Administration".into(),
            Page::Go => "Se déplacer".into(),
            Page::Players => "Joueurs".into(),
            Page::Player(id) => self.name(id),
            Page::Kick(id) => format!("Expulser {} ?", self.name(id)),
            Page::BanFor(_) => "Bannir combien de temps ?".into(),
            Page::Ban(id, _) => format!("Bannir {} ?", self.name(id)),
            Page::Me => "Moi".into(),
            Page::Money => "Me donner de l'argent".into(),
            Page::Kit => "Me donner de quoi voler".into(),
            Page::Items => "Me donner un objet".into(),
            Page::Cars => "Faire apparaître".into(),
            Page::Car => "Véhicule".into(),
            Page::Server => "Serveur".into(),
            Page::Bans => "Joueurs bannis".into(),
            Page::Homes => "Intérieurs".into(),
            Page::Film => "Tournage".into(),
            Page::Crimes => "Yasmani".into(),
            Page::Deal => "Jason et Lucia".into(),
            Page::Sky => "Heure et météo".into(),
            Page::DayHours => "Heure".into(),
            Page::DaySkies => "Météo".into(),
            Page::Lasts => "Durée du trajet".into(),
            Page::Hours => "Heure".into(),
            Page::Skies => "Météo".into(),
        }
    }

    /// Everyone online but the player, the closest first.
    pub fn others(&self) -> Vec<Who> {
        let k = &self.known;
        let Some(all) = &self.players else {
            return k.near.iter().map(|(id, name)| Who { id: *id, name: name.clone(), ..Who::default() }).collect();
        };
        let far = |at: [f32; 3]| k.my_pos.map(|m| (0..3).map(|i| (at[i] - m[i]).powi(2)).sum::<f32>().sqrt());
        let mut all: Vec<Who> = all.iter().filter(|w| Some(w.id) != k.my_id).cloned().collect();
        all.iter_mut().for_each(|w| w.far = w.at.and_then(far));
        all.sort_by(|a, b| a.far.unwrap_or(f32::MAX).total_cmp(&b.far.unwrap_or(f32::MAX)));
        all
    }

    fn who(&self, id: u16) -> Option<Who> {
        self.others().into_iter().find(|w| w.id == id)
    }

    fn name(&self, id: u16) -> String {
        self.who(id).map_or(String::new(), |w| w.name)
    }

    pub fn rows(&self) -> Vec<Row> {
        match self.page {
            Page::Root => {
                let mut rows = [Page::Go, Page::Players, Page::Me, Page::Car, Page::Server, Page::Sky, Page::Homes, Page::Crimes, Page::Deal, Page::Film].map(Row::Open).to_vec();
                rows.insert(6, Row::Homes(Wish::Bases));
                rows.extend([Wish::Arenas, Wish::Drops].map(Row::Homes));
                rows.push(Row::Homes(Wish::Census));
                rows.extend(self.known.cars.map(|_| Row::Homes(Wish::Cars)));
                rows.extend(self.known.goods[0].map(|_| Row::Homes(Wish::Goods)));
                rows.extend(self.known.goods[1].map(|_| Row::Homes(Wish::Clothes)));
                rows
            }
            Page::Go => vec![Row::Power(Order::Fly), Row::Power(Order::Waypoint)],
            Page::Players => {
                let all: Vec<Row> = self.others().iter().map(|w| Row::Open(Page::Player(w.id))).collect();
                if all.is_empty() { vec![Row::Nothing("Personne d'autre en ligne")] } else { all }
            }
            Page::Player(id) => {
                let mut rows = [Deed::GoTo, Deed::Bring, Deed::Heal, Deed::Freeze].map(|d| Row::Do(id, d)).to_vec();
                rows.extend([Row::Open(Page::Kick(id)), Row::Open(Page::BanFor(id))]);
                rows
            }
            Page::Kick(id) => vec![Row::Back, Row::Do(id, Deed::Kick)],
            Page::BanFor(id) => Term::ALL.map(|t| Row::Open(Page::Ban(id, t))).to_vec(),
            Page::Ban(id, t) => vec![Row::Back, Row::Do(id, Deed::Ban(t))],
            Page::Me => {
                let mut rows = [Page::Money, Page::Items, Page::Kit].map(Row::Open).to_vec();
                rows.extend([Order::God, Order::Ghost, Order::Heal].map(Row::Power));
                rows
            }
            Page::Money => std::iter::once(Row::Bank).chain(GIFTS.map(Row::Gift)).collect(),
            Page::Kit => {
                let bags = Bag::ALL.map(|b| Give { bag: Some(b), ..Give::default() });
                let loot = Loot::ALL.map(|l| Give { loot: Some((l, LOOT)), ..Give::default() });
                let tools = Tool::SERVES.map(|t| Give { tool: Some(t), ..Give::default() });
                bags.into_iter().chain(loot).chain(tools).map(Row::Kit).collect()
            }
            Page::Items | Page::Cars => self.found.clone(),
            Page::Car => {
                let mut rows = vec![Row::Open(Page::Cars)];
                rows.extend([Order::Repair, Order::Upright, Order::Remove].map(Row::Power));
                rows
            }
            Page::Server => vec![Row::Write, Row::Open(Page::Bans)],
            Page::Bans => match &self.bans {
                Some(b) if b.is_empty() => vec![Row::Nothing("Personne n'est banni")],
                Some(b) => (0..b.len()).map(Row::Unban).collect(),
                None if self.old => vec![Row::Nothing("Ce serveur ne donne pas la liste")],
                None => vec![Row::Nothing("La liste arrive…")],
            },
            Page::Film => {
                let mut rows = vec![Row::Film(Cut::Hide), Row::Power(Order::Fly), Row::Film(Cut::Point)];
                rows.extend((self.known.film.points > 0).then_some(Row::Film(Cut::Undo)));
                rows.extend([Row::Open(Page::Lasts), Row::Film(Cut::Play), Row::Open(Page::Hours), Row::Open(Page::Skies)]);
                rows
            }
            Page::Crimes => vec![Row::Fence, Row::Help, Row::Unhelp],
            Page::Deal => vec![Row::Dealer(deal::Who::Jason), Row::Dealer(deal::Who::Lucia), Row::Homes(Wish::Things), Row::Dealers],
            Page::Sky => match &self.sky {
                Some(s) => {
                    let turn = |t| Row::Sky(t);
                    vec![
                        Row::Open(Page::DayHours),
                        turn(Turn { hold_hour: Some(!s.hour_held), ..Turn::default() }),
                        Row::Open(Page::DaySkies),
                        turn(Turn { hold_weather: Some(!s.weather_held), ..Turn::default() }),
                    ]
                }
                None if self.no_sky => vec![Row::Nothing("Ce serveur ne le permet pas encore")],
                None => vec![Row::Nothing("Un instant…")],
            },
            Page::DayHours => film::HOURS.map(|h| Row::Sky(Turn { hour: Some(h), ..Turn::default() })).to_vec(),
            Page::DaySkies => (0..film::SKIES.len() as u8).map(|w| Row::Sky(Turn { weather: Some(w), ..Turn::default() })).collect(),
            Page::Lasts => film::SECONDS.map(|s| Row::Film(Cut::Seconds(s))).to_vec(),
            Page::Hours => std::iter::once(None).chain(film::HOURS.map(Some)).map(|h| Row::Film(Cut::Hour(h))).collect(),
            Page::Skies => std::iter::once(None).chain((0..film::SKIES.len() as u8).map(Some)).map(|w| Row::Film(Cut::Weather(w))).collect(),
            Page::Homes => [Wish::Shells, Wish::Admins].map(Row::Homes).to_vec(),
        }
    }

    /// What a line says, and what it has on its right.
    pub fn text(&self, row: Row) -> (String, String) {
        let l = match row {
            Row::Open(Page::Player(id)) => {
                let Some(w) = self.who(id) else { return Default::default() };
                let far = w.far.map_or(String::new(), |m| if m < 1_000.0 { format!("{m:.0} m") } else { format!("{:.1} km", m / 1_000.0).replace('.', ",") });
                return (w.name, if w.frozen { "Figé".into() } else { far });
            }
            Row::Open(Page::Players) => return ("Joueurs".into(), self.others().len().to_string()),
            Row::Open(Page::Kick(_)) => "Expulser",
            Row::Open(Page::BanFor(_)) => "Bannir",
            Row::Open(Page::Ban(_, t)) => t.name(),
            Row::Open(Page::Cars) => "Faire apparaître un véhicule",
            Row::Open(Page::Lasts) => return ("Durée du trajet".into(), format!("{} s", self.known.film.seconds)),
            Row::Open(Page::Hours) => return ("Heure".into(), hour(self.known.film.hour)),
            Row::Open(Page::Skies) => return ("Météo".into(), weather(self.known.film.weather)),
            Row::Film(c) => {
                let f = &self.known.film;
                let (name, chosen) = match c {
                    Cut::Hide => return ("Cacher l'interface".into(), String::new()),
                    Cut::Point => return ("Poser un point ici".into(), format!("{} sur {}", f.points, film::MOST_POINTS)),
                    Cut::Undo => return ("Retirer le dernier point".into(), String::new()),
                    Cut::Play => return ("Lancer le trajet".into(), String::new()),
                    Cut::Seconds(s) => (format!("{s} secondes"), f.seconds == s),
                    Cut::Hour(h) => (hour(h), f.hour == h),
                    Cut::Weather(w) => (weather(w), f.weather == w),
                };
                return (name, if chosen { "Choisi".into() } else { String::new() });
            }
            Row::Open(Page::DayHours) => {
                let m = self.sky.map_or(0, |s| s.minute);
                return ("Heure".into(), format!("{} h {:02}", m / 60, m % 60));
            }
            Row::Open(Page::DaySkies) => return ("Météo".into(), weather(self.sky.map(|s| s.weather))),
            Row::Sky(Turn { hour: Some(h), .. }) => return (hour(Some(h)), String::new()),
            Row::Sky(Turn { weather: Some(w), .. }) => {
                return (weather(Some(w)), if self.sky.is_some_and(|s| s.weather == w) { "En ce moment".into() } else { String::new() });
            }
            Row::Sky(Turn { hold_hour: Some(_), .. }) => "Figer l'heure",
            Row::Sky(_) => "Figer la météo",
            Row::Open(page) => return (Panel { page, ..Panel::default() }.title(), String::new()),
            Row::Power(o) => match o {
                Order::Fly => "Vol libre",
                Order::Waypoint => "Aller au point GPS",
                Order::God => "Invincible",
                Order::Ghost => "Invisible",
                Order::Heal => "Me soigner",
                Order::Repair => "Réparer",
                Order::Upright => "Remettre sur ses roues",
                Order::Remove => "Supprimer le véhicule",
                Order::Give(_) | Order::Spawn(_) => "",
            },
            Row::Do(id, d) => match d {
                Deed::GoTo => "Aller à lui",
                Deed::Bring => "L'amener ici",
                Deed::Heal => "Le soigner",
                Deed::Freeze if self.who(id).is_some_and(|w| w.frozen) => "Le libérer",
                Deed::Freeze => "Le figer",
                Deed::Kick => "Oui, expulser",
                Deed::Ban(_) => "Oui, bannir",
            },
            Row::Back => "Non, annuler",
            Row::Write => match &self.typing {
                Some(t) => return (format!("{t}_"), String::new()),
                None => "Annonce",
            },
            Row::Unban(i) => {
                let Some(b) = self.bans.as_ref().and_then(|b| b.get(i)) else { return Default::default() };
                return (b.name.clone(), b.until.as_ref().map_or("Définitif".into(), |u| format!("Jusqu'au {}", day(u))));
            }
            Row::Homes(Wish::Shells) => "Créer et placer",
            Row::Homes(Wish::Bases) => "Tous les logements",
            Row::Homes(Wish::Admins) => "Administrateurs",
            Row::Homes(Wish::Arenas) => "Activités",
            Row::Homes(Wish::Drops) => "Points de livraison",
            Row::Homes(Wish::Things) => "Placer le décor",
            Row::Homes(Wish::Census) => "Recenser les intérieurs",
            Row::Homes(Wish::Cars) => {
                let (done, of) = self.known.cars.unwrap_or_default();
                return ("Photos des véhicules".into(), format!("{done} sur {of}"));
            }
            Row::Homes(w @ (Wish::Goods | Wish::Clothes)) => {
                let clothes = w == Wish::Clothes;
                let (done, of) = self.known.goods[usize::from(clothes)].unwrap_or_default();
                return (if clothes { "Photos des vêtements" } else { "Photos des articles" }.into(), format!("{done} sur {of}"));
            }
            Row::Bank => "Sur mon compte en banque",
            Row::Gift(n) => return (crate::shops::dollars(n), String::new()),
            Row::Kit(g) => {
                return match (g.bag, g.loot, g.tool) {
                    (Some(b), ..) => (b.sold().name.into(), format!("{} kg", crate::sack::kilos(b.room()))),
                    (_, Some((l, n)), _) => (l.info().name.into(), format!("×{n}")),
                    (.., tool) => (tool.map_or(String::new(), |t| t.sold().name.into()), "Outil".into()),
                };
            }
            Row::Fence => "Placer Yasmani ici",
            Row::Help => "Ajouter un de ses hommes ici",
            Row::Unhelp => "Retirer le plus proche",
            Row::Dealer(deal::Who::Jason) => "Placer Jason ici",
            Row::Dealer(deal::Who::Lucia) => "Placer Lucia ici",
            Row::Dealers => "Les retirer",
            Row::Item(f) | Row::Vehicle(f) => return (f.name.into(), f.kind.into()),
            Row::Nothing(text) => text,
        };
        (l.into(), String::new())
    }

    /// One sentence about the line chosen.
    pub fn about(&self, row: Row) -> String {
        match row {
            Row::Open(Page::Go) => "Voler à travers tout, ou aller au point de ta carte.",
            Row::Open(Page::Players) => "Tous ceux en ligne : les rejoindre, les aider ou les expulser.",
            Row::Open(Page::Me) => "De l'argent, des objets, ta santé, et ce que les autres voient de toi.",
            Row::Open(Page::Money) => "En liquide ou sur ton compte.",
            Row::Open(Page::Kit) => "Un sac, du butin et des outils, pour essayer.",
            Row::Open(Page::Items) => "Armes, soins, nourriture et tout le reste : cherche par son nom.",
            Row::Open(Page::Cars) => "Il arrive devant toi, et tu es au volant.",
            Row::Open(Page::Car) => "En faire apparaître un, ou réparer le plus proche de toi.",
            Row::Open(Page::Server) => "Parler à tout le monde, et les joueurs bannis.",
            Row::Open(Page::Homes) => "Dessine des intérieurs et mets-les en vente dans la ville.",
            Row::Open(Page::Film) => "Pour tes vidéos : image sans interface, trajet de caméra, heure et météo.",
            Row::Open(Page::Lasts) => "Du premier au dernier point.",
            Row::Open(Page::Hours) => "Sur ton écran seulement.",
            Row::Open(Page::Skies) => "Sur ton écran seulement.",
            Row::Film(Cut::Hide) => "La touche F7 la cache et la remet.",
            Row::Film(Cut::Point) => "La caméra passera là où tu regardes maintenant.",
            Row::Film(Cut::Undo) => "Les autres points restent.",
            Row::Film(Cut::Play) => "La caméra passe par tes points, sans interface. F7 pour arrêter.",
            Row::Film(Cut::Seconds(_)) => "Le temps que met la caméra.",
            Row::Film(Cut::Hour(None) | Cut::Weather(None)) => "La même que pour tout le monde.",
            Row::Film(Cut::Hour(_) | Cut::Weather(_)) => "Les autres joueurs ne voient pas de différence.",
            Row::Open(Page::Player(_)) => "Choisis ce que tu veux faire.",
            Row::Open(Page::Kick(_)) => "Il pourra revenir tout de suite.",
            Row::Open(Page::BanFor(_)) => "Il ne pourra plus revenir, le temps que tu choisis.",
            Row::Open(Page::Ban(_, Term::Ever)) => "Jusqu'à ce que tu le débannisses.",
            Row::Open(Page::Ban(..)) => "Tu pourras le débannir avant.",
            Row::Open(Page::Bans) => "Les voir, et les débannir.",
            Row::Power(Order::Fly) => "Tu traverses tout, avec tes touches de marche et la souris.",
            Row::Power(Order::Waypoint) => "Le point que tu as posé sur la carte.",
            Row::Power(Order::God) => "Rien ne te blesse.",
            Row::Power(Order::Ghost) => "À pied, personne ne te voit.",
            Row::Power(Order::Heal) => "Toute ta santé, tout de suite.",
            Row::Power(Order::Repair) => "Comme neuf.",
            Row::Power(Order::Upright) => "S'il est sur le toit ou sur le côté.",
            Row::Power(Order::Remove) => "Il disparaît pour tout le monde.",
            Row::Power(Order::Give(_) | Order::Spawn(_)) => "",
            Row::Bank if self.bank => "L'argent va sur ton compte.",
            Row::Bank => "L'argent va dans ta poche.",
            Row::Gift(_) if self.bank => "Sur ton compte, tout de suite.",
            Row::Gift(_) => "Dans ta poche, tout de suite.",
            Row::Kit(Give { bag: Some(_), .. }) => "Il remplace celui que tu as.",
            Row::Kit(Give { loot: Some(_), .. }) => "Dans ton sac, tant qu'il y a de la place.",
            Row::Kit(_) => "Neuf.",
            Row::Open(Page::Crimes) => "Où il se tient, et où sont ceux qui travaillent pour lui.",
            Row::Fence => "Le vrai, il n'y en a qu'un. Il prend ta place et regarde où tu regardes.",
            Row::Help => "Quelqu'un d'autre, qui vend et achète comme lui. Places-en autant que tu veux.",
            Row::Unhelp => "L'homme de Yasmani à côté de toi s'en va.",
            Row::Open(Page::Deal) => "Ils vendent toutes les drogues, en espèces.",
            Row::Dealer(deal::Who::Jason) => "Il prend ta place et regarde où tu regardes. S'il est loin d'elle, Lucia et le décor le suivent.",
            Row::Dealer(deal::Who::Lucia) => "Elle prend ta place et regarde où tu regardes. Si elle est loin de lui, Jason et le décor la suivent.",
            Row::Dealers => "Ils s'en vont avec leur décor, qui revient quand tu les replaces.",
            Row::Open(Page::Sky) => "Pour tous les joueurs en même temps.",
            Row::Open(Page::DayHours) => "Choisis le moment de la journée, pour tous.",
            Row::Open(Page::DaySkies) => "Choisis le temps qu'il fait, pour tous.",
            Row::Sky(Turn { hour: Some(_), .. }) => "Tout de suite, pour tous les joueurs.",
            Row::Sky(Turn { weather: Some(_), .. }) => "Le ciel change en quelques secondes, pour tous les joueurs.",
            Row::Sky(Turn { hold_hour: Some(_), .. }) => "Le temps s'arrête à cette heure, jusqu'à ce que tu le relances.",
            Row::Sky(_) => "Ce temps reste, jusqu'à ce que tu le laisses changer.",
            Row::Item(f) if f.kind == "Arme" => "Avec toutes ses munitions.",
            Row::Item(_) => "Un de plus à chaque fois, dans ton inventaire.",
            Row::Vehicle(_) => "Pour le garder, enregistre-le ensuite à ton nom dans un atelier de peinture.",
            Row::Do(_, Deed::GoTo) => "Tu arrives à côté de lui.",
            Row::Do(_, Deed::Bring) => "Il arrive à côté de toi.",
            Row::Do(_, Deed::Heal) => "Toute sa santé, tout de suite.",
            Row::Do(id, Deed::Freeze) if self.who(id).is_some_and(|w| w.frozen) => "Il pourra bouger à nouveau.",
            Row::Do(_, Deed::Freeze) => "Il ne peut plus bouger, tant que tu ne le libères pas.",
            Row::Do(_, Deed::Kick) => "Il pourra revenir tout de suite.",
            Row::Do(_, Deed::Ban(t)) => return format!("Durée : {}.", t.name().to_lowercase()),
            Row::Write if self.typing.is_some() => "Tout le monde le lira dans le chat.",
            Row::Write => "Écris un message à tous les joueurs.",
            Row::Unban(i) => {
                let why = self.bans.as_ref().and_then(|b| b.get(i)).map_or("", |b| b.why.trim());
                return if why.is_empty() { "Entrée : le débannir.".into() } else { format!("Entrée : le débannir. Raison : {why}") };
            }
            Row::Homes(Wish::Shells) => "Tes intérieurs : en dessiner un, le modifier, le placer devant une porte.",
            Row::Homes(Wish::Bases) => "Maisons, bases, immeubles et garages : nom, prix, photo, intérieur. Et en créer.",
            Row::Homes(Wish::Admins) => "Qui a ce menu, et peut créer des logements.",
            Row::Homes(Wish::Arenas) => "Crée les maps et les circuits.",
            Row::Homes(Wish::Drops) => "Place les endroits où vont les livraisons, vus du ciel.",
            Row::Homes(Wish::Things) => "Pose des paquets, des tables, de l'argent autour d'eux.",
            Row::Homes(Wish::Census) => "Visite seul tous les intérieurs de la map, pour trouver les logements. Échap arrête, et ça reprend.",
            Row::Homes(Wish::Cars) => "Photographie les véhicules du concessionnaire un par un. Échap pour arrêter.",
            Row::Homes(Wish::Goods) => "Photographie les armes et les articles des boutiques. Quelques minutes, Échap pour arrêter.",
            Row::Homes(Wish::Clothes) => "Photographie les vêtements un par un. C'est long : Échap arrête, et ça reprend où tu en étais.",
            Row::Open(Page::Root) | Row::Back | Row::Nothing(_) => "",
        }
        .into()
    }

    /// Whether what a line switches is on; `None`: it switches nothing.
    pub fn switch(&self, row: Row) -> Option<bool> {
        let s = &self.known.shown;
        match row {
            Row::Power(Order::Fly) => Some(s.flying),
            Row::Power(Order::God) => Some(s.god),
            Row::Power(Order::Ghost) => Some(s.ghost),
            Row::Bank => Some(self.bank),
            // What it would do is the other way round.
            Row::Sky(Turn { hold_hour: Some(to), .. } | Turn { hold_weather: Some(to), .. }) => Some(!to),
            Row::Film(Cut::Hide) => Some(self.known.film.hidden),
            _ => None,
        }
    }

    pub fn note(&self, now: u64) -> Option<&Note> {
        self.note.as_ref().filter(|n| n.fresh(now))
    }

    pub fn busy(&self) -> bool {
        self.known.shown.going
    }

    fn say(&mut self, text: impl Into<String>, good: bool, now: u64) {
        self.note = Some(Note::new(text, good, now));
    }

    fn go(&mut self, page: Page) {
        self.path.push((self.page, self.focus));
        (self.page, self.focus, self.scroll, self.note) = (page, 0, 0.0, None);
        if page == Page::Bans {
            (self.bans, self.next) = (None, 0);
        }
        if page == Page::Sky {
            (self.sky, self.no_sky, self.next) = (None, false, 0);
        }
        self.typing = page.finds().then(String::new);
        self.find();
    }

    /// What was typed is searched for again.
    fn find(&mut self) {
        let row: fn(&'static Found) -> Row = if self.page == Page::Cars { Row::Vehicle } else { Row::Item };
        let all = if self.page == Page::Cars { finder::cars() } else { finder::items() };
        let text = self.typing.as_deref().filter(|_| self.page.finds());
        self.found = text.map_or(vec![], |t| finder::search(all, t).into_iter().map(row).collect());
        if self.found.len() > MOST_FOUND {
            self.found.truncate(MOST_FOUND);
            self.found.push(MORE);
        } else if text.is_some() && self.found.is_empty() {
            self.found.push(Row::Nothing("Rien ne porte ce nom"));
        }
    }

    #[cfg(test)]
    pub(crate) fn look_for(&mut self, page: Page, text: &str) {
        self.go(page);
        self.typing = Some(text.into());
        self.find();
    }

    /// What is searched for, on a page where one does.
    pub fn searched(&self) -> Option<&str> {
        self.typing.as_deref().filter(|_| self.page.finds())
    }

    fn back(&mut self) {
        self.typing = None;
        match self.path.pop() {
            Some((page, focus)) => (self.page, self.focus, self.scroll) = (page, focus, 0.0),
            None => self.close(),
        }
    }

    pub fn close(&mut self) {
        (self.open, self.typing) = (false, None);
        self.presses.drop();
        self.path.clear();
        (self.page, self.focus, self.scroll) = (Page::Root, 0, 0.0);
    }

    fn enter(&mut self, now: u64, out: &mut Vec<Want>) {
        let Some(&row) = self.rows().get(self.focus) else { return };
        let say = |line: String| Want::Send(Outgoing::Say(line));
        match row {
            Row::Open(page) => self.go(page),
            Row::Power(o) => {
                self.note = None;
                out.push(Want::Power(o));
                // The sky is to be seen; how to fly stands at the bottom.
                if o == Order::Fly && !self.known.shown.flying && self.page != Page::Film {
                    self.close();
                }
            }
            Row::Film(c) => {
                self.note = None;
                out.push(Want::Film(c));
                match c {
                    Cut::Hide if !self.known.film.hidden => self.close(),
                    Cut::Play if self.known.shown.flying && self.known.film.points > 1 => self.close(),
                    Cut::Seconds(_) | Cut::Hour(_) | Cut::Weather(_) => self.back(),
                    _ => {}
                }
            }
            Row::Do(_, Deed::Bring) if self.known.shown.flying => self.say("Arrête d'abord ton vol.", false, now),
            Row::Do(id, d) => {
                let frozen = self.who(id).is_some_and(|w| w.frozen);
                let (line, done) = match d {
                    Deed::GoTo => (format!("/aller #{id}"), "Tu y vas."),
                    Deed::Bring => (format!("/ici #{id}"), "Il arrive."),
                    Deed::Heal => (format!("/soigner #{id}"), "C'est demandé."),
                    Deed::Freeze if frozen => (format!("/liberer #{id}"), "C'est demandé."),
                    Deed::Freeze => (format!("/figer #{id}"), "C'est demandé."),
                    Deed::Kick => (format!("/kick #{id}"), "C'est demandé."),
                    Deed::Ban(t) => (format!("/ban #{id} {}", t.word()), "C'est demandé."),
                };
                out.push(say(line));
                if matches!(d, Deed::Kick | Deed::Ban(_)) {
                    while self.page != Page::Players && !self.path.is_empty() {
                        self.back();
                    }
                }
                self.next = now + SOON_MS;
                self.say(done, true, now);
            }
            Row::Back => self.back(),
            Row::Write => (self.typing, self.note) = (Some(String::new()), None),
            Row::Unban(i) => {
                if let Some(b) = self.bans.as_ref().and_then(|b| b.get(i)) {
                    out.push(say(format!("/deban \"{}\"", b.name)));
                    self.next = now + SOON_MS;
                    self.say("C'est demandé.", true, now);
                }
            }
            Row::Homes(wish) => {
                // On their feet first: the makers move the player too.
                if self.known.shown.flying {
                    out.push(Want::Power(Order::Fly));
                }
                out.push(Want::Homes(wish));
                self.close();
            }
            Row::Bank => self.bank = !self.bank,
            Row::Gift(_) | Row::Kit(_) if self.gift.is_some() => {}
            Row::Kit(give) => {
                let number = self.number();
                self.gift = Some((number, 0, now + ANSWER_MS));
                let body = serde_json::to_string(&give).unwrap_or_default();
                out.push(Want::Send(Outgoing::Call(Call { number, route: sack::GIVE.into(), body })));
            }
            Row::Gift(n) => {
                let number = self.number();
                self.gift = Some((number, n, now + ANSWER_MS));
                let body = format!("{{\"amount\":{n},\"bank\":{}}}", self.bank);
                out.push(Want::Send(Outgoing::Call(Call { number, route: "admin.money".into(), body })));
            }
            Row::Fence | Row::Help | Row::Unhelp | Row::Dealer(_) if self.known.shown.flying => self.say("Pose-toi d'abord.", false, now),
            Row::Fence | Row::Help | Row::Unhelp | Row::Dealer(_) | Row::Dealers => {
                let (route, done) = match row {
                    Row::Dealer(deal::Who::Jason) => (deal::PUT, "Jason est ici, pour tout le monde."),
                    Row::Dealer(deal::Who::Lucia) => (deal::PUT, "Lucia est ici, pour tout le monde."),
                    Row::Dealers => (deal::AWAY, "Ils sont partis."),
                    Row::Fence => (yas::PUT, "Yasmani est ici, pour tout le monde."),
                    Row::Help => (yas::HELP, "C'est placé, pour tout le monde."),
                    _ => (yas::UNHELP, "Il est parti."),
                };
                let number = self.number();
                self.put = Some((number, done));
                let body = if let Row::Dealer(who) = row { serde_json::to_string(&who).unwrap_or_default() } else { "{}".into() };
                out.push(Want::Send(Outgoing::Call(Call { number, route: route.into(), body })));
            }
            Row::Sky(turn) => {
                let number = self.number();
                self.waiting = Some((number, List::Sky, now + ANSWER_MS));
                let body = serde_json::to_string(&turn).unwrap_or_default();
                out.push(Want::Send(Outgoing::Call(Call { number, route: skies::TURN.into(), body })));
                if let Some(s) = &mut self.sky {
                    (s.minute, s.weather) = (turn.hour.map_or(s.minute, |h| u16::from(h) * 60), turn.weather.unwrap_or(s.weather));
                    (s.hour_held, s.weather_held) = (turn.hold_hour.unwrap_or(s.hour_held), turn.hold_weather.unwrap_or(s.weather_held));
                }
                if matches!(self.page, Page::DayHours | Page::DaySkies) {
                    self.back();
                }
            }
            Row::Item(f) => out.push(Want::Power(Order::Give(f.id as u32))),
            Row::Vehicle(f) => {
                out.push(Want::Power(Order::Spawn(f.id)));
                self.close();
            }
            Row::Nothing(_) => {}
        }
    }

    fn number(&mut self) -> u32 {
        self.count = self.count % (ASKS - 1) + 1;
        CALL_ADMIN + self.count
    }

    /// A typed character; whether the panel took it.
    pub fn char(&mut self, c: u32) -> bool {
        let finds = self.page.finds();
        let most = if finds { MOST_FIND } else { MOST_SAID };
        let Some(text) = self.typing.as_mut().filter(|_| self.open) else { return false };
        if let Some(ch) = char::from_u32(c).filter(|c| !c.is_control())
            && text.len() + ch.len_utf8() <= most
        {
            text.push(ch);
            if finds {
                (self.focus, self.scroll, self.note) = (0, 0.0, None);
                self.find();
            }
        }
        true
    }

    fn press(&mut self, key: u8, first: bool, now: u64, out: &mut Vec<Want>) {
        if self.page.finds() {
            let text = self.typing.get_or_insert_default();
            match key {
                vk::BACK if !text.is_empty() => {
                    text.pop();
                    (self.focus, self.scroll) = (0, 0.0);
                    self.find();
                }
                vk::UP | vk::DOWN => self.focus = moved(self.focus, self.found.len(), key, first),
                vk::ENTER if first => self.enter(now, out),
                vk::BACK | vk::ESCAPE if first => self.back(),
                _ => {}
            }
            return;
        }
        if let Some(text) = &mut self.typing {
            match key {
                vk::BACK => {
                    text.pop();
                }
                vk::ENTER if first => {
                    let text = std::mem::take(text);
                    self.typing = None;
                    if !text.trim().is_empty() {
                        out.push(Want::Send(Outgoing::Say(format!("/annonce {}", text.trim()))));
                        self.say("Tout le monde l'a reçue.", true, now);
                    }
                }
                vk::ESCAPE if first => self.typing = None,
                _ => {}
            }
            return;
        }
        let rows = self.rows();
        match key {
            vk::UP | vk::DOWN => self.focus = moved(self.focus, rows.len(), key, first),
            vk::ENTER if first => self.enter(now, out),
            vk::RIGHT if first && matches!(rows.get(self.focus), Some(Row::Open(_))) => self.enter(now, out),
            vk::BACK | vk::LEFT if first && !self.path.is_empty() => self.back(),
            vk::BACK | vk::ESCAPE if first => self.back(),
            _ => {}
        }
    }

    /// One poll. `known` is `None` for one who is no administrator, or not in the world.
    pub fn poll(&mut self, down: &[u8], open_keys: &[u8], now: u64, known: Option<Known>, out: &mut Vec<Want>) -> Taken {
        if let Some(&k) = open_keys.first() {
            self.key = k;
        }
        let fresh = self.presses.fresh(down);
        let Some(known) = known else {
            self.close();
            (self.players, self.bans, self.waiting, self.old, self.note) = Default::default();
            return Taken::default();
        };
        self.known = known;
        self.hear(now);
        self.settle();
        let was_open = self.open;
        for key in fresh {
            if open_keys.contains(&key) && self.typing.is_none() {
                if self.open {
                    self.close();
                } else {
                    (self.open, self.opened_at, self.note, self.next, self.old) = (true, now, None, 0, false);
                    // Who flies most likely wants down.
                    if self.known.shown.flying {
                        self.go(if self.known.film.points > 0 { Page::Film } else { Page::Go });
                    }
                }
            } else if self.open && KEYS.contains(&key) {
                self.presses.hold(key, now);
                self.press(key, true, now, out);
            }
        }
        if let Some(key) = self.presses.again(down, self.open, now) {
            self.press(key, false, now, out);
        }
        self.focus = self.focus.min(self.rows().len().saturating_sub(1));
        self.ask(now, out);
        Taken { all: self.open && self.typing.is_some(), panel: self.open || was_open }
    }

    /// The pages about someone who left close.
    fn settle(&mut self) {
        while let Page::Player(id) | Page::Kick(id) | Page::BanFor(id) | Page::Ban(id, _) = self.page
            && self.who(id).is_none()
        {
            self.back();
        }
    }

    fn hear(&mut self, now: u64) {
        for (seq, says) in std::mem::take(&mut self.known.said) {
            self.heard = self.heard.max(seq);
            if let Some((_, n, _)) = self.gift.filter(|g| g.0 == says.number) {
                self.gift = None;
                match &*says.body {
                    _ if says.ok && n == 0 => self.say("C'est sur toi : vois ton sac dans ton menu.", true, now),
                    _ if says.ok => self.say(format!("Tu as reçu {}.", crate::shops::dollars(n)), true, now),
                    "too much money" => self.say("Tu en as déjà le maximum.", false, now),
                    "unknown route" => self.say("Ce serveur ne le permet pas encore.", false, now),
                    _ => self.say("Le serveur a refusé : réessaie dans un instant.", false, now),
                }
                continue;
            }
            if let Some((_, done)) = self.put.filter(|p| p.0 == says.number) {
                self.put = None;
                let why = match &*says.body {
                    "unknown route" => "Ce serveur ne le permet pas encore.",
                    body => body.strip_prefix(yas::WHY).or(body.strip_prefix(deal::WHY)).unwrap_or("Le serveur a refusé, réessaie"),
                };
                self.say(if says.ok { done } else { why }, says.ok, now);
                continue;
            }
            let Some((_, list, _)) = self.waiting.filter(|w| w.0 == says.number) else { continue };
            self.waiting = None;
            if !says.ok {
                if list == List::Sky {
                    (self.sky, self.no_sky) = (None, says.body == "unknown route");
                } else {
                    self.old |= says.body == "unknown route";
                }
                continue;
            }
            match list {
                List::Players => {
                    // The line chosen stays on the same one.
                    let on = (self.page == Page::Players).then(|| self.rows().get(self.focus).copied()).flatten();
                    self.players = serde_json::from_str(&says.body).inspect_err(|e| tracing::warn!("online: admin: players: {e}")).ok();
                    if let Some(at) = self.rows().iter().position(|r| Some(*r) == on) {
                        self.focus = at;
                    }
                }
                List::Sky => self.sky = serde_json::from_str(&says.body).inspect_err(|e| tracing::warn!("online: admin: sky: {e}")).ok(),
                List::Bans => self.bans = serde_json::from_str(&says.body).inspect_err(|e| tracing::warn!("online: admin: bans: {e}")).ok(),
            }
        }
        if self.waiting.is_some_and(|w| now >= w.2) {
            self.waiting = None;
        }
        if self.gift.is_some_and(|g| now >= g.2) {
            self.gift = None;
            self.say("Le serveur ne répond pas.", false, now);
        }
    }

    fn ask(&mut self, now: u64, out: &mut Vec<Want>) {
        let sky = matches!(self.page, Page::Sky | Page::DayHours | Page::DaySkies);
        if !self.open || (if sky { self.no_sky } else { self.old }) || now < self.next {
            return;
        }
        let (list, route) = match self.page {
            Page::Bans => (List::Bans, "admin.bans"),
            _ if sky => (List::Sky, skies::TURN),
            _ => (List::Players, "admin.players"),
        };
        // The other list is not waited for.
        if self.waiting.is_some_and(|w| w.1 == list) {
            return;
        }
        let number = self.number();
        self.waiting = Some((number, list, now + ANSWER_MS));
        self.next = now + PLAYERS_EVERY_MS;
        out.push(Want::Send(Outgoing::Call(Call { number, route: route.into(), body: "{}".into() })));
    }
}

/// `2026-12-28 14:05` as the player reads it.
fn day(until: &str) -> String {
    let mut parts = until.get(..10).unwrap_or("").split('-');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(_), Some(m), Some(d)) => format!("{d}/{m}"),
        _ => until.into(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn known() -> Known {
        Known {
            film: Default::default(),
            me: crate::hub::tests::known(false, 0).me,
            my_id: Some(1),
            my_pos: Some([0.0; 3]),
            near: vec![(2, "Zoë".into())],
            shown: Shown::default(),
            said: Vec::new(),
            cars: None,
            goods: [None; 2],
        }
    }

    const PLAYERS: &str = r#"[{"id":1,"name":"Ana","at":[0,0,0],"frozen":false},{"id":4,"name":"Marcus","at":[3000,400,20],"frozen":false},
        {"id":2,"name":"Zoë","at":[12,0,0],"frozen":true},{"id":9,"name":"Lou","at":null,"frozen":false}]"#;

    pub(crate) struct Rig {
        pub p: Panel,
        pub k: Option<Known>,
        pub now: u64,
        pub out: Vec<Want>,
        seq: u64,
    }

    impl Rig {
        pub fn new() -> Rig {
            Rig { p: Panel::default(), k: Some(known()), now: 1_000, out: Vec::new(), seq: 0 }
        }

        fn poll(&mut self, down: &[u8]) -> Taken {
            self.now += 8;
            self.p.poll(down, &[0x75], self.now, self.k.clone(), &mut self.out)
        }

        pub fn tap(&mut self, key: u8) {
            self.poll(&[key]);
            self.poll(&[]);
        }

        pub fn choose(&mut self, row: Row) {
            for _ in 0..60 {
                if self.p.rows()[self.p.focus] == row {
                    return self.tap(vk::ENTER);
                }
                self.tap(vk::DOWN);
            }
            panic!("{row:?} is not in {:?}", self.p.rows());
        }

        /// Answers the last question.
        pub fn answer(&mut self, ok: bool, body: &str) -> String {
            let at = self.out.iter().rposition(|w| matches!(w, Want::Send(Outgoing::Call(_)))).expect("nothing asked");
            let Want::Send(Outgoing::Call(c)) = self.out.remove(at) else { unreachable!() };
            self.seq += 1;
            self.k.as_mut().unwrap().said = vec![(self.seq, Says { number: c.number, ok, body: body.into() })];
            self.poll(&[]);
            self.k.as_mut().unwrap().said.clear();
            c.route
        }

        /// The orders for filming, taken.
        pub fn cuts(&mut self) -> Vec<Cut> {
            let of = |w: &Want| if let Want::Film(c) = w { Some(*c) } else { None };
            let cuts = self.out.iter().filter_map(of).collect();
            self.out.clear();
            cuts
        }

        pub fn with_players() -> Rig {
            let mut r = Rig::new();
            r.tap(0x75);
            assert_eq!(r.answer(true, PLAYERS), "admin.players");
            r
        }

        fn lines(&mut self) -> Vec<String> {
            let said = self.out.drain(..).filter_map(|w| match w {
                Want::Send(Outgoing::Say(s)) => Some(s),
                _ => None,
            });
            said.collect()
        }
    }

    #[test]
    fn for_nobody_but_an_administrator_and_closed_with_the_right() {
        let mut r = Rig::new();
        let k = r.k.take();
        assert_eq!(r.poll(&[0x75]), Taken::default());
        r.poll(&[]);
        assert!(!r.p.open && r.out.is_empty());
        // Held as the right comes: not a press.
        r.poll(&[0x75]);
        r.k = k;
        r.poll(&[0x75]);
        assert!(!r.p.open);
        r.poll(&[]);
        assert_eq!(r.poll(&[0x75]), Taken { all: false, panel: true });
        assert!(r.p.open);
        r.k = None;
        assert_eq!(r.poll(&[]), Taken::default());
        assert!(!r.p.open);
    }

    #[test]
    fn everyone_online_is_listed_the_closest_first() {
        let mut r = Rig::with_players();
        assert_eq!(r.p.text(Row::Open(Page::Players)).1, "3", "not oneself");
        r.choose(Row::Open(Page::Players));
        let rows: Vec<_> = r.p.rows().into_iter().map(|row| r.p.text(row)).collect();
        assert_eq!(rows, [("Zoë".into(), "Figé".into()), ("Marcus".into(), "3,0 km".into()), ("Lou".into(), String::new())]);
        // They move: the line chosen stays on whom it was.
        r.tap(vk::DOWN);
        r.now += PLAYERS_EVERY_MS;
        r.poll(&[]);
        r.answer(true, &PLAYERS.replace("[3000,400,20]", "[1,0,0]"));
        assert_eq!((r.p.focus, r.p.text(Row::Open(Page::Player(4))).1), (0, "1 m".into()));
        // One who leaves takes their page along.
        r.choose(Row::Open(Page::Player(4)));
        r.choose(Row::Open(Page::Kick(4)));
        r.now += PLAYERS_EVERY_MS;
        r.poll(&[]);
        r.answer(true, r#"[{"id":1,"name":"Ana","at":null}]"#);
        assert_eq!((r.p.page, r.p.rows()), (Page::Players, vec![Row::Nothing("Personne d'autre en ligne")]));
        // A server from before: those close by, and no more questions.
        let mut r = Rig::new();
        r.tap(0x75);
        r.answer(false, "unknown route");
        r.now += 10 * PLAYERS_EVERY_MS;
        r.poll(&[]);
        assert!(r.out.is_empty());
        r.choose(Row::Open(Page::Players));
        assert_eq!(r.p.rows(), [Row::Open(Page::Player(2))]);
    }

    #[test]
    fn what_is_done_to_a_player_names_them_by_number_and_asks_first_when_it_hurts() {
        let mut r = Rig::with_players();
        r.choose(Row::Open(Page::Players));
        r.choose(Row::Open(Page::Player(2)));
        for d in [Deed::GoTo, Deed::Bring, Deed::Heal, Deed::Freeze] {
            r.choose(Row::Do(2, d));
        }
        assert_eq!(r.lines(), ["/aller #2", "/ici #2", "/soigner #2", "/liberer #2"]);
        r.choose(Row::Open(Page::Kick(2)));
        assert_eq!(r.p.rows()[r.p.focus], Row::Back, "not by a slip");
        r.tap(vk::ENTER);
        assert!(r.p.page == Page::Player(2) && r.lines().is_empty());
        r.choose(Row::Open(Page::Kick(2)));
        r.choose(Row::Do(2, Deed::Kick));
        assert_eq!((r.p.page, r.lines()), (Page::Players, vec!["/kick #2".to_string()]));
        for (term, word) in Term::ALL.into_iter().zip(["1h", "24h", "7j", "perm"]) {
            r.choose(Row::Open(Page::Player(4)));
            r.choose(Row::Open(Page::BanFor(4)));
            r.choose(Row::Open(Page::Ban(4, term)));
            assert!(r.lines().is_empty() && r.p.rows()[r.p.focus] == Row::Back);
            r.choose(Row::Do(4, Deed::Ban(term)));
            assert_eq!(r.lines(), [format!("/ban #4 {word}")]);
        }
        r.choose(Row::Open(Page::Player(4)));
        r.choose(Row::Do(4, Deed::Freeze));
        assert_eq!(r.lines(), ["/figer #4"]);
        // Nobody is brought up in the sky.
        r.k.as_mut().unwrap().shown.flying = true;
        r.choose(Row::Do(4, Deed::Bring));
        assert!(r.lines().is_empty() && r.p.note(r.now).is_some_and(|n| !n.good));
    }

    #[test]
    fn the_fence_is_put_where_one_stands() {
        let mut r = Rig::with_players();
        r.choose(Row::Open(Page::Crimes));
        assert_eq!(r.p.rows(), [Row::Fence, Row::Help, Row::Unhelp]);
        for (row, route) in [(Row::Fence, yas::PUT), (Row::Help, yas::HELP), (Row::Unhelp, yas::UNHELP)] {
            r.choose(row);
            assert_eq!(r.answer(true, "{}"), route);
            assert!(r.p.note(r.now).is_some_and(|n| n.good));
        }
        r.choose(Row::Help);
        r.answer(false, "yas: Il y a déjà quelqu'un juste à côté");
        assert!(r.p.note(r.now).is_some_and(|n| !n.good && n.text.contains("déjà quelqu'un")));
        r.k.as_mut().unwrap().shown.flying = true;
        r.poll(&[]);
        r.out.clear();
        r.choose(Row::Fence);
        assert!(!r.out.iter().any(|w| matches!(w, Want::Send(Outgoing::Call(c)) if c.route == seventh_house::yas::PUT)), "not from the air");
    }

    #[test]
    fn jason_and_lucia_are_put_one_by_one_and_sent_away_together() {
        let mut r = Rig::with_players();
        r.choose(Row::Open(Page::Deal));
        let both = [deal::Who::Jason, deal::Who::Lucia].map(Row::Dealer);
        assert_eq!(r.p.rows(), [both[0], both[1], Row::Homes(Wish::Things), Row::Dealers]);
        for (row, route, body) in [(both[0], deal::PUT, "\"jason\""), (both[1], deal::PUT, "\"lucia\""), (Row::Dealers, deal::AWAY, "{}")] {
            r.choose(row);
            assert!(matches!(r.out.last(), Some(Want::Send(Outgoing::Call(c))) if c.body == body));
            assert_eq!(r.answer(true, "{}"), route);
            assert!(r.p.note(r.now).is_some_and(|n| n.good));
        }
        r.choose(Row::Dealers);
        r.answer(false, "deal: Ils ne sont nulle part");
        assert!(r.p.note(r.now).is_some_and(|n| !n.good && n.text.contains("nulle part")));
        r.choose(Row::Homes(Wish::Things));
        assert!(matches!(r.out.last(), Some(Want::Homes(Wish::Things))) && !r.p.open);
    }

    #[test]
    fn the_hour_and_the_weather_are_everyones_and_can_stand_still() {
        let mut r = Rig::with_players();
        let sent = |r: &Rig| match r.out.last() {
            Some(Want::Send(Outgoing::Call(c))) if c.route == skies::TURN => serde_json::from_str::<Turn>(&c.body).unwrap(),
            other => panic!("{other:?}"),
        };
        r.choose(Row::Open(Page::Sky));
        r.poll(&[]);
        assert_eq!((r.p.rows().len(), sent(&r)), (1, Turn::default()), "asked, and nothing changed by it");
        r.answer(true, r#"{"minute":1234,"hour_held":false,"weather":1,"weather_held":false}"#);
        let rows = r.p.rows();
        assert_eq!([0, 2].map(|i| r.p.text(rows[i])), [("Heure".into(), "20 h 34".into()), ("Météo".into(), "Dégagé".into())]);
        assert_eq!([1, 3].map(|i| r.p.switch(rows[i])), [Some(false); 2]);
        r.choose(rows[1]);
        assert_eq!(sent(&r), Turn { hold_hour: Some(true), ..Turn::default() });
        assert_eq!(r.p.switch(r.p.rows()[1]), Some(true), "at once");
        r.choose(Row::Open(Page::DaySkies));
        r.choose(Row::Sky(Turn { weather: Some(6), ..Turn::default() }));
        assert_eq!(sent(&r), Turn { weather: Some(6), ..Turn::default() });
        assert_eq!((r.p.page, r.p.text(r.p.rows()[2]).1), (Page::Sky, "Pluie".into()));
        r.choose(Row::Open(Page::DayHours));
        r.choose(Row::Sky(Turn { hour: Some(7), ..Turn::default() }));
        assert_eq!(r.p.text(r.p.rows()[0]).1, "7 h 00");
        assert!((0..film::SKIES.len()).all(|i| i < seventh_proto::world::WEATHERS.len()));
        r.answer(false, "unknown route");
        assert_eq!(r.p.rows(), [Row::Nothing("Ce serveur ne le permet pas encore")]);
        assert!(!r.p.old, "the players are still asked for");
    }

    #[test]
    fn an_announcement_is_typed_and_a_ban_lifted() {
        let mut r = Rig::with_players();
        r.choose(Row::Open(Page::Server));
        assert!(!r.p.char('a' as u32));
        r.choose(Row::Write);
        assert_eq!(r.poll(&[0x75]), Taken { all: true, panel: true }, "typing: the key does not close it");
        "Événement à la plage !".chars().for_each(|c| assert!(r.p.char(c as u32)));
        (0..300).for_each(|_| assert!(r.p.char('é' as u32)));
        assert!(r.p.typing.as_ref().unwrap().len() <= MOST_SAID);
        r.p.typing = Some(" Événement à la plage ! ".into());
        r.tap(vk::ENTER);
        assert_eq!(r.lines(), ["/annonce Événement à la plage !"]);
        r.choose(Row::Write);
        r.tap(vk::ENTER);
        assert!(r.lines().is_empty() && r.p.typing.is_none());

        r.choose(Row::Open(Page::Bans));
        r.poll(&[]);
        let bans = r#"[{"name":"Bob le Grand","until":"2027-01-04 14:05","why":"insultes"},{"name":"Max","until":null,"why":""}]"#;
        assert_eq!(r.answer(true, bans), "admin.bans");
        assert_eq!(r.p.text(Row::Unban(0)), ("Bob le Grand".into(), "Jusqu'au 04/01".into()));
        assert_eq!(r.p.text(Row::Unban(1)).1, "Définitif");
        r.choose(Row::Unban(0));
        assert_eq!(r.lines(), ["/deban \"Bob le Grand\""]);
        r.now += SOON_MS;
        r.poll(&[]);
        r.answer(true, "[]");
        assert_eq!(r.p.rows(), [Row::Nothing("Personne n'est banni")]);
    }

    #[test]
    fn powers_switch_and_the_makers_of_homes_open() {
        let mut r = Rig::with_players();
        r.choose(Row::Open(Page::Me));
        r.choose(Row::Power(Order::God));
        assert!(matches!(r.out.pop(), Some(Want::Power(Order::God))) && r.p.open);
        r.tap(vk::BACK);
        r.choose(Row::Open(Page::Go));
        r.choose(Row::Power(Order::Fly));
        assert!(matches!(r.out.pop(), Some(Want::Power(Order::Fly))) && !r.p.open, "how to fly stands at the bottom");
        // The key again: on the line that ends it.
        r.k.as_mut().unwrap().shown.flying = true;
        r.tap(0x75);
        r.out.clear();
        assert_eq!((r.p.rows()[r.p.focus], r.p.switch(Row::Power(Order::Fly))), (Row::Power(Order::Fly), Some(true)));
        r.tap(vk::ENTER);
        assert!(r.out.iter().any(|w| matches!(w, Want::Power(Order::Fly))) && r.p.open);
        r.k.as_mut().unwrap().shown.flying = false;
        for wish in [Wish::Shells, Wish::Admins] {
            if !r.p.open {
                r.tap(0x75);
            }
            while r.p.page != Page::Root {
                r.tap(vk::BACK);
            }
            r.choose(Row::Open(Page::Homes));
            r.out.clear();
            r.choose(Row::Homes(wish));
            assert!(r.out.iter().any(|w| matches!(w, Want::Homes(x) if *x == wish)) && !r.p.open);
        }
        // So is all that is placed, in one press.
        r.tap(0x75);
        while r.p.page != Page::Root {
            r.tap(vk::BACK);
        }
        r.out.clear();
        r.choose(Row::Homes(Wish::Bases));
        assert!(r.out.iter().any(|w| matches!(w, Want::Homes(Wish::Bases))) && !r.p.open);
        assert_eq!(r.p.text(Row::Homes(Wish::Bases)).0, "Tous les logements");
        // The maps of the activities are one press away.
        r.tap(0x75);
        while r.p.page != Page::Root {
            r.tap(vk::BACK);
        }
        r.out.clear();
        r.choose(Row::Homes(Wish::Arenas));
        assert!(r.out.iter().any(|w| matches!(w, Want::Homes(Wish::Arenas))) && !r.p.open);
        assert_eq!(r.p.text(Row::Homes(Wish::Arenas)).0, "Activités");
        // So are the points of the deliveries.
        r.tap(0x75);
        r.out.clear();
        r.choose(Row::Homes(Wish::Drops));
        assert!(r.out.iter().any(|w| matches!(w, Want::Homes(Wish::Drops))) && !r.p.open);
        assert_eq!(r.p.text(Row::Homes(Wish::Drops)).0, "Points de livraison");
        // The photos of the vehicles, only while some are missing.
        let cars = Row::Homes(Wish::Cars);
        assert!(!r.p.rows().contains(&cars));
        r.k.as_mut().unwrap().cars = Some((34, 181));
        r.tap(0x75);
        while r.p.page != Page::Root {
            r.tap(vk::BACK);
        }
        assert_eq!(r.p.text(cars), ("Photos des véhicules".into(), "34 sur 181".into()));
        r.out.clear();
        r.choose(cars);
        assert!(r.out.iter().any(|w| matches!(w, Want::Homes(Wish::Cars))) && !r.p.open);
        // And so for what the shops sell, each sort by itself.
        r.k.as_mut().unwrap().goods = [None, Some((12, 9_000))];
        r.tap(0x75);
        while r.p.page != Page::Root {
            r.tap(vk::BACK);
        }
        assert!(!r.p.rows().contains(&Row::Homes(Wish::Goods)));
        assert_eq!(r.p.text(Row::Homes(Wish::Clothes)), ("Photos des vêtements".into(), "12 sur 9000".into()));
    }

    #[test]
    fn money_is_asked_of_the_server_once_at_a_time() {
        let mut r = Rig::with_players();
        r.choose(Row::Open(Page::Me));
        r.choose(Row::Open(Page::Money));
        r.choose(Row::Bank);
        assert_eq!(r.p.switch(Row::Bank), Some(true));
        r.out.clear();
        r.choose(Row::Gift(10_000));
        r.choose(Row::Gift(10_000));
        let calls = |r: &Rig| -> Vec<Call> {
            let call = |w: &Want| if let Want::Send(Outgoing::Call(c)) = w { Some(c.clone()) } else { None };
            r.out.iter().filter_map(call).filter(|c| c.route == "admin.money").collect()
        };
        assert_eq!(calls(&r).iter().map(|c| &*c.body).collect::<Vec<_>>(), [r#"{"amount":10000,"bank":true}"#]);
        r.out.retain(|w| matches!(w, Want::Send(Outgoing::Call(c)) if c.route == "admin.money"));
        r.answer(true, "{}");
        assert!(r.p.note(r.now).is_some_and(|n| n.good && n.text.contains("10")));
        r.out.clear();
        r.choose(Row::Gift(1_000));
        r.out.retain(|w| matches!(w, Want::Send(Outgoing::Call(c)) if c.route == "admin.money"));
        r.answer(false, "too much money");
        assert!(r.p.note(r.now).is_some_and(|n| !n.good));
        // No answer: it can be asked for again.
        r.choose(Row::Gift(1_000));
        r.now += ANSWER_MS;
        r.poll(&[]);
        assert!(r.p.gift.is_none() && r.p.note(r.now).is_some_and(|n| !n.good));
    }

    #[test]
    fn a_bag_and_loot_are_asked_of_the_server() {
        let mut r = Rig::with_players();
        r.choose(Row::Open(Page::Me));
        r.choose(Row::Open(Page::Kit));
        r.out.clear();
        r.choose(Row::Kit(Give { loot: Some((Loot::Gold, LOOT)), ..Give::default() }));
        r.out.retain(|w| matches!(w, Want::Send(Outgoing::Call(c)) if c.route == "admin.loot"));
        assert!(matches!(&r.out[..], [Want::Send(Outgoing::Call(c))] if serde_json::from_str::<Give>(&c.body).unwrap().loot == Some((Loot::Gold, LOOT))));
        r.answer(true, "{}");
        assert!(r.p.gift.is_none() && r.p.note(r.now).is_some_and(|n| n.good));
    }

    #[test]
    fn a_thing_or_a_vehicle_is_found_by_typing_its_name() {
        let mut r = Rig::with_players();
        r.choose(Row::Open(Page::Me));
        r.choose(Row::Open(Page::Items));
        assert_eq!(r.poll(&[]), Taken { all: true, panel: true }, "the letters are not the game's");
        assert!(r.p.rows().len() == MOST_FOUND + 1 && r.p.rows().last() == Some(&MORE));
        "batte de".chars().for_each(|c| assert!(r.p.char(c as u32)));
        assert_eq!(r.p.text(r.p.rows()[0]), ("Batte de baseball".into(), "Arme".into()));
        r.out.clear();
        r.tap(vk::ENTER);
        assert!(matches!(r.out.pop(), Some(Want::Power(Order::Give(0x29E4_8687)))) && r.p.open, "and another one after it");
        "zz".chars().for_each(|c| assert!(r.p.char(c as u32)));
        assert_eq!(r.p.rows(), [Row::Nothing("Rien ne porte ce nom")]);
        r.tap(vk::ENTER);
        assert!(r.out.is_empty());
        (0..2).for_each(|_| r.tap(vk::BACK));
        assert_eq!((r.p.searched(), r.p.page), (Some("batte de"), Page::Items));
        (0..9).for_each(|_| r.tap(vk::BACK));
        assert_eq!((r.p.page, r.p.typing.as_deref()), (Page::Me, None), "nothing left to rub out: back");
        r.tap(vk::BACK);
        r.choose(Row::Open(Page::Car));
        r.choose(Row::Open(Page::Cars));
        "EMERUS".chars().for_each(|c| assert!(r.p.char(c as u32)));
        r.out.clear();
        r.tap(vk::ENTER);
        assert!(matches!(r.out.pop(), Some(Want::Power(Order::Spawn(0x9132_b1fa_6b15_6c7c)))) && !r.p.open);
        // Closed while one searches: nothing is typed any more.
        assert!(!is_typing() && r.p.typing.is_none() && !r.p.char('a' as u32));
    }

    #[test]
    fn each_line_says_something() {
        let mut p = Rig::with_players().p;
        p.bans = Some(vec![Banned { name: "Max".into(), until: None, why: String::new() }]);
        let pages = [Page::Root, Page::Go, Page::Players, Page::Player(4), Page::Kick(4), Page::BanFor(4), Page::Ban(4, Term::Day), Page::Me, Page::Money, Page::Kit, Page::Items, Page::Cars, Page::Car, Page::Server, Page::Bans, Page::Homes];
        for page in pages {
            p.go(page);
            p.bans = Some(vec![Banned { name: "Max".into(), until: None, why: String::new() }]);
            assert!(!p.title().is_empty());
            for row in p.rows() {
                assert!(!p.text(row).0.is_empty(), "{row:?}");
                assert!(matches!(row, Row::Back | MORE) || !p.about(row).is_empty(), "{row:?}");
            }
        }
    }

    #[test]
    fn a_way_for_the_camera_is_made_while_one_flies() {
        let mut r = Rig::new();
        r.tap(0x75);
        r.choose(Row::Open(Page::Film));
        r.choose(Row::Power(Order::Fly));
        assert!(r.p.open, "the page stays, for the points");
        r.k.as_mut().unwrap().shown.flying = true;
        r.choose(Row::Film(Cut::Point));
        r.choose(Row::Film(Cut::Point));
        assert_eq!(r.cuts(), [Cut::Point; 2]);
        r.k.as_mut().unwrap().film.points = 2;
        r.choose(Row::Open(Page::Lasts));
        r.choose(Row::Film(Cut::Seconds(12)));
        r.choose(Row::Open(Page::Skies));
        r.choose(Row::Film(Cut::Weather(Some(6))));
        assert_eq!(r.p.page, Page::Film);
        assert_eq!(r.cuts(), [Cut::Seconds(12), Cut::Weather(Some(6))]);
        r.choose(Row::Film(Cut::Play));
        assert!(!r.p.open && r.cuts() == [Cut::Play]);
        // In flight with points, the key comes back here.
        r.tap(0x75);
        assert_eq!(r.p.page, Page::Film);
        r.choose(Row::Film(Cut::Hide));
        assert!(!r.p.open && r.cuts() == [Cut::Hide]);
    }
}
