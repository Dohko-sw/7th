//! What the player does, shown on their Discord profile (`docs/presence.md`): by the launcher, and
//! by the game, that takes its place while it runs.
//!
//! The Discord program on the same PC listens on a named pipe; a game says there which application
//! it is and what its player does. Nothing goes over the network from here, no account and no
//! secret is involved, and Discord forgets it all when the pipe closes, so also when the game
//! ends in any way. Without Discord, a thread tries again now and then and nothing else happens.
//!
//! Neither the character's name, nor the group's, nor the server's address is ever told.

use std::io::{self, Read, Write};
use std::time::Duration;

use serde_json::{Value, json};

/// The application of this project on Discord (<https://discord.com/developers/applications>):
/// its name is the one shown after "Playing". Public, like every application's id. Empty: the
/// project has none yet and nothing starts. `LARP_DISCORD_APP`, then [`APP_FILE`], take its place.
pub const APP: &str = "";

/// A file with such an id alone in it, beside the program or in the folder above.
pub const APP_FILE: &str = "discord-app.txt";

/// The picture: the logo of the public repository, that nobody has to load into Discord.
const PICTURE: &str =
    "https://raw.githubusercontent.com/Dohko-sw/7th/main/launcher/apps/seventh/assets/images/logo-7th-round.png";

/// How often the player's state is looked at. Discord takes five changes every 20 s.
const LOOK: Duration = Duration::from_secs(5);
/// Between two tries to find Discord.
const SEARCH: Duration = Duration::from_secs(20);
/// No answer of Discord's is that long; anything longer is not Discord.
const MOST_BYTES: usize = 64 * 1024;

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;

/// What the player does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Now {
    /// In the launcher; `preparing`: it makes the shader cache.
    Launcher { preparing: bool },
    Story(Story),
    /// On the way to the server.
    Joining,
    /// Connected, no character in the world yet.
    Choosing,
    Online {
        level: u16,
        /// On the server, them included.
        players: u32,
        /// Members of the player's group that are in the world, them included; 0: no group.
        group: u32,
    },
}

/// The story, as far as the game says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Story {
    /// Who of the story is played.
    pub who: Option<&'static str>,
    pub mission: bool,
    /// The police's stars.
    pub stars: u8,
    pub doing: Doing,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Doing {
    /// Nothing known: this version of the game cannot be asked.
    #[default]
    Unknown,
    /// The game is starting or loads.
    Starting,
    Paused,
    Bench,
    OnFoot,
    Swimming,
    /// In a vehicle, with its name if it has one.
    Riding(Option<&'static str>),
}

impl Story {
    /// The second line: two things at most, what matters first.
    fn said(&self) -> Option<String> {
        let doing = match self.doing {
            Doing::Unknown => return None,
            Doing::Starting => return Some("Lance la partie".into()),
            Doing::Paused => return Some("En pause".into()),
            Doing::Bench => return Some("Fait un benchmark".into()),
            Doing::OnFoot => "à pied".to_owned(),
            Doing::Swimming => "à la nage".to_owned(),
            Doing::Riding(None) => "en véhicule".to_owned(),
            Doing::Riding(Some(name)) => format!("en véhicule ({name})"),
        };
        let stars = match self.stars {
            0 => None,
            1 => Some("recherché, 1 étoile".to_owned()),
            n => Some(format!("recherché, {n} étoiles")),
        };
        let all: Vec<String> = [self.mission.then(|| "en mission".to_owned()), stars, Some(doing)].into_iter().flatten().take(2).collect();
        let line = all.join(", ");
        let mut c = line.chars();
        Some(c.next().map(char::to_uppercase).into_iter().flatten().chain(c).collect())
    }
}

/// Whether `value` can be an application's id.
fn is_app(value: &str) -> bool {
    (17..=20).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit())
}

/// The application to show, if the player wants one shown. `switch` is `LARP_DISCORD`, `app` is
/// `LARP_DISCORD_APP`.
fn chosen(switch: Option<&str>, app: Option<&str>) -> Option<String> {
    if switch.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")) {
        return None;
    }
    let app = app.map(str::trim).filter(|v| !v.is_empty()).unwrap_or(APP);
    is_app(app).then(|| app.to_owned())
}

