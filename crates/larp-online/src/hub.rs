//! The panel on the left of the game (F5, or what the player bound): how the character walks and
//! looks at the world, the player's group and its members, the invitations received, and where the
//! races and activities will be. The player can go on walking with it open: only the keys that
//! move through the panel are taken from the game, all of them while a name is typed.
//!
//! What it shows is what the server said last ([`Known`]); what the player does goes to the server
//! as one question at a time, and the panel changes when the answer comes.

use std::sync::{Mutex, MutexGuard};

use seventh_house::loot::{Kit, Loot, Tool};
use seventh_proto::MAX_NAME;
use seventh_house::raid::Crew;
use seventh_proto::group::{Group, MOST_MEMBERS, Member, Party};
use seventh_proto::roster::{Answer, Ask, Entry, GroupAsk, Manner};

use crate::menu::vk;
use crate::net::{ASK_PANEL, ASK_PHONE, Shared};

/// The keys the panel takes from the game while it is open.
pub const KEYS: [u8; 7] = [vk::BACK, vk::ENTER, vk::ESCAPE, vk::LEFT, vk::UP, vk::RIGHT, vk::DOWN];

const REPEAT_AFTER_MS: u64 = 380;
const REPEAT_EVERY_MS: u64 = 85;
/// The server answers one question of a player at a time: asked again when it was busy.
const BUSY_AGAIN_MS: u64 = 1_200;
const ANSWER_WAIT_MS: u64 = 10_000;
const NOTE_MS: u64 = 6_000;
const NEAR: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Root,
    Walk,
    Mood,
    /// What one wears, piece by piece ([`crate::wear`]).
    Clothes,
    /// The bag for loot, and the tools.
    Sack,
    Group,
    /// Whom to invite.
    Invite,
    Member(i64),
    Leave,
    Invites,
    /// One received.
    Reply(i64),
    Activities,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Create,
    Rename,
    Invite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Open(Page),
    Walk(u32),
    Mood(u32),
    /// What is worn in a slot, or was.
    Piece(u8),
    AllOn,
    Bag,
    /// Off one's back, on the ground.
    Lay,
    Loot(Loot),
    Worth,
    Tool(Tool),
    Write(Field),
    /// A player close by, by net id.
    Near(u16),
    Member(i64),
    Promote(i64),
    Exclude(i64),
    Leave,
    Back,
    Answer(i64, bool),
    /// The rooms of the heist, on the phone.
    Heist,
    /// Sending loot away, on the phone too ([`crate::haul`]).
    Haul,
    /// What the group's base and its steps are seen on.
    Tablet,
    Soon(&'static str),
    Nothing(&'static str),
}

/// What the server and the game said last.
#[derive(Clone, Debug, Default)]
pub struct Known {
    pub me: Option<Entry>,
    pub party: Party,
    /// The players close by, the closest first.
    pub near: Vec<(u16, String)>,
    pub walks: Vec<u32>,
    pub moods: Vec<u32>,
    pub done: Option<Answer>,
    /// Loot they may send, or that is on its way.
    pub haul: Option<String>,
    pub kit: std::sync::Arc<Kit>,
    pub clothes: Vec<crate::wear::Piece>,
    /// How many its group may be, and its base.
    pub crew: Option<Crew>,
}

/// The players the server tells of, the closest first.
pub(crate) fn near_by(sh: &Shared, my_pos: Option<[f32; 3]>) -> Vec<(u16, String)> {
    let far = |r: &crate::net::RemoteView| {
        let (Some(m), Some(p)) = (my_pos, r.timeline.last_t().and_then(|t| r.timeline.at(t))) else { return f32::MAX };
        (0..3).map(|k| (p.pos[k] - m[k]).powi(2)).sum::<f32>()
    };
    let mut near: Vec<_> =
        sh.remotes.values().filter(|r| r.kind == seventh_proto::ENTITY_PLAYER && !r.name.starts_with('#')).collect();
    near.sort_by(|a, b| far(a).total_cmp(&far(b)));
    near.into_iter().take(NEAR).map(|r| (r.net, r.name.clone())).collect()
}

impl Known {
    pub fn of(sh: &Shared, my_pos: Option<[f32; 3]>) -> Known {
        let (walks, moods) = manners().clone();
        Known {
            me: sh.playing.clone(),
            party: sh.party.clone().unwrap_or_default(),
            near: near_by(sh, my_pos),
            walks,
            moods,
            done: sh.done.clone(),
            haul: sh.haul.line.clone(),
            kit: sh.kit.clone(),
            clothes: crate::wear::pieces(),
            crew: sh.crew,
        }
    }

    pub fn group(&self) -> Option<&Group> {
        self.party.group.as_ref()
    }

    pub fn my_id(&self) -> i64 {
        self.me.as_ref().map_or(0, |m| m.id)
    }

    pub fn chief(&self) -> bool {
        self.group().is_some_and(|g| g.chief == self.my_id())
    }

    fn piece(&self, slot: u8) -> Option<&crate::wear::Piece> {
        self.clothes.iter().find(|p| p.slot == slot)
    }

    pub fn member(&self, id: i64) -> Option<&Member> {
        self.group()?.members.iter().find(|m| m.id == id)
    }
}

#[derive(Debug)]
struct Waiting {
    number: u32,
    ask: Ask,
    /// Told to the player when it is done.
    say: String,
    until: u64,
    again: Option<u64>,
}

/// A line under the panel's rows, for a while.
#[derive(Clone, Debug)]
pub struct Note {
    pub text: String,
    pub good: bool,
    at: u64,
}

impl Note {
    pub(crate) fn new(text: impl Into<String>, good: bool, now: u64) -> Note {
        Note { text: text.into(), good, at: now }
    }

    pub(crate) fn fresh(&self, now: u64) -> bool {
        now.saturating_sub(self.at) < NOTE_MS
    }
}

/// The keys held, and the one that repeats: of this panel and the administrators' ([`crate::admin`]).
#[derive(Debug, Default)]
pub(crate) struct Presses {
    held: Vec<u8>,
    press: Option<(u8, u64)>,
}

impl Presses {
    /// Those just pressed.
    pub(crate) fn fresh(&mut self, down: &[u8]) -> Vec<u8> {
        let before = std::mem::replace(&mut self.held, down.to_vec());
        down.iter().copied().filter(|k| !before.contains(k)).collect()
    }

    /// `key` repeats from a moment later on.
    pub(crate) fn hold(&mut self, key: u8, now: u64) {
        self.press = Some((key, now + REPEAT_AFTER_MS));
    }

    pub(crate) fn drop(&mut self) {
        self.press = None;
    }

    /// The one held long enough, again.
    pub(crate) fn again(&mut self, down: &[u8], open: bool, now: u64) -> Option<u8> {
        let (key, at) = self.press?;
        if !down.contains(&key) || !open {
            self.press = None;
            return None;
        }
        if now < at {
            return None;
        }
        self.press = Some((key, now + REPEAT_EVERY_MS));
        Some(key)
    }
}

/// The line chosen after Up or Down among `n`: round at a press, not while it repeats.
pub(crate) fn moved(focus: usize, n: usize, key: u8, first: bool) -> usize {
    match key {
        vk::UP if first || focus > 0 => (focus + n - 1) % n.max(1),
        vk::DOWN if first || focus + 1 < n => (focus + 1) % n.max(1),
        _ => focus,
    }
}

#[derive(Debug, Default)]
pub struct Hub {
    pub open: bool,
    /// The pages open before this one, and the line chosen on each.
    path: Vec<(Page, usize)>,
    pub page: Page,
    pub focus: usize,
    pub typing: Option<(Field, String)>,
    pub known: Known,
    presses: Presses,
    waiting: Option<Waiting>,
    count: u32,
    note: Option<Note>,
    /// The key that opens it, as the player bound it.
    pub key: u8,
    pub opened_at: u64,
    pub scroll: f32,
}

/// What the keys held become.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Taken {
    /// A name is typed: every key is the panel's.
    pub all: bool,
    /// Those of [`KEYS`].
    pub panel: bool,
}

