//! The environment the launcher sets (`docs/online.md`, "Game client").

/// What the client needs to join.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// `host:port` of the UDP endpoint.
    pub server: String,
    /// A guest's name. With an account, the name is that of the character chosen in the game.
    pub name: String,
    /// The session token (32 bytes), or empty for a guest. Never logged.
    pub token: Vec<u8>,
    /// A guest's model key: the fallback for remote peds whose model cannot be made here.
    pub model: u64,
    /// Script name hashes to end every frame once the player exists: the story's own
    /// ([`STORY_SCRIPTS`]) and `LARP_ONLINE_KILL`'s.
    pub kill: Vec<u32>,
    /// `LARP_ONLINE_SCRIPTS=only`: end every game script but the tick's own thread and the
    /// [`Config::keep`] list (an empty world, VI:MP's "the world has only players"). Off: only
    /// the kill list is ended.
    pub only_kept: bool,
    /// Script name hashes left alone in `only` mode: [`WORLD_SCRIPTS`], [`ACTIVITY_SCRIPTS`] and
    /// `LARP_ONLINE_KEEP`'s.
    pub keep: Vec<u32>,
    /// Create peds for remote players (`LARP_ONLINE_PEDS=0` turns it off).
    pub peds: bool,
    /// Where the characters' photos go (`LARP_ONLINE_PHOTOS`): none without it.
    pub photos: Option<std::path::PathBuf>,
    /// The character the launcher shows (`LARP_ONLINE_CHARACTER`), chosen first in the menu; 0: none.
    pub character: i64,
    /// The game's scripts take the player for one of its own two ([`crate::solo::taken_for`];
    /// `LARP_ONLINE_PERSON=0`: for nobody, and its shops stay shut).
    pub person: bool,
}

/// Until a character is chosen, and a guest who gave no name.
const NAMELESS: &str = "Joueur";

/// The game mode's main script (`story000`): it runs the world itself, and our tick runs in it.
/// Never ended, whatever the settings say.
pub const MAIN_SCRIPT: u32 = 0x5B5E_EFFE;

/// The story's script threads, always ended online (as VI:MP does): `F024C932`, the prologue a
/// new game starts, and `02FF4AE9`, the story's script of a game past it (a save). Both were
/// seen running at arrival in the first test. Told to end once the world is up, then not started
/// again ([`crate::gate`]).
pub const STORY_SCRIPTS: [u32; 2] = [0xF024_C932, 0x02FF_4AE9];

/// The game scripts a world needs, never ended in `only` mode: `5B5EEFFE`, the main script
/// thread (VI:MP runs its pass in it, as our tick does), `71BD9CF7`, the ambient script the game
/// starts again and again (VI:MP's log shows a world running with just these two), two that FasterMP keeps for its
/// players: `9866AF61`, the shops, and `E1B6886F`, the photo mode, and `F2268CED`, the banks, which
/// ViceLink keeps.
pub const WORLD_SCRIPTS: [u32; 5] = [MAIN_SCRIPT, 0x71BD_9CF7, 0x9866_AF61, 0xE1B6_886F, 0xF226_8CED];

/// The game scripts of what there is to do in the world, never ended either: the libraries they
/// share (game modes: also the cash machines), the places' own controllers, each activity. No
/// mission, no event, nothing of the story's characters or businesses. By name in
/// `every_activity_is_named` below.
pub const ACTIVITY_SCRIPTS: [u32; 26] = [
    0x17CA_1D94, 0x31B2_2B23, 0x2F44_071A, 0x08D1_7348, 0xE435_BF6C, 0x33CD_097C, 0x530A_87AA, 0x26AE_A22E,
    0x8AD3_7FC4, 0x9751_CAA8, 0x89AB_1741, 0x417E_172D, 0xBFBD_2D0C, 0xEDB4_03DF, 0x31E7_EC5F, 0xC8A2_CAC4,
    0x5211_8BD8, 0x0E59_C2C1, 0x77F0_8DCA, 0xD8EA_D8ED, 0x0474_30EA, 0xDA95_6BAB, 0xFF99_2F08, 0xDAC4_0147,
    0x3B87_E6A5, 0x77ED_AB43,
];

/// `LARP_ONLINE` means on: `1`, `true`, `on`, `yes` (any case).
pub fn enabled(v: Option<&str>) -> bool {
    matches!(v.map(|s| s.trim().to_ascii_lowercase()).as_deref(), Some("1" | "true" | "on" | "yes"))
}