/// The activity as Discord takes it. `since`: seconds since 1970 when the game started.
pub fn activity(now: Now, since: u64) -> Value {
    let (details, state) = match now {
        Now::Launcher { preparing } => ("Dans le launcher".to_owned(), preparing.then(|| "Prépare les shaders".to_owned())),
        Now::Story(story) => {
            (story.who.map_or("Mode histoire".to_owned(), |who| format!("Mode histoire, avec {who}")), story.said())
        }
        Now::Joining => ("Mode en ligne".to_owned(), Some("Connexion au serveur".to_owned())),
        Now::Choosing => ("Mode en ligne".to_owned(), Some("Choisit son personnage".to_owned())),
        Now::Online { level, players, group } => {
            let players = players.max(1);
            let mut state = format!("{players} joueur{} sur le serveur", if players > 1 { "s" } else { "" });
            if group > 1 {
                state += &format!(", en groupe de {group}");
            }
            (format!("En ligne, niveau {level}"), Some(state))
        }
    };
    let mut out = json!({
        "details": details,
        "timestamps": { "start": since },
        "assets": { "large_image": PICTURE, "large_text": "7th" },
        "instance": false,
    });
    if let Some(state) = state {
        out["state"] = state.into();
    }
    out
}

/// One message in one write: Discord drops a pipe on which the head comes alone.
fn put(pipe: &mut impl Write, kind: u32, body: &[u8]) -> io::Result<()> {
    let len = u32::try_from(body.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    let mut all = Vec::with_capacity(8 + body.len());
    all.extend_from_slice(&kind.to_le_bytes());
    all.extend_from_slice(&len.to_le_bytes());
    all.extend_from_slice(body);
    pipe.write_all(&all)
}

fn take(pipe: &mut impl Read) -> io::Result<(u32, Vec<u8>)> {
    let mut head = [0; 8];
    pipe.read_exact(&mut head)?;
    let word = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    let (kind, len) = (word(0), word(4) as usize);
    if len > MOST_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "a message too long"));
    }
    let mut body = vec![0; len];
    pipe.read_exact(&mut body)?;
    Ok((kind, body))
}

/// Why a talk with Discord ended.
#[derive(Debug)]
enum End {
    /// Discord was closed, or the pipe broke: look for it again.
    Gone(io::Error),
    /// Discord does not know the application: asking again changes nothing.
    Refused(String),
}

impl From<io::Error> for End {
    fn from(e: io::Error) -> Self {
        End::Gone(e)
    }
}

/// Reads until Discord's answer. A question is always answered, so nothing else waits in the pipe.
fn answer(pipe: &mut (impl Read + Write)) -> Result<Value, End> {
    loop {
        let (kind, body) = take(pipe)?;
        match kind {
            PING => put(pipe, PONG, &body)?,
            CLOSE => {
                let said: Value = serde_json::from_slice(&body).unwrap_or_default();
                let why = said["message"].as_str().unwrap_or("no reason").to_owned();
                // 4000: the id is not an application's.
                return Err(if said["code"] == 4000 { End::Refused(why) } else { End::Gone(io::Error::other(why)) });
            }
            FRAME => return serde_json::from_slice(&body).map_err(|e| End::Gone(e.into())),
            _ => {}
        }
    }
}

/// Says who we are; Discord answers READY.
fn greet(pipe: &mut (impl Read + Write), app: &str) -> Result<(), End> {
    put(pipe, HANDSHAKE, json!({ "v": 1, "client_id": app }).to_string().as_bytes())?;
    answer(pipe).map(|_| ())
}

/// Shows `now`. `Ok(Some(..))`: Discord did not want it, and why.
fn show(
    pipe: &mut (impl Read + Write),
    now: Now,
    since: u64,
    pid: u32,
    nonce: u64,
) -> Result<Option<String>, End> {
    let ask = json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": pid, "activity": activity(now, since) },
        "nonce": nonce.to_string(),
    });
    put(pipe, FRAME, ask.to_string().as_bytes())?;
    let said = answer(pipe)?;
    Ok((said["evt"] == "ERROR").then(|| said["data"]["message"].as_str().unwrap_or("no reason").to_owned()))
}

/// The first Discord that listens; there can be several (stable, beta).
#[cfg(windows)]
fn find() -> Option<std::fs::File> {
    (0..10).find_map(|n| {
        std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{n}")).ok()
    })
}

#[cfg(not(windows))]
fn find() -> Option<std::fs::File> {
    None
}