static HUB: Mutex<Option<Hub>> = Mutex::new(None);
static MANNERS: Mutex<(Vec<u32>, Vec<u32>)> = Mutex::new((Vec::new(), Vec::new()));

pub(crate) fn is_open() -> bool {
    hub().as_ref().is_some_and(|h| h.open)
}

pub(crate) fn hub() -> MutexGuard<'static, Option<Hub>> {
    HUB.lock().unwrap_or_else(|e| e.into_inner())
}

fn manners() -> MutexGuard<'static, (Vec<u32>, Vec<u32>)> {
    MANNERS.lock().unwrap_or_else(|e| e.into_inner())
}

/// From the tick: the walks and moods the player's body has.
pub(crate) fn set_manners(walks: Vec<u32>, moods: Vec<u32>) {
    *manners() = (walks, moods);
}

/// To who invites into a group as large as it may be, and to who would join it.
pub(crate) const FULL: &str = "Le groupe est complet : il faut améliorer Effectif.";

/// The server's no, for the player.
pub(crate) fn refusal(why: &str) -> &'static str {
    match why {
        "group: none" => "Tu n'es pas dans un groupe.",
        "group: chief only" => "Seul le chef du groupe peut le faire.",
        "group: already in one" => "Quitte d'abord ton groupe actuel.",
        "group: nobody of that name" => "Aucun personnage ne porte ce nom.",
        "group: already a member" => "Ce joueur est déjà dans le groupe.",
        "group: already invited" => "Ce joueur est déjà invité.",
        "group: full" => FULL,
        "group: too many invitations" => "Ce joueur a trop d'invitations en attente.",
        "group: invitation gone" => "Cette invitation n'existe plus.",
        "group: not a member" => "Ce joueur n'est plus dans le groupe.",
        "group: no right" => "Ton rôle dans le groupe ne le permet pas.",
        "group: rank" => "Ce membre a un rang égal ou supérieur au tien.",
        "group: chest not empty" => "Vide d'abord le coffre de la base : ce qu'il contient serait perdu.",
        "not in the world" => "Attends d'être dans le monde.",
        _ if why.starts_with("name: ") => "Le nom doit faire entre 2 et 32 caractères.",
        _ => "Le serveur n'a pas pu le faire. Réessaie.",
    }
}

impl Hub {
    pub fn title(&self) -> String {
        match self.page {
            Page::Root => "Menu en ligne".into(),
            Page::Walk => "Démarche".into(),
            Page::Mood => "Humeur".into(),
            Page::Clothes => "Tenue".into(),
            Page::Sack => "Sac".into(),
            Page::Group => self.known.group().map_or("Groupe".into(), |g| g.name.clone()),
            Page::Invite => "Inviter un joueur".into(),
            Page::Member(id) => self.known.member(id).map_or(String::new(), |m| m.name.clone()),
            Page::Leave => "Quitter le groupe ?".into(),
            Page::Invites => "Mes invitations".into(),
            Page::Reply(g) => self.invite(g).map_or(String::new(), |i| i.name.clone()),
            Page::Activities => "Courses et activités".into(),
        }
    }