/// A switch that is on unless it says `0`, `false`, `off` or `no`.
fn off(v: Option<&str>) -> bool {
    matches!(v.map(|s| s.trim().to_ascii_lowercase()).as_deref(), Some("0" | "false" | "off" | "no"))
}

/// A session token: exactly 64 hex digits (32 bytes). Empty or unset is a guest (no token).
pub fn parse_token(s: Option<&str>) -> Result<Vec<u8>, String> {
    let s = s.map(str::trim).unwrap_or("");
    if s.is_empty() {
        return Ok(Vec::new());
    }
    if s.len() != 2 * seventh_proto::TOKEN_LEN {
        return Err(format!("LARP_ONLINE_TOKEN must be {} hex digits", 2 * seventh_proto::TOKEN_LEN));
    }
    let mut out = Vec::with_capacity(seventh_proto::TOKEN_LEN);
    for pair in s.as_bytes().chunks_exact(2) {
        let hi = hex_digit(pair[0]).ok_or("LARP_ONLINE_TOKEN is not hex")?;
        let lo = hex_digit(pair[1]).ok_or("LARP_ONLINE_TOKEN is not hex")?;
        out.push(hi << 4 | lo);
    }
    Ok(out)
}

fn hex_digit(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// A 64-bit key in hex, with or without `0x`.
pub fn parse_hex_u64(s: &str) -> Option<u64> {
    let s = s.trim();
    let s = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
    if s.is_empty() || s.len() > 16 {
        return None;
    }
    u64::from_str_radix(s, 16).ok()
}

/// `LARP_ONLINE_KILL`: comma-separated 32-bit script name hashes (hex, `0x` optional, or decimal).
pub fn parse_kill(s: Option<&str>) -> Vec<u32> {
    s.unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .filter_map(|w| {
            if let Some(h) = w.strip_prefix("0x").or_else(|| w.strip_prefix("0X")) {
                u32::from_str_radix(h, 16).ok()
            } else {
                w.parse::<u32>().ok().or_else(|| u32::from_str_radix(w, 16).ok())
            }
        })
        .collect()
}

impl Config {
    /// Builds the configuration from the given environment values (`None` where unset).
    pub fn from_values(
        server: Option<&str>,
        name: Option<&str>,
        token: Option<&str>,
        model: Option<&str>,
        kill_list: Option<&str>,
        peds: Option<&str>,
        scripts: Option<&str>,
        keep_list: Option<&str>,
    ) -> Result<Config, String> {
        let server = server.map(str::trim).filter(|s| !s.is_empty()).ok_or("LARP_ONLINE_SERVER is not set")?;
        let server = if server.contains(':') { server.to_string() } else { format!("{server}:{}", seventh_proto::DEFAULT_PORT) };
        let name = name.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(NAMELESS);
        let name = seventh_proto::clip(name).to_string();
        let token = parse_token(token)?;
        let model = match model.map(str::trim).filter(|s| !s.is_empty()) {
            Some(m) => parse_hex_u64(m).ok_or("LARP_ONLINE_MODEL is not a hex model key")?,
            None => 0,
        };
        let mut kill: Vec<u32> = STORY_SCRIPTS.to_vec();
        for h in parse_kill(kill_list) {
            if !kill.contains(&h) {
                kill.push(h);
            }
        }
        let only_kept = matches!(scripts.map(|s| s.trim().to_ascii_lowercase()).as_deref(), Some("only"));
        let mut keep: Vec<u32> = [&WORLD_SCRIPTS[..], &ACTIVITY_SCRIPTS].concat();
        for h in parse_kill(keep_list) {
            if !keep.contains(&h) {
                keep.push(h);
            }
        }
        Ok(Config { server, name, token, model, kill, only_kept, keep, peds: !off(peds), photos: None, character: 0, person: true })
    }

    /// From the process environment.
    pub fn from_env() -> Result<Config, String> {
        let get = |k: &str| std::env::var(k).ok();
        let photos = std::env::var_os("LARP_ONLINE_PHOTOS").filter(|v| !v.is_empty()).map(Into::into);
        let cfg = Config::from_values(
            get("LARP_ONLINE_SERVER").as_deref(),
            get("LARP_ONLINE_NAME").as_deref(),
            get("LARP_ONLINE_TOKEN").as_deref(),
            get("LARP_ONLINE_MODEL").as_deref(),
            get("LARP_ONLINE_KILL").as_deref(),
            get("LARP_ONLINE_PEDS").as_deref(),
            get("LARP_ONLINE_SCRIPTS").as_deref(),
            get("LARP_ONLINE_KEEP").as_deref(),
        )?;
        let character = get("LARP_ONLINE_CHARACTER").and_then(|v| v.trim().parse().ok()).unwrap_or(0);
        let person = !off(get("LARP_ONLINE_PERSON").as_deref());
        Ok(Config { photos, character, person, ..cfg })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn online_switch() {
        assert!(enabled(Some("1")) && enabled(Some(" On ")) && enabled(Some("TRUE")) && enabled(Some("yes")));
        assert!(!enabled(None) && !enabled(Some("0")) && !enabled(Some("")) && !enabled(Some("2")));
    }

    #[test]
    fn token_is_64_hex_digits_or_nothing() {
        let hex = "00112233445566778899aabbccddeeff00112233445566778899AABBCCDDEEFF";
        let t = parse_token(Some(hex)).unwrap();
        assert_eq!(t.len(), 32);
        assert_eq!(&t[..4], &[0x00, 0x11, 0x22, 0x33]);
        assert_eq!(t[31], 0xff);
        assert_eq!(parse_token(None).unwrap(), Vec::<u8>::new());
        assert_eq!(parse_token(Some("  ")).unwrap(), Vec::<u8>::new());
        assert!(parse_token(Some(&hex[..62])).is_err());
        assert!(parse_token(Some(&format!("{hex}00"))).is_err());
        let mut bad = hex.to_string();
        bad.replace_range(10..11, "g");
        assert!(parse_token(Some(&bad)).is_err());
    }

    #[test]
    fn model_and_kill_lists() {
        assert_eq!(parse_hex_u64("0x1A2B"), Some(0x1A2B));
        assert_eq!(parse_hex_u64("ffffffffffffffff"), Some(u64::MAX));
        assert_eq!(parse_hex_u64("1ffffffffffffffff"), None);
        assert_eq!(parse_hex_u64("zz"), None);
        assert_eq!(parse_kill(Some("0xDEADBEEF, 42,, cafe")), vec![0xDEAD_BEEF, 42, 0xcafe]);
        assert!(parse_kill(None).is_empty());
    }

    #[test]
    fn config_from_values() {
        let c = Config::from_values(Some("play.example.net"), Some("Zoë"), None, Some("0x10"), Some("1,2,F024C932"), None, None, None).unwrap();
        assert_eq!(c.server, "play.example.net:7790");
        assert_eq!(c.name, "Zoë");
        assert!(c.token.is_empty());
        assert_eq!(c.model, 0x10);
        assert_eq!(c.kill, vec![0xF024_C932, 0x02FF_4AE9, 1, 2], "the story's scripts first, extras once");
        assert!(!c.only_kept);
        assert_eq!(c.keep, [&WORLD_SCRIPTS[..], &ACTIVITY_SCRIPTS].concat());
        assert!(c.peds, "on unless turned off");
        assert!(Config::from_values(None, Some("x"), None, None, None, None, None, None).is_err());
        assert_eq!(Config::from_values(Some("h:1"), None, None, None, None, None, None, None).unwrap().name, NAMELESS);
        assert!(Config::from_values(Some("h:1"), Some("x"), Some("abc"), None, None, None, None, None).is_err());
        assert!(Config::from_values(Some("h:1"), Some("x"), None, Some("nope"), None, None, None, None).is_err());
        let c = Config::from_values(Some("h:1"), Some("x"), None, None, None, Some("0"), Some("ONLY"), Some("5B5EEFFE,abc1")).unwrap();
        assert!(!c.peds && c.model == 0);
        assert!(c.only_kept);
        assert_eq!(c.keep[..], [&WORLD_SCRIPTS[..], &ACTIVITY_SCRIPTS, &[0xABC1]].concat());
    }

    #[test]
    fn every_activity_is_named() {
        let names = [
            "gamemodes", "defaultgamemode", "regions", "shared", "scriptbase", "vehicletip", "discoverables", "acthub",
            "activityhub", "activitypoint", "storepage", "gettattoo", "gtapgarage", "ambientgolf", "minigolf",
            "arcadegamesurvivor", "basketballchallengedowntown", "bodybuilderworkout", "dronerace", "fightchallenge",
            "gym", "pool", "shootingrange", "psychic", "vehicleracing", "gunnut",
        ];
        assert_eq!(names.map(crate::atlas::joaat), ACTIVITY_SCRIPTS);
        assert!(ACTIVITY_SCRIPTS.iter().all(|h| !STORY_SCRIPTS.contains(h) && !WORLD_SCRIPTS.contains(h)));
    }
}