fn run(app: &str, since: u64, look: impl Fn() -> Option<Now>) {
    let pid = std::process::id();
    let (mut nonce, mut told) = (0, false);
    loop {
        if look().is_none() {
            std::thread::sleep(LOOK);
            continue;
        }
        let Some(mut pipe) = find() else {
            std::thread::sleep(SEARCH);
            continue;
        };
        let end = (|| -> Result<(), End> {
            greet(&mut pipe, app)?;
            if !std::mem::replace(&mut told, true) {
                tracing::info!("presence: shown on Discord");
            }
            let mut shown = None;
            loop {
                // The pipe closes, and Discord forgets.
                let Some(now) = look() else { return Ok(()) };
                if shown != Some(now) {
                    nonce += 1;
                    if let Some(why) = show(&mut pipe, now, since, pid, nonce)? {
                        tracing::warn!("presence: Discord did not take {now:?}: {why}");
                    }
                    shown = Some(now);
                }
                std::thread::sleep(LOOK);
            }
        })();
        match end {
            Ok(()) => continue,
            Err(End::Refused(why)) => {
                tracing::warn!("presence: off, Discord does not know this application ({why})");
                return;
            }
            Err(End::Gone(e)) => tracing::debug!("presence: Discord is gone ({e})"),
        }
        std::thread::sleep(SEARCH);
    }
}

/// What [`APP_FILE`] says, from the program's folder or the one above.
fn saved_app(program: &std::path::Path) -> Option<String> {
    program.ancestors().skip(1).take(2).find_map(|dir| {
        let text = std::fs::read_to_string(dir.join(APP_FILE)).ok()?;
        // Some editors put a mark in front.
        let id = text.trim_start_matches('\u{feff}').trim();
        is_app(id).then(|| id.to_owned())
    })
}

fn wanted() -> Option<String> {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
    let app = var("LARP_DISCORD_APP").or_else(|| saved_app(&std::env::current_exe().ok()?));
    chosen(var("LARP_DISCORD").as_deref(), app.as_deref())
}