    fn invite(&self, group: i64) -> Option<&seventh_proto::group::Invite> {
        self.known.party.invites.iter().find(|i| i.group == group)
    }

    pub fn rows(&self) -> Vec<Row> {
        let k = &self.known;
        match self.page {
            Page::Root => {
                let mut rows = [Page::Walk, Page::Mood, Page::Clothes, Page::Sack, Page::Group, Page::Invites, Page::Activities].map(Row::Open).to_vec();
                if k.crew.is_some_and(|c| c.base != 0) {
                    rows.insert(5, Row::Tablet);
                }
                rows.extend(k.haul.as_ref().map(|_| Row::Haul));
                rows
            }
            Page::Walk => std::iter::once(0).chain(k.walks.iter().copied()).map(Row::Walk).collect(),
            Page::Mood => std::iter::once(0).chain(k.moods.iter().copied()).map(Row::Mood).collect(),
            Page::Clothes if k.clothes.is_empty() => vec![Row::Nothing("Un instant…")],
            Page::Clothes => {
                let mut rows: Vec<Row> = k.clothes.iter().map(|p| Row::Piece(p.slot)).collect();
                rows.extend(k.clothes.iter().any(|p| !p.on).then_some(Row::AllOn));
                rows
            }
            Page::Sack => {
                let mut rows = if k.kit.bag.is_some() { vec![Row::Bag, Row::Lay] } else { vec![Row::Nothing("Tu n'as pas de sac sur le dos")] };
                rows.extend(k.kit.load.0.keys().map(|l| Row::Loot(*l)));
                rows.extend((!k.kit.load.is_empty()).then_some(Row::Worth));
                rows.extend(k.kit.tools.iter().map(|t| Row::Tool(t.0)));
                rows
            }
            Page::Group => match k.group() {
                None => vec![Row::Write(Field::Create), Row::Open(Page::Invites)],
                Some(g) => {
                    let mut rows = vec![Row::Open(Page::Activities), Row::Open(Page::Invite)];
                    rows.extend(g.members.iter().map(|m| Row::Member(m.id)));
                    if k.chief() {
                        rows.push(Row::Write(Field::Rename));
                    }
                    rows.push(Row::Open(Page::Leave));
                    rows
                }
            },
            Page::Invite => {
                let mut rows = vec![Row::Write(Field::Invite)];
                let invited = |name: &str| {
                    k.group().is_some_and(|g| g.members.iter().map(|m| &m.name).chain(&g.invited).any(|n| n == name))
                };
                rows.extend(k.near.iter().filter(|n| !invited(&n.1)).map(|n| Row::Near(n.0)));
                if rows.len() == 1 {
                    rows.push(Row::Nothing("Personne d'autre près de toi"));
                }
                rows
            }
            Page::Member(id) => vec![Row::Promote(id), Row::Exclude(id)],
            Page::Leave => vec![Row::Back, Row::Leave],
            Page::Invites if k.party.invites.is_empty() => vec![Row::Nothing("Aucune invitation")],
            Page::Invites => k.party.invites.iter().map(|i| Row::Open(Page::Reply(i.group))).collect(),
            Page::Reply(g) => vec![Row::Answer(g, true), Row::Answer(g, false)],
            Page::Activities => vec![Row::Heist, Row::Soon("Courses")],
        }
    }

    /// What a line says, and what it has on its right.
    pub fn text(&self, row: Row) -> (String, String) {
        let k = &self.known;
        let manner = k.me.as_ref().map_or(Manner::default(), |m| m.manner);
        let near = |net: u16| k.near.iter().find(|n| n.0 == net).map_or(String::new(), |n| n.1.clone());
        let (l, r): (String, String) = match row {
            Row::Open(Page::Walk) => ("Démarche".into(), crate::manner::walk_name(manner.walk, &k.walks)),
            Row::Open(Page::Mood) => ("Humeur".into(), crate::manner::mood_name(manner.mood, &k.moods)),
            Row::Open(Page::Clothes) => ("Tenue".into(), String::new()),
            Row::Open(Page::Sack) => ("Sac".into(), crate::sack::of_kit(&k.kit)),
            Row::Piece(slot) => (k.piece(slot).map_or(String::new(), |p| p.name.clone()), crate::menu::slot_name(slot).into()),
            Row::AllOn => ("Tout remettre".into(), String::new()),
            Row::Bag => (k.kit.bag.map_or(String::new(), |b| b.sold().name.into()), crate::sack::of_kit(&k.kit)),
            Row::Lay => ("Enlever le sac".into(), "Au sol".into()),
            Row::Loot(l) => {
                let n = k.kit.load.n(l);
                (l.info().name.into(), format!("×{} · {} kg", crate::ui::spaced(n.into()), crate::sack::kilos(l.info().grams * i64::from(n))))
            }
            Row::Worth => ("Valeur en livraison".into(), crate::shops::dollars(k.kit.load.price())),
            Row::Tool(t) => {
                let n = k.kit.uses(t);
                (t.sold().name.into(), format!("{n} usage{}", if n > 1 { "s" } else { "" }))
            }
            Row::Open(Page::Group) => ("Groupe".into(), k.group().map_or("Aucun".into(), |g| g.name.clone())),
            Row::Open(Page::Invites) => ("Mes invitations".into(), k.party.invites.len().to_string()),
            Row::Open(Page::Activities) => ("Courses et activités".into(), "Braquage".into()),
            Row::Open(Page::Invite) => {
                let g = k.group();
                ("Inviter un joueur".into(), format!("{} / {}", g.map_or(0, |g| g.members.len()), k.crew.map_or(MOST_MEMBERS, |c| c.most.into())))
            }
            Row::Open(Page::Leave) => ("Quitter le groupe".into(), String::new()),
            Row::Open(Page::Reply(g)) => {
                self.invite(g).map_or_else(Default::default, |i| (i.name.clone(), format!("de {}", i.from)))
            }
            Row::Open(Page::Root | Page::Member(_)) => Default::default(),
            Row::Walk(w) => (crate::manner::walk_name(w, &k.walks), String::new()),
            Row::Mood(m) => (crate::manner::mood_name(m, &k.moods), String::new()),
            Row::Write(f) => {
                if let Some((_, typed)) = self.typing.as_ref().filter(|t| t.0 == f) {
                    return (format!("{typed}_"), String::new());
                }
                let l = match f {
                    Field::Create => "Créer un groupe",
                    Field::Rename => "Renommer le groupe",
                    Field::Invite => "Écrire son nom",
                };
                (l.into(), String::new())
            }
            Row::Near(net) => (near(net), "Près de toi".into()),
            Row::Member(id) => {
                let Some(m) = k.member(id) else { return Default::default() };
                let chief = k.group().is_some_and(|g| g.chief == id);
                let r = match (chief, m.net != 0) {
                    (true, true) => "Chef",
                    (true, false) => "Chef · hors ligne",
                    (false, true) => "En ligne",
                    (false, false) => "Hors ligne",
                };
                (m.name.clone(), r.into())
            }
            Row::Promote(_) => ("Nommer chef".into(), String::new()),
            Row::Exclude(_) => ("Exclure du groupe".into(), String::new()),
            Row::Leave => ("Oui, quitter".into(), String::new()),
            Row::Back => ("Non, rester".into(), String::new()),
            Row::Answer(_, true) => ("Accepter".into(), String::new()),
            Row::Answer(_, false) => ("Refuser".into(), String::new()),
            Row::Heist => ("Braquage".into(), "Sur ton téléphone".into()),
            Row::Haul => ("Livraisons".into(), k.haul.clone().unwrap_or_default()),
            Row::Tablet => ("Tablette".into(), "Base du groupe".into()),
            Row::Soon(name) => (name.into(), "Bientôt".into()),
            Row::Nothing(text) => (text.into(), String::new()),
        };
        (l, r)
    }

    /// One sentence about the line chosen.
    pub fn about(&self, row: Row) -> String {
        let k = &self.known;
        match row {
            Row::Write(_) if self.typing.is_some() => "Entre 2 et 32 caractères.".into(),
            Row::Open(Page::Walk) | Row::Walk(_) => "La façon dont ton personnage marche.".into(),
            Row::Open(Page::Mood) | Row::Mood(_) => "L'expression de son visage.".into(),
            Row::Open(Page::Clothes) => "Enlève et remets tes vêtements un par un.".into(),
            Row::Open(Page::Sack) => "Ton butin et tes outils.".into(),
            Row::Piece(slot) => match k.piece(slot) {
                Some(p) if p.stays => "Ton personnage est venu avec : change-la d'abord dans un magasin.".into(),
                Some(p) if p.on => "Enlève cette pièce. Les autres te voient comme tu es.".into(),
                _ => "Remets-la comme elle était.".into(),
            },
            Row::AllOn => "Tout ce que tu as enlevé revient comme c'était.".into(),
            Row::Bag => format!("Il reste {} kg de place.", crate::sack::kilos(k.kit.room_left())),
            Row::Nothing(_) if self.page == Page::Sack => "Il en faut un pour porter du butin. Yasmani en vend.".into(),
            Row::Lay => "Il reste au sol avec son contenu. Pour le ranger, ouvre un coffre de véhicule ou un stockage.".into(),
            Row::Loot(l) => format!("{} pièce, en livraison.", crate::shops::dollars(l.info().price)),
            Row::Worth => "Avant le bonus de ton groupe.".into(),
            Row::Tool(_) => "Il casse quand il n'a plus d'usages.".into(),
            Row::Open(Page::Group) if k.group().is_none() => "Crée un groupe pour jouer avec tes amis.".into(),
            Row::Open(Page::Group) => "Tes membres, les invitations et les réglages du groupe.".into(),
            Row::Open(Page::Invites) => "Les groupes qui veulent de toi.".into(),
            Row::Open(Page::Activities) => "À faire seul ou avec ton groupe.".into(),
            Row::Heist => "Deux équipes, de 3 contre 3 à 6 contre 6. Ouvre l'appli Activités de ton téléphone.".into(),
            Row::Haul => "Vends ton butin en le livrant. En route, on peut te le voler.".into(),
            Row::Tablet => "Ta base, ses améliorations, les membres et le compte du groupe.".into(),
            Row::Soon(_) => "Pas encore disponible.".into(),
            Row::Open(Page::Invite) => match k.group().map(|g| g.invited.join(", ")).filter(|s| !s.is_empty()) {
                Some(who) => format!("En attente : {who}."),
                None => "Par son nom, même s'il n'est pas en ligne.".into(),
            },
            Row::Open(Page::Leave) => "Le groupe continue sans toi. Si tu es le dernier, il disparaît et son argent va sur ton compte.".into(),
            Row::Write(Field::Create) => "Choisis son nom, puis invite des joueurs. À plusieurs, vous gagnez plus d'XP.".into(),
            Row::Write(Field::Rename) => "Tous les membres verront le nouveau nom.".into(),
            Row::Write(Field::Invite) => "Le nom exact de son personnage.".into(),
            Row::Near(_) => "Lui envoyer une invitation.".into(),
            Row::Member(id) if k.chief() && id != k.my_id() => "Le nommer chef ou l'exclure.".into(),
            Row::Member(id) => k.member(id).map_or(String::new(), |m| format!("Niveau {} · {}", m.level, crate::rank::tier_of(m.level).name)),
            Row::Promote(_) => "Tu ne seras plus le chef.".into(),
            Row::Exclude(_) => "Il pourra être invité à nouveau.".into(),
            Row::Leave if k.chief() => "Le plus ancien membre deviendra le chef.".into(),
            Row::Answer(_, true) if k.group().is_some() => "Quitte d'abord ton groupe actuel.".into(),
            Row::Answer(g, _) => self.invite(g).map_or(String::new(), |i| format!("{} t'invite.", i.from)),
            _ => String::new(),
        }
    }