/// Shows what `look` says on Discord for as long as the program runs, unless `LARP_DISCORD=0`, and
/// nothing while it says nothing. `look` runs on a thread of its own, every few seconds.
/// Whether there is anything to show it with.
pub fn start(look: impl Fn() -> Option<Now> + Send + 'static) -> bool {
    let Some(app) = wanted() else {
        tracing::info!("presence: off (LARP_DISCORD=0, or no application id)");
        return false;
    };
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Err(e) = std::thread::Builder::new().name("7th-presence".into()).spawn(move || run(&app, since, look)) {
        tracing::warn!("presence: no thread: {e}");
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Discord that says `says` and keeps what it hears.
    struct Pipe {
        says: io::Cursor<Vec<u8>>,
        heard: Vec<u8>,
        writes: usize,
    }

    impl Pipe {
        fn of(says: &[(u32, Value)]) -> Self {
            let mut all = Vec::new();
            for (kind, body) in says {
                put(&mut all, *kind, body.to_string().as_bytes()).unwrap();
            }
            Pipe { says: io::Cursor::new(all), heard: Vec::new(), writes: 0 }
        }

        fn heard(&self) -> Vec<(u32, Value)> {
            let mut from = io::Cursor::new(&self.heard);
            std::iter::from_fn(|| take(&mut from).ok())
                .map(|(kind, body)| (kind, serde_json::from_slice(&body).unwrap()))
                .collect()
        }
    }

    impl Read for Pipe {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            // By small pieces, as a pipe may.
            let n = b.len().min(5);
            self.says.read(&mut b[..n])
        }
    }

    impl Write for Pipe {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.writes += 1;
            self.heard.extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    const ONLINE: Now = Now::Online { level: 12, players: 3, group: 2 };

    fn story(mission: bool, stars: u8, doing: Doing) -> Now {
        Now::Story(Story { who: Some("Lucia"), mission, stars, doing })
    }

    #[test]
    fn each_message_goes_in_one_write_with_its_length_in_front() {
        let mut p = Pipe::of(&[(FRAME, json!({ "evt": "READY" }))]);
        greet(&mut p, "123456789012345678").unwrap();
        assert_eq!(p.writes, 1);
        let body = &p.heard[8..];
        assert_eq!(p.heard[..4], [0; 4]);
        assert_eq!(p.heard[4..8], (body.len() as u32).to_le_bytes());
        assert_eq!(p.heard(), [(HANDSHAKE, json!({ "v": 1, "client_id": "123456789012345678" }))]);
    }

    #[test]
    fn a_ping_is_answered_and_the_wait_goes_on() {
        let mut p = Pipe::of(&[(PING, json!({ "a": 1 })), (FRAME, json!({ "evt": null }))]);
        assert_eq!(show(&mut p, ONLINE, 1000, 42, 7).unwrap(), None);
        let heard = p.heard();
        assert_eq!(heard[1], (PONG, json!({ "a": 1 })));
        let (kind, ask) = &heard[0];
        assert_eq!((*kind, &ask["cmd"], &ask["nonce"]), (FRAME, &json!("SET_ACTIVITY"), &json!("7")));
        assert_eq!(ask["args"]["pid"], 42);
    }

    #[test]
    fn an_unknown_application_ends_it_and_a_closed_discord_does_not() {
        let close = |code: u32| Pipe::of(&[(CLOSE, json!({ "code": code, "message": "x" }))]);
        assert!(matches!(greet(&mut close(4000), "1"), Err(End::Refused(_))));
        assert!(matches!(greet(&mut close(1000), "1"), Err(End::Gone(_))));
        assert!(matches!(greet(&mut Pipe::of(&[]), "1"), Err(End::Gone(_))));
    }

    #[test]
    fn a_refused_activity_says_why_and_a_long_message_is_not_read() {
        let mut p = Pipe::of(&[(FRAME, json!({ "evt": "ERROR", "data": { "message": "no" } }))]);
        assert_eq!(show(&mut p, Now::Joining, 0, 1, 1).unwrap().as_deref(), Some("no"));
        let mut long = Pipe::of(&[]);
        long.says = io::Cursor::new([1u32.to_le_bytes(), u32::MAX.to_le_bytes()].concat());
        assert!(matches!(answer(&mut long), Err(End::Gone(e)) if e.kind() == io::ErrorKind::InvalidData));
    }

    #[test]
    fn what_is_shown_fits_discord() {
        let launcher = [false, true].map(|preparing| Now::Launcher { preparing });
        let story = [story(true, 6, Doing::OnFoot), story(false, 0, Doing::Riding(Some("Banshee"))), Now::Story(Story::default())];
        for now in [Now::Joining, Now::Choosing, ONLINE].into_iter().chain(launcher).chain(story) {
            let a = activity(now, 1000);
            for key in ["details", "state"] {
                if let Some(s) = a[key].as_str() {
                    assert!((2..=128).contains(&s.chars().count()), "{s}");
                }
            }
            assert_eq!(a["timestamps"]["start"], 1000);
        }
        let a = activity(ONLINE, 0);
        assert_eq!((&a["details"], &a["state"]), (&json!("En ligne, niveau 12"), &json!("3 joueurs sur le serveur, en groupe de 2")));
        let alone = activity(Now::Online { level: 0, players: 1, group: 1 }, 0);
        assert_eq!(alone["state"], "1 joueur sur le serveur");
    }

    #[test]
    fn the_story_says_what_matters_first_and_two_things_at_most() {
        let said = |now| activity(now, 0)["state"].as_str().map(str::to_owned);
        assert_eq!(activity(story(false, 0, Doing::OnFoot), 0)["details"], "Mode histoire, avec Lucia");
        for (now, line) in [
            (story(false, 0, Doing::OnFoot), "À pied"),
            (story(false, 0, Doing::Swimming), "À la nage"),
            (story(false, 0, Doing::Riding(Some("Banshee"))), "En véhicule (Banshee)"),
            (story(false, 1, Doing::Riding(None)), "Recherché, 1 étoile, en véhicule"),
            (story(true, 0, Doing::OnFoot), "En mission, à pied"),
            (story(true, 3, Doing::Riding(Some("Banshee"))), "En mission, recherché, 3 étoiles"),
            (story(true, 3, Doing::Paused), "En pause"),
        ] {
            assert_eq!(said(now).as_deref(), Some(line));
        }
        assert_eq!(said(Now::Story(Story::default())), None);
    }

    #[test]
    fn the_id_is_also_read_from_a_file_beside_the_program_or_above() {
        let root = std::env::temp_dir().join(format!("7th-presence-{}", std::process::id()));
        let program = root.join("bin").join("7th.exe");
        std::fs::create_dir_all(root.join("bin")).unwrap();
        assert_eq!(saved_app(&program), None);
        std::fs::write(root.join(APP_FILE), "\u{feff}123456789012345678\r\n").unwrap();
        assert_eq!(saved_app(&program).as_deref(), Some("123456789012345678"));
        std::fs::write(root.join("bin").join(APP_FILE), "a secret").unwrap();
        assert_eq!(saved_app(&program).as_deref(), Some("123456789012345678"), "what is no id is passed over");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_switch_turns_it_off_and_only_a_real_id_is_taken() {
        let id = "123456789012345678";
        assert_eq!(chosen(None, Some(id)).as_deref(), Some(id));
        assert_eq!(chosen(Some("1"), Some(" 123456789012345678 ")).as_deref(), Some(id));
        for off in ["0", "off", "False", " no "] {
            assert_eq!(chosen(Some(off), Some(id)), None, "{off}");
        }
        assert_eq!(chosen(None, Some("7th")), None);
        assert!(APP.is_empty() || is_app(APP));
        assert_eq!(chosen(None, None).is_some(), !APP.is_empty());
    }
}