    /// Whether the line is what the character has now.
    pub fn is_on(&self, row: Row) -> bool {
        let m = self.known.me.as_ref().map_or(Manner::default(), |m| m.manner);
        matches!(row, Row::Walk(w) if w == m.walk) || matches!(row, Row::Mood(x) if x == m.mood)
    }

    pub fn note(&self, now: u64) -> Option<&Note> {
        self.note.as_ref().filter(|n| n.fresh(now))
    }

    pub fn busy(&self) -> bool {
        self.waiting.is_some()
    }

    fn say(&mut self, text: impl Into<String>, good: bool, now: u64) {
        self.note = Some(Note::new(text, good, now));
    }

    fn go(&mut self, page: Page) {
        self.path.push((self.page, self.focus));
        (self.page, self.focus, self.scroll) = (page, 0, 0.0);
        // A list opens on what is chosen.
        self.focus = self.rows().iter().position(|r| self.is_on(*r)).unwrap_or(0);
    }

    fn back(&mut self) {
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

    fn ask(&mut self, ask: Ask, say: impl Into<String>, now: u64) {
        if self.waiting.is_none() {
            self.note = None;
            self.waiting =
                Some(Waiting { number: 0, ask, say: say.into(), until: now + ANSWER_WAIT_MS, again: Some(now) });
        }
    }

    fn enter(&mut self, now: u64) {
        let Some(&row) = self.rows().get(self.focus) else { return };
        let k = &self.known;
        let id = k.my_id();
        let manner = k.me.as_ref().map_or(Manner::default(), |m| m.manner);
        match row {
            Row::Open(page) => self.go(page),
            Row::Walk(walk) if walk != manner.walk => self.ask(Ask::Manner { id, manner: Manner { walk, ..manner } }, "", now),
            Row::Mood(mood) if mood != manner.mood => self.ask(Ask::Manner { id, manner: Manner { mood, ..manner } }, "", now),
            Row::Write(field) => {
                let start = match (field, k.group()) {
                    (Field::Rename, Some(g)) => g.name.clone(),
                    _ => String::new(),
                };
                self.typing = Some((field, start));
            }
            Row::Piece(slot) => match k.piece(slot) {
                Some(p) if p.stays => self.say("Cette pièce ne s'enlève pas.", false, now),
                _ => crate::wear::ask(crate::wear::Wish::Turn(slot)),
            },
            Row::AllOn => crate::wear::ask(crate::wear::Wish::AllOn),
            Row::Near(net) => {
                if let Some((_, name)) = k.near.iter().find(|n| n.0 == net).cloned() {
                    self.invites(name, now);
                }
            }
            Row::Member(m) if k.chief() && m != id => self.go(Page::Member(m)),
            Row::Promote(id) => self.ask(Ask::Group(GroupAsk::Promote { id }), "C'est fait.", now),
            Row::Exclude(id) => self.ask(Ask::Group(GroupAsk::Exclude { id }), "C'est fait.", now),
            Row::Leave => self.ask(Ask::Group(GroupAsk::Leave), "Tu as quitté le groupe.", now),
            Row::Back => self.back(),
            Row::Answer(group, yes) => {
                let say = if yes { "Tu es dans le groupe." } else { "Invitation refusée." };
                self.ask(Ask::Group(GroupAsk::Reply { group, yes }), say, now);
            }
            Row::Heist => {
                self.close();
                crate::phone::open();
            }
            Row::Haul => {
                self.close();
                crate::phone::open_on("haul");
            }
            Row::Tablet => {
                self.close();
                crate::tablet::open();
            }
            Row::Lay => {
                self.close();
                crate::homes::lay_bag();
            }
            Row::Soon(_) => self.say("Pas encore disponible.", false, now),
            _ => {}
        }
    }

    fn invites(&mut self, name: String, now: u64) {
        let say = format!("Invitation envoyée à {name}.");
        self.ask(Ask::Group(GroupAsk::Invite { name }), say, now);
    }

    fn typed_whole(&mut self, now: u64) {
        let Some((field, name)) = self.typing.take() else { return };
        let name = name.trim().to_string();
        if name.is_empty() {
            return;
        }
        if !(2..=MAX_NAME).contains(&name.len()) {
            self.typing = Some((field, name));
            return self.say("Le nom doit faire entre 2 et 32 caractères.", false, now);
        }
        match field {
            Field::Create => self.ask(Ask::Group(GroupAsk::Create { name }), "Groupe créé.", now),
            Field::Rename => self.ask(Ask::Group(GroupAsk::Rename { name }), "Nom changé.", now),
            Field::Invite => self.invites(name, now),
        }
    }

    /// A typed character; whether the panel took it.
    pub fn char(&mut self, c: u32) -> bool {
        let Some((_, name)) = self.typing.as_mut().filter(|_| self.open) else { return false };
        if let Some(ch) = char::from_u32(c).filter(|c| !c.is_control())
            && name.len() + ch.len_utf8() <= MAX_NAME
        {
            name.push(ch);
        }
        true
    }

    fn press(&mut self, key: u8, first: bool, now: u64) {
        if self.typing.is_some() {
            match key {
                vk::BACK => {
                    if let Some((_, name)) = &mut self.typing {
                        name.pop();
                    }
                }
                vk::ENTER if first => self.typed_whole(now),
                vk::ESCAPE if first => self.typing = None,
                _ => {}
            }
            return;
        }
        let n = self.rows().len();
        match key {
            vk::UP | vk::DOWN => self.focus = moved(self.focus, n, key, first),
            vk::ENTER | vk::RIGHT if first => {
                let opens = matches!(self.rows().get(self.focus), Some(Row::Open(_) | Row::Member(_)));
                if key == vk::ENTER || opens {
                    self.enter(now);
                }
            }
            vk::BACK | vk::LEFT if first && !self.path.is_empty() => self.back(),
            vk::BACK | vk::ESCAPE if first => self.back(),
            _ => {}
        }
    }

    /// One poll: the keys held, those that open the panel, and what is known. `may`: the player is
    /// in the world and nothing else has the screen. A question goes with its number.
    pub fn poll(&mut self, down: &[u8], open_keys: &[u8], may: bool, now: u64, known: Known) -> (Taken, Option<(u32, Ask)>) {
        self.known = known;
        let fresh = self.presses.fresh(down);
        if let Some(&k) = open_keys.first() {
            self.key = k;
        }
        if !may {
            self.close();
            (self.waiting, self.note) = (None, None);
            return Default::default();
        }
        self.settle();
        let was_open = self.open;
        for key in fresh {
            if open_keys.contains(&key) && self.typing.is_none() {
                if self.open {
                    self.close();
                } else {
                    (self.open, self.opened_at, self.note) = (true, now, None);
                }
            } else if self.open && KEYS.contains(&key) {
                self.presses.hold(key, now);
                self.press(key, true, now);
            }
        }
        if let Some(key) = self.presses.again(down, self.open, now) {
            self.press(key, false, now);
        }
        self.focus = self.focus.min(self.rows().len().saturating_sub(1));
        if self.open && self.page == Page::Clothes {
            crate::wear::watch(now);
        }
        let ask = self.exchange(now);
        (Taken { all: self.open && self.typing.is_some(), panel: self.open || was_open }, ask)
    }

    /// Pages about someone or something that is gone close.
    fn settle(&mut self) {
        let k = &self.known;
        let there = |p: Page| match p {
            Page::Invite | Page::Leave => k.group().is_some(),
            Page::Member(id) => k.chief() && id != k.my_id() && k.member(id).is_some(),
            Page::Reply(g) => k.party.invites.iter().any(|i| i.group == g),
            _ => true,
        };
        if !there(self.page) {
            self.typing = None;
            while let Some((page, focus)) = self.path.pop() {
                (self.page, self.focus) = (page, focus);
                if there(page) {
                    break;
                }
            }
        }
        let member = self.known.group().is_some();
        if let Some((Field::Rename | Field::Invite, _)) = self.typing.as_ref().filter(|_| !member) {
            self.typing = None;
        }
    }

    /// The question under way: sent, sent again when the server was busy, its answer told.
    fn exchange(&mut self, now: u64) -> Option<(u32, Ask)> {
        let w = self.waiting.as_mut()?;
        if let Some(at) = w.again {
            if now < at {
                return None;
            }
            w.again = None;
            self.count = (self.count + 1) % (ASK_PHONE - ASK_PANEL);
            w.number = ASK_PANEL + self.count;
            return Some((w.number, w.ask.clone()));
        }
        let result = self.known.done.as_ref().filter(|d| d.ask == w.number).map(|d| d.result.clone());
        match result {
            None if now < w.until => {}
            Some(Err(why)) if why == "server busy" && now < w.until => w.again = Some(now + BUSY_AGAIN_MS),
            None => {
                self.waiting = None;
                self.say("Le serveur ne répond pas. Réessaie.", false, now);
            }
            Some(Err(why)) => {
                self.waiting = None;
                self.say(refusal(&why), false, now);
            }
            Some(Ok(_)) => {
                if let Some(w) = self.waiting.take()
                    && !w.say.is_empty()
                {
                    self.say(w.say, true, now);
                }
            }
        }
        None
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use seventh_proto::Look;
    use seventh_proto::group::Invite;
    use seventh_proto::look::{BOTTOM, JACKET, SHOES, WATCH};

    pub(crate) fn known(group: bool, chief: i64) -> Known {
        let member = |id, name: &str, level, net| Member { id, name: name.into(), level, net };
        let members =
            vec![member(4, "Ana", 128, 1), member(5, "Zoë", 31, 2), member(6, "Marcus", 1000, 0)];
        let look = Look::plain(seventh_proto::wardrobe::WOMAN);
        Known {
            me: Some(Entry { id: 4, name: "Ana".into(), look, money: 0, xp: 170_000, manner: Manner::default() }),
            party: Party {
                group: group.then(|| Group { id: 9, name: "Les Rôdeurs".into(), chief, members, invited: vec!["Paul".into()] }),
                invites: vec![Invite { group: 12, name: "Nord".into(), from: "Bob".into() }],
            },
            near: vec![(2, "Zoë".into()), (7, "Lou".into())],
            walks: vec![crate::clothes::joaat("", "casual"), 77],
            moods: crate::manner::moods().collect(),
            done: None,
            haul: None,
            kit: Kit {
                bag: Some(seventh_house::loot::Bag::Sport),
                load: seventh_house::loot::Load([(Loot::Bills, 9), (Loot::Watch, 4), (Loot::Gem, 3)].into()),
                tools: vec![(Tool::Crowbar, 21), (Tool::SnapGun, 1)],
            }
            .into(),
            clothes: [(JACKET, true, false), (BOTTOM, true, false), (SHOES, false, false), (WATCH, true, true)]
                .map(|(slot, on, stays)| crate::wear::Piece { slot, name: format!("{} 4", crate::menu::slot_name(slot)), on, stays })
                .into(),
            crew: None,
        }
    }

    struct Rig {
        h: Hub,
        k: Known,
        now: u64,
        asked: Option<(u32, Ask)>,
    }

    impl Rig {
        fn new(k: Known) -> Rig {
            Rig { h: Hub::default(), k, now: 1_000, asked: None }
        }

        fn poll(&mut self, down: &[u8]) -> Taken {
            self.now += 8;
            let (taken, ask) = self.h.poll(down, &[0x74], true, self.now, self.k.clone());
            self.asked = ask.or(self.asked.take());
            taken
        }

        fn tap(&mut self, key: u8) {
            self.poll(&[key]);
            self.poll(&[]);
        }

        fn choose(&mut self, row: Row) {
            for _ in 0..60 {
                if self.h.rows()[self.h.focus] == row {
                    return self.tap(vk::ENTER);
                }
                self.tap(vk::DOWN);
            }
            panic!("{row:?} is not in {:?}", self.h.rows());
        }

        fn write(&mut self, s: &str) {
            s.chars().for_each(|c| assert!(self.h.char(c as u32)));
            self.tap(vk::ENTER);
        }

        fn answer(&mut self, result: Result<i64, &str>) -> Ask {
            let (ask, what) = self.asked.take().expect("nothing asked");
            self.k.done = Some(Answer { ask, result: result.map_err(Into::into) });
            self.poll(&[]);
            what
        }
    }

    #[test]
    fn the_panel_takes_its_keys_only_while_open_and_until_they_are_let_go() {
        let mut r = Rig::new(known(false, 0));
        assert_eq!(r.poll(&[vk::DOWN]), Taken::default());
        assert!(!r.h.char('a' as u32));
        assert_eq!(r.poll(&[0x74]), Taken { all: false, panel: true });
        r.poll(&[]);
        r.tap(vk::DOWN);
        r.tap(vk::UP);
        r.tap(vk::UP);
        assert_eq!(r.h.focus, 6, "round");
        assert_eq!(r.poll(&[vk::ESCAPE]), Taken { all: false, panel: true });
        assert!(!r.h.open);
        r.tap(0x74);
        r.choose(Row::Open(Page::Group));
        r.choose(Row::Write(Field::Create));
        assert_eq!(r.poll(&[0x74]), Taken { all: true, panel: true }, "typing: the key does not close it");
        r.poll(&[]);
        r.tap(vk::ESCAPE);
        assert!(r.h.open && r.h.typing.is_none() && r.h.page == Page::Group);
        r.tap(vk::LEFT);
        assert_eq!((r.h.page, r.h.focus), (Page::Root, 4));
        // Not in the world any more.
        assert_eq!(r.h.poll(&[], &[0x74], false, r.now, r.k.clone()).0, Taken::default());
        assert!(!r.h.open);
    }

    #[test]
    fn a_walk_and_a_mood_are_chosen() {
        let mut r = Rig::new(known(false, 0));
        r.tap(0x74);
        r.choose(Row::Open(Page::Walk));
        assert_eq!(r.h.text(Row::Walk(77)).0, "Style 1");
        r.choose(Row::Walk(77));
        let manner = Manner { walk: 77, mood: 0 };
        assert_eq!(r.answer(Ok(4)), Ask::Manner { id: 4, manner });
        r.k.me.as_mut().unwrap().manner = manner;
        r.poll(&[]);
        assert!(r.h.is_on(Row::Walk(77)));
        r.tap(vk::ENTER);
        assert!(r.asked.is_none(), "it has it already");
        r.tap(vk::BACK);
        r.choose(Row::Open(Page::Mood));
        r.tap(vk::DOWN);
        r.tap(vk::ENTER);
        assert_eq!(r.answer(Ok(4)), Ask::Manner { id: 4, manner: Manner { walk: 77, mood: r.k.moods[0] } });
    }

    #[test]
    fn the_bag_and_the_clothes_are_listed_line_by_line() {
        let mut r = Rig::new(known(false, 0));
        r.tap(0x74);
        r.choose(Row::Open(Page::Sack));
        let says = |h: &Hub| h.rows().into_iter().map(|row| h.text(row)).map(|(l, r)| format!("{l}: {r}")).collect::<Vec<_>>();
        let all = ["Sac de sport: 10,1 / 30 kg", "Enlever le sac: Au sol", "Billets marqués: ×9 · 9 kg", "Montre de luxe: ×4 · 0,8 kg", "Pierres précieuses: ×3 · 0,3 kg"];
        assert_eq!(says(&r.h)[..5], all);
        assert_eq!(says(&r.h)[5..], ["Valeur en livraison: 14 100 $", "Pied-de-biche: 21 usages", "Pistolet à crocheter: 1 usage"]);
        r.k.kit = Kit::default().into();
        r.poll(&[]);
        assert_eq!(r.h.rows(), [Row::Nothing("Tu n'as pas de sac sur le dos")]);
        r.tap(vk::BACK);
        r.choose(Row::Open(Page::Clothes));
        assert_eq!(r.h.rows(), [Row::Piece(JACKET), Row::Piece(BOTTOM), Row::Piece(SHOES), Row::Piece(WATCH), Row::AllOn]);
        r.choose(Row::Piece(WATCH));
        assert!(r.h.note(r.now).is_some_and(|n| !n.good), "it came with the person");
        r.k.clothes.iter_mut().for_each(|p| p.on = true);
        r.poll(&[]);
        assert!(!r.h.rows().contains(&Row::AllOn));
    }

    #[test]
    fn a_group_is_made_filled_and_left() {
        let mut r = Rig::new(known(false, 0));
        r.tap(0x74);
        r.choose(Row::Open(Page::Group));
        r.choose(Row::Write(Field::Create));
        r.write("L");
        assert!(r.asked.is_none() && r.h.note(r.now).is_some_and(|n| !n.good));
        r.write("es Rôdeurs");
        // Busy: asked again a little later, with another number.
        let first = r.asked.as_ref().unwrap().0;
        r.answer(Err("server busy"));
        r.now += BUSY_AGAIN_MS;
        r.poll(&[]);
        r.poll(&[]);
        assert_ne!(r.asked.as_ref().unwrap().0, first);
        assert_eq!(r.answer(Ok(9)), Ask::Group(GroupAsk::Create { name: "Les Rôdeurs".into() }));
        r.k = Known { done: r.k.done.clone(), ..known(true, 4) };
        r.poll(&[]);
        assert_eq!(r.h.title(), "Les Rôdeurs");
        r.choose(Row::Open(Page::Invite));
        // Zoë is in it already.
        assert_eq!(r.h.rows(), [Row::Write(Field::Invite), Row::Near(7)]);
        r.choose(Row::Near(7));
        assert_eq!(r.answer(Err("group: already invited")), Ask::Group(GroupAsk::Invite { name: "Lou".into() }));
        assert_eq!(r.h.note(r.now).unwrap().text, "Ce joueur est déjà invité.");
        r.tap(vk::BACK);
        r.choose(Row::Member(5));
        r.choose(Row::Exclude(5));
        assert_eq!(r.answer(Ok(9)), Ask::Group(GroupAsk::Exclude { id: 5 }));
        r.k.party.group.as_mut().unwrap().members.remove(1);
        r.poll(&[]);
        assert_eq!(r.h.page, Page::Group, "nobody to show there any more");
        r.choose(Row::Member(4));
        assert_eq!(r.h.page, Page::Group, "myself");
        r.choose(Row::Open(Page::Leave));
        assert_eq!(r.h.rows()[r.h.focus], Row::Back, "not by a slip");
        r.choose(Row::Leave);
        assert_eq!(r.answer(Ok(0)), Ask::Group(GroupAsk::Leave));
    }

    #[test]
    fn the_tablet_comes_with_a_base_and_the_group_shows_how_many_it_may_be() {
        let mut r = Rig::new(known(true, 4));
        r.k.crew = Some(Crew { most: 6, base: 0 });
        r.tap(0x74);
        assert!(!r.h.rows().contains(&Row::Tablet));
        r.h.known = r.k.clone();
        assert_eq!(r.h.text(Row::Open(Page::Invite)).1, "3 / 6");
        r.k.crew = Some(Crew { most: 8, base: 3 });
        r.poll(&[]);
        r.choose(Row::Tablet);
        assert!(!r.h.open, "the tablet has the screen");
    }

    #[test]
    fn a_member_does_not_rule_and_an_invitation_is_answered() {
        let mut r = Rig::new(known(true, 5));
        r.tap(0x74);
        r.choose(Row::Open(Page::Group));
        assert!(!r.h.rows().contains(&Row::Write(Field::Rename)));
        r.choose(Row::Member(5));
        assert_eq!(r.h.page, Page::Group);
        r.tap(vk::BACK);
        r.k = known(false, 0);
        r.choose(Row::Open(Page::Invites));
        r.choose(Row::Open(Page::Reply(12)));
        r.choose(Row::Answer(12, true));
        r.k.party.invites.clear();
        assert_eq!(r.answer(Ok(12)), Ask::Group(GroupAsk::Reply { group: 12, yes: true }));
        assert_eq!((r.h.page, r.h.rows().len()), (Page::Invites, 1));
        // No answer at all.
        r.k = known(false, 0);
        r.poll(&[]);
        r.choose(Row::Open(Page::Reply(12)));
        r.choose(Row::Answer(12, false));
        r.now += ANSWER_WAIT_MS;
        r.poll(&[]);
        assert!(!r.h.busy() && r.h.note(r.now).is_some_and(|n| !n.good));
    }
}
