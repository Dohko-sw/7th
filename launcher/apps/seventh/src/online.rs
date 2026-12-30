//! The "En ligne" screen and its background client (`docs/online.md`,
//! "Launcher"): the server's HTTP API over `ureq`, the UDP INFO round trip
//! through `seventh_proto`, every call on a thread so the window never waits,
//! and the `[online]` keys of `lmb.toml`. A build may carry its
//! server ([`BuiltIn`]): its certificate is then the only one trusted there.
use crate::{app::App, pack, signin, theme, world};
use eframe::egui::{self, Color32, CornerRadius, Stroke};
use egui_phosphor::regular as ph;
use larp_settings::lmb_config::LmbConfig;
use larp_settings_core::toml::LmbDoc;
use serde_json::Value;
use std::{
    fmt,
    net::{ToSocketAddrs, UdpSocket},
    sync::mpsc,
    thread,
    time::{Duration, Instant, SystemTime},
};
use ureq::tls::{Certificate, RootCerts, TlsConfig};

pub const SECTION: &str = "online";
pub const DEFAULT_API: &str = "http://127.0.0.1:7790";
pub const DEFAULT_SERVER: &str = "127.0.0.1:7790";
/// Every HTTP call gives up after this.
pub const TIMEOUT: Duration = Duration::from_secs(5);
/// The bytes of an INFO: the server answers nobody with more than it was sent,
/// and its answer takes 65 at most.
const INFO_BYTES: usize = 72;
/// The UDP INFO round trip gives up after this.
const INFO_TIMEOUT: Duration = Duration::from_secs(2);
/// The server status is asked again after this while the tab is shown.
const PROBE_EVERY: Duration = Duration::from_secs(20);

// ---- the server of the build -------------------------------------------------------------------

/// The server a build is compiled with, never in the source. Its values
/// are not shown, logged, or put in an error: the type has no `Debug`.
struct BuiltIn {
    api: Option<&'static str>,
    server: Option<&'static str>,
    /// The API's certificate: its PEM text, or that text in base64.
    cert: Option<&'static str>,
    /// What creating an account there asks for.
    invite: Option<&'static str>,
}

const BUILT_IN: BuiltIn = BuiltIn {
    api: option_env!("SEVENTH_ONLINE_API"),
    server: option_env!("SEVENTH_ONLINE_SERVER"),
    cert: option_env!("SEVENTH_ONLINE_CERT"),
    invite: option_env!("SEVENTH_ONLINE_INVITE"),
};

fn given(value: Option<&'static str>) -> Option<&'static str> {
    value.map(str::trim).filter(|v| !v.is_empty())
}

impl BuiltIn {
    fn api(&self) -> &'static str {
        given(self.api).unwrap_or(DEFAULT_API)
    }

    fn server(&self) -> &'static str {
        given(self.server).unwrap_or(DEFAULT_SERVER)
    }

    /// Whether `api` is this build's: the certificate and the invite are for it alone.
    fn owns(&self, api: &str) -> bool {
        let bare = |s: &str| s.trim().trim_end_matches('/').to_ascii_lowercase();
        bare(api) == bare(self.api())
    }

    /// `value` to show, or that it is the one of the build.
    fn shown(value: &str, built_in: Option<&'static str>) -> String {
        if given(built_in) == Some(value) { "serveur de 7th".into() } else { value.to_string() }
    }
}

/// The certificate in `text`: PEM, or base64 of that PEM (one line, easier in a variable).
fn certificate(text: &str) -> Option<Certificate<'static>> {
    if text.contains("-----BEGIN") {
        return Certificate::from_pem(text.as_bytes()).ok();
    }
    // Base64 is what a PEM holds between its marks: let the PEM reader decode it.
    let wrapped = format!("-----BEGIN CERTIFICATE-----\n{text}\n-----END CERTIFICATE-----\n");
    let inside = Certificate::from_pem(wrapped.as_bytes()).ok()?;
    Certificate::from_pem(inside.der()).ok()
}

// ---- settings ----------------------------------------------------------------------------------

/// The `[online]` section of `lmb.toml`.
#[derive(Clone, PartialEq)]
pub struct Settings {
    pub api: String,
    pub server: String,
    pub login: String,
    pub token: String,
    /// What creating an account asks for: the build's, for its own server, or `invite`.
    pub invite: String,
}

/// Neither the token, nor the invite, nor where the server is.
impl fmt::Debug for Settings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Settings")
            .field("logged_in", &self.logged_in())
            .finish_non_exhaustive()
    }
}

impl Settings {
    pub fn read(doc: &LmbDoc) -> Self {
        Self::read_with(doc, &BUILT_IN)
    }

    /// The server `lmb.toml` names goes before the one of the build.
    fn read_with(doc: &LmbDoc, built_in: &BuiltIn) -> Self {
        let text = |key: &str| {
            doc.get(SECTION, key)
                .and_then(|v| v.scalar_text())
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        };
        let or = |value: String, default: &str| if value.is_empty() { default.to_string() } else { value };
        let api = or(text("api"), built_in.api());
        let invite = given(built_in.invite).filter(|_| built_in.owns(&api));
        Self {
            server: or(text("server"), built_in.server()),
            login: text("login"),
            token: text("token"),
            invite: invite.map_or_else(|| text("invite"), str::to_string),
            api,
        }
    }

    fn shown_api(&self) -> String {
        BuiltIn::shown(&self.api, BUILT_IN.api)
    }

    fn shown_server(&self) -> String {
        BuiltIn::shown(&self.server, BUILT_IN.server)
    }

    /// Where the server is, for the owner of a private build alone.
    pub fn where_shown(&self) -> String {
        if crate::PRIVATE { format!("API {}   ·   UDP {}", self.shown_api(), self.shown_server()) } else { "Serveur de 7th".into() }
    }

    pub fn logged_in(&self) -> bool {
        self.token.len() == 64 && self.token.bytes().all(|b| b.is_ascii_hexdigit())
    }
}

/// Write `[online]` keys; an empty value removes the key.
pub fn write(cfg: &mut LmbConfig, pairs: &[(&str, &str)]) {
    cfg.edit_document(|doc| {
        for (key, value) in pairs {
            if value.is_empty() {
                doc.remove(SECTION, key);
            } else {
                doc.set(SECTION, key, *value);
            }
        }
    });
}

// ---- HTTP API ----------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct ApiError {
    /// The HTTP status when the server answered, none when it did not.
    pub status: Option<u16>,
    pub message: String,
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl ApiError {
    fn offline(message: impl Into<String>) -> Self {
        Self {
            status: None,
            message: message.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub name: String,
    pub players: u32,
    pub max: u32,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub token: String,
    pub account_id: i64,
    /// As it was written when the account was made; empty from an older server.
    pub login: String,
}

/// What the UDP INFO round trip says.
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub name: String,
    pub players: u16,
    pub max: u16,
    pub version: u16,
    pub ping_ms: u64,
}

/// The client for `api`. The build's own server is known by its certificate:
/// that one is trusted there and nothing else is, over HTTPS only. Any other
/// address goes by the web's authorities, as usual.
fn agent(api: &str, built_in: &BuiltIn) -> Result<ureq::Agent, ApiError> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .http_status_as_error(false)
        .user_agent("7th-launcher");
    let Some(cert) = given(built_in.cert).filter(|_| built_in.owns(api)) else {
        return Ok(config.build().new_agent());
    };
    let cert = certificate(cert).ok_or_else(|| ApiError::offline("certificat du serveur illisible dans cette version"))?;
    let tls = TlsConfig::builder().root_certs(RootCerts::new_with_certs(&[cert])).build();
    Ok(config.https_only(true).max_redirects(0).tls_config(tls).build().new_agent())
}

/// `hidden`: the address is the build's, so nothing that may quote it is repeated.
fn describe(e: ureq::Error, hidden: bool) -> ApiError {
    ApiError::offline(match e {
        ureq::Error::Timeout(_) => "délai dépassé (5 s)".to_string(),
        ureq::Error::HostNotFound => "hôte introuvable".to_string(),
        // A certificate that is refused comes out of the handshake as invalid data.
        ureq::Error::Io(e) if e.kind() == std::io::ErrorKind::InvalidData => "certificat du serveur refusé".to_string(),
        ureq::Error::Rustls(_) | ureq::Error::Tls(_) | ureq::Error::Pem(_) => "certificat du serveur refusé".to_string(),
        ureq::Error::ConnectionFailed | ureq::Error::Io(_) => "serveur injoignable".to_string(),
        _ if hidden => "requête impossible".to_string(),
        ureq::Error::BadUri(u) => format!("adresse invalide : {u}"),
        other => other.to_string(),
    })
}

enum Method {
    Get,
    Post(Value),
}

/// One call of the design doc's API: JSON in, JSON out, `{"error"}` bodies
/// turned into `ApiError` with their status.
fn call(api: &str, path: &str, token: Option<&str>, method: Method) -> Result<Value, ApiError> {
    call_with(&BUILT_IN, api, path, token, method)
}

fn call_with(built_in: &BuiltIn, api: &str, path: &str, token: Option<&str>, method: Method) -> Result<Value, ApiError> {
    let hidden = given(built_in.api).is_some() && built_in.owns(api);
    let describe = |e| describe(e, hidden);
    let url = format!("{}{}", api.trim().trim_end_matches('/'), path);
    let bearer = token.map(|t| format!("Bearer {t}"));
    let agent = agent(api, built_in)?;
    let sent = match method {
        Method::Get => {
            let mut r = agent.get(url.as_str());
            if let Some(b) = &bearer {
                r = r.header("Authorization", b.as_str());
            }
            r.call()
        }
        Method::Post(body) => {
            let mut r = agent.post(url.as_str()).header("Content-Type", "application/json");
            if let Some(b) = &bearer {
                r = r.header("Authorization", b.as_str());
            }
            r.send(body.to_string())
        }
    };
    let mut response = sent.map_err(describe)?;
    let status = response.status().as_u16();
    let text = response.body_mut().read_to_string().map_err(describe)?;
    let value: Value = if text.trim().is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).map_err(|_| ApiError {
            status: Some(status),
            message: format!("réponse illisible du serveur (HTTP {status})"),
        })?
    };
    if !(200..300).contains(&status) {
        let message = value["error"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| format!("HTTP {status}"));
        return Err(ApiError {
            status: Some(status),
            message,
        });
    }
    Ok(value)
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn int(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

fn session_of(v: &Value) -> Result<Session, ApiError> {
    let token = text(&v["token"]);
    if token.is_empty() {
        return Err(ApiError::offline("le serveur n'a pas renvoyé de jeton"));
    }
    Ok(Session {
        token,
        account_id: int(&v["account_id"]).unwrap_or_default(),
        login: text(&v["login"]),
    })
}

/// `GET /status`.
pub fn status(api: &str) -> Result<Status, ApiError> {
    let v = call(api, "/status", None, Method::Get)?;
    Ok(Status {
        name: text(&v["name"]),
        players: int(&v["players"]).unwrap_or_default().max(0) as u32,
        max: int(&v["max"]).unwrap_or_default().max(0) as u32,
        version: text(&v["version"]),
    })
}

/// One of the account's characters, as the server has them.
#[derive(Clone, Debug, PartialEq)]
pub struct Character {
    pub id: i64,
    pub name: String,
    pub level: u16,
    /// Gained since that level, and what it takes to the next (0: the last).
    pub xp: i64,
    pub xp_next: i64,
    /// In hand and in the bank.
    pub money: i64,
    /// Seconds.
    pub played: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roster {
    /// How many there can be.
    pub max: usize,
    /// The one played last; 0: none.
    pub last: i64,
    pub characters: Vec<Character>,
}

/// `GET /api/characters`.
pub fn characters(api: &str, token: &str) -> Result<Roster, ApiError> {
    let v = call(api, "/api/characters", Some(token), Method::Get)?;
    Ok(roster_of(&v))
}

fn roster_of(v: &Value) -> Roster {
    let n = |v: &Value| int(v).unwrap_or_default().max(0);
    let one = |c: &Value| Character {
        id: n(&c["id"]),
        name: text(&c["name"]),
        level: n(&c["level"]).min(1000) as u16,
        xp: n(&c["xp"]),
        xp_next: n(&c["xp_next"]),
        money: n(&c["money"]),
        played: n(&c["played"]) as u64,
    };
    Roster {
        max: n(&v["max"]).min(10) as usize,
        last: n(&v["last"]),
        characters: v["characters"].as_array().map(|all| all.iter().take(10).map(one).collect()).unwrap_or_default(),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub date: String,
    pub title: String,
    pub text: String,
}

/// `GET /news`, the newest first.
pub fn news(api: &str) -> Result<Vec<Note>, ApiError> {
    let v = call(api, "/news", None, Method::Get)?;
    let one = |n: &Value| Note { date: text(&n["date"]), title: text(&n["title"]), text: text(&n["text"]) };
    Ok(v["news"].as_array().map(|all| all.iter().take(12).map(one).collect()).unwrap_or_default())
}

/// `POST /api/register`; an empty `invite` is not sent.
pub fn register(api: &str, login: &str, password: &str, invite: &str) -> Result<Session, ApiError> {
    let mut body = serde_json::json!({ "login": login, "password": password });
    if !invite.is_empty() {
        body["invite"] = invite.into();
    }
    session_of(&call(api, "/api/register", None, Method::Post(body))?)
}

/// `POST /api/login`.
pub fn login(api: &str, login: &str, password: &str) -> Result<Session, ApiError> {
    let body = serde_json::json!({ "login": login, "password": password });
    session_of(&call(api, "/api/login", None, Method::Post(body))?)
}

/// Why a login or a new account was refused, for the player.
fn refused(e: &ApiError, new: bool) -> String {
    let said = match e.status {
        None => return format!("Connexion impossible : {}.", e.message),
        Some(400) if e.message.starts_with("login:") => "Ce pseudo n'est pas accepté : 3 à 24 lettres sans accent, chiffres ou _.",
        Some(400) if e.message.starts_with("password: at most") => "Ce mot de passe est trop long.",
        Some(400) if e.message.starts_with("password: no control") => "Ce mot de passe contient un caractère invisible : tape-le à la main.",
        Some(400) if e.message.starts_with("password:") => "Le mot de passe fait 8 caractères au moins.",
        Some(401) => "Pseudo ou mot de passe incorrect.",
        Some(403) => "Code d'invitation refusé.",
        Some(409) => "Ce pseudo est déjà pris.",
        Some(413) => "Ce mot de passe est trop long.",
        Some(429) if new => "Trop d'essais : réessaie dans un quart d'heure, ou demain si tu viens de créer des comptes.",
        Some(429) => "Trop d'essais : réessaie dans un quart d'heure.",
        Some(503) => "Le serveur est occupé : réessaie dans un instant.",
        Some(500..) => "Le serveur a un problème : réessaie plus tard.",
        Some(n) => return format!("Le serveur a refusé (HTTP {n})."),
    };
    said.into()
}

/// The server's `banned` or `banned 2026-12-28 14:05` (UTC), for the player.
fn banned(e: &ApiError) -> Option<String> {
    let until = e.message.strip_prefix("banned").filter(|_| e.status == Some(403))?.trim();
    Some(if until.is_empty() {
        "Tu es banni de ce serveur.".into()
    } else {
        format!("Tu es banni de ce serveur jusqu'au {until} (heure UTC).")
    })
}

/// `POST /api/join`: what the game joins with, in place of the session's token
/// (the game's traffic is not encrypted).
pub fn ticket(api: &str, token: &str) -> Result<String, ApiError> {
    let v = call(api, "/api/join", Some(token), Method::Post(Value::Null))?;
    match v["ticket"].as_str() {
        Some(t) if t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()) => Ok(t.to_string()),
        _ => Err(ApiError::offline("réponse inattendue du serveur")),
    }
}

// ---- UDP INFO ----------------------------------------------------------------------------------

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

/// One INFO round trip to `host:port`: the server's name, players and the
/// ping. No session is opened.
pub fn info(server: &str) -> Result<Info, String> {
    let addr = server
        .trim()
        .to_socket_addrs()
        .map_err(|_| "adresse du serveur invalide".to_string())?
        .next()
        .ok_or_else(|| "adresse du serveur invalide".to_string())?;
    let socket = UdpSocket::bind(if addr.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" }).map_err(|e| e.to_string())?;
    socket.set_read_timeout(Some(INFO_TIMEOUT)).map_err(|e| e.to_string())?;
    socket.connect(addr).map_err(|e| e.to_string())?;
    let started = Instant::now();
    let t = unix_ms();
    let mut ask = seventh_proto::info_request(t);
    ask.resize(INFO_BYTES, 0);
    socket
        .send(&ask)
        .map_err(|_| "serveur injoignable".to_string())?;
    let mut buf = [0u8; 1500];
    loop {
        if started.elapsed() >= INFO_TIMEOUT {
            return Err("pas de réponse (2 s)".into());
        }
        let n = match socket.recv(&mut buf) {
            Ok(n) => n,
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                return Err("pas de réponse (2 s)".into());
            }
            Err(_) => return Err("serveur injoignable".into()),
        };
        if let Some(i) = seventh_proto::ServerInfo::decode(&buf[..n])
            && i.t == t
        {
            return Ok(Info {
                name: i.name,
                players: i.players,
                max: i.max,
                version: i.version,
                ping_ms: started.elapsed().as_millis() as u64,
            });
        }
    }
}

// ---- background jobs ---------------------------------------------------------------------------

pub enum Reply {
    Status(Result<Status, ApiError>),
    Info(Result<Info, String>),
    Session {
        login: String,
        /// The account was to be made.
        new: bool,
        result: Result<Session, ApiError>,
    },
    /// For the session it was asked with.
    Roster(String, Result<Roster, ApiError>),
    News(Result<Vec<Note>, ApiError>),
    /// The game starts when it comes.
    Ticket(Result<String, ApiError>),
}

/// Threads that each answer once through a channel the UI drains every frame.
pub struct Jobs {
    tx: mpsc::Sender<Reply>,
    rx: mpsc::Receiver<Reply>,
    pub pending: usize,
}

impl Default for Jobs {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx, pending: 0 }
    }
}

impl Jobs {
    pub fn spawn(&mut self, job: impl FnOnce() -> Reply + Send + 'static) {
        self.pending += 1;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(job());
        });
    }

    pub fn poll(&mut self) -> Vec<Reply> {
        let mut out = Vec::new();
        while let Ok(reply) = self.rx.try_recv() {
            self.pending = self.pending.saturating_sub(1);
            out.push(reply);
        }
        out
    }
}

// ---- the screen --------------------------------------------------------------------------------

#[derive(Default)]
pub struct View {
    jobs: Jobs,
    pub form: signin::Form,
    pub status: Option<Result<Status, ApiError>>,
    pub info: Option<Result<Info, String>>,
    pub error: Option<String>,
    pub roster: Option<Result<Roster, ApiError>>,
    pub news: Vec<Note>,
    /// The character clicked; until then the one played last is shown.
    pub picked: Option<i64>,
    pub photos: world::Photos,
    pub edit_address: bool,
    pub api_edit: String,
    pub server_edit: String,
    last_probe: Option<Instant>,
    auth_pending: bool,
    join_pending: bool,
}

impl View {
    pub fn online(&self) -> bool {
        matches!(self.status, Some(Ok(_))) || matches!(self.info, Some(Ok(_)))
    }

    pub fn auth_pending(&self) -> bool {
        self.auth_pending
    }

    /// The character on the screen.
    pub fn shown(&self) -> Option<&Character> {
        let Some(Ok(roster)) = &self.roster else { return None };
        let find = |id: i64| roster.characters.iter().find(|c| c.id == id);
        self.picked.and_then(find).or_else(|| find(roster.last)).or_else(|| roster.characters.first())
    }

    /// Whether the server is there, in a few words.
    pub fn server_line(&self) -> (Color32, String) {
        let ping = match &self.info {
            Some(Ok(i)) => format!("  ·  {} ms", i.ping_ms),
            _ => String::new(),
        };
        let count = |players: u32, max: u32| (theme::OK, format!("{players} / {max} joueurs{ping}"));
        match (&self.status, &self.info) {
            (Some(Ok(s)), _) => count(s.players, s.max),
            (_, Some(Ok(i))) => count(i.players as u32, i.max as u32),
            (None, _) | (_, None) => (theme::WARN, "Connexion au serveur…".into()),
            _ => (theme::BAD, "Serveur hors ligne".into()),
        }
    }
}

pub enum Action {
    Probe,
    EditAddress,
    /// What the form holds.
    Auth,
    Logout,
    SaveAddress,
    Join,
}

fn persist(app: &mut App, pairs: &[(&str, &str)]) {
    write(&mut app.cfg, pairs);
    app.touched();
    if let Err(e) = app.save() {
        app.say(format!("Enregistrement impossible: {e:#}"), true);
    }
}

fn handle(app: &mut App, ctx: &egui::Context, reply: Reply) {
    match reply {
        Reply::Ticket(result) => {
            app.online.join_pending = false;
            match result {
                Ok(ticket) => {
                    app.online.error = None;
                    app.start_online(ctx, ticket);
                }
                Err(e) if e.status == Some(401) => {
                    app.online.error = Some("Session expirée : reconnecte-toi.".into());
                    persist(app, &[("token", "")]);
                }
                Err(e) => app.online.error = Some(banned(&e).unwrap_or_else(|| format!("Connexion au serveur : {e}"))),
            }
        }
        Reply::Status(r) => app.online.status = Some(r),
        // The answer to a session that was left meanwhile is nobody's.
        Reply::Roster(token, r) if token == Settings::read(&app.doc).token => match r {
            Err(e) if e.status == Some(401) => {
                app.online.error = Some("Session expirée : reconnecte-toi.".into());
                persist(app, &[("token", "")]);
            }
            // What was shown stays while the server is away.
            Err(_) if matches!(app.online.roster, Some(Ok(_))) => {}
            r => app.online.roster = Some(r),
        },
        Reply::Roster(..) => {}
        Reply::News(Ok(news)) => app.online.news = news,
        Reply::News(Err(_)) => {}
        Reply::Info(r) => app.online.info = Some(r),
        Reply::Session { login, new, result } => {
            app.online.auth_pending = false;
            match result {
                Ok(s) => {
                    let login = if s.login.is_empty() { login } else { s.login };
                    app.online.form.leave(ctx);
                    (app.online.form.register, app.online.form.login) = (false, login.clone());
                    app.online.error = None;
                    (app.online.roster, app.online.picked, app.online.last_probe) = (None, None, None);
                    // The last three are an earlier version's: the character is chosen in the game now.
                    persist(
                        app,
                        &[("token", s.token.as_str()), ("login", login.as_str()), ("character", ""), ("character_name", ""), ("character_model", "")],
                    );
                }
                Err(e) => {
                    app.online.error = Some(refused(&e, new));
                    match e.status {
                        Some(401) => app.online.form.correct(signin::Field::Password),
                        Some(409) => app.online.form.correct(signin::Field::Login),
                        _ => {}
                    }
                }
            }
        }
    }
}

fn act(app: &mut App, action: Action) {
    let settings = Settings::read(&app.doc);
    match action {
        Action::Probe => {
            app.online.last_probe = Some(Instant::now());
            let api = settings.api.clone();
            app.online.jobs.spawn(move || Reply::Status(status(&api)));
            let server = settings.server.clone();
            app.online.jobs.spawn(move || Reply::Info(info(&server)));
            let api = settings.api.clone();
            app.online.jobs.spawn(move || Reply::News(news(&api)));
            if settings.logged_in() {
                app.online.jobs.spawn(move || {
                    let r = characters(&settings.api, &settings.token);
                    Reply::Roster(settings.token, r)
                });
            }
        }
        Action::Auth => {
            let new = app.online.form.register;
            let Some((login_name, password)) = app.online.form.filled() else { return };
            app.online.error = None;
            app.online.auth_pending = true;
            let api = settings.api.clone();
            let invite = settings.invite.clone();
            app.online.jobs.spawn(move || {
                let result = if new {
                    register(&api, &login_name, &password, &invite)
                } else {
                    login(&api, &login_name, &password)
                };
                Reply::Session {
                    login: login_name,
                    new,
                    result,
                }
            });
        }
        Action::Logout => {
            app.online.error = None;
            (app.online.roster, app.online.picked) = (None, None);
            persist(app, &[("token", "")]);
        }
        Action::EditAddress => {
            let view = &mut app.online;
            view.edit_address = !view.edit_address;
            let typed = |value: &str, built_in: Option<&'static str>| {
                if given(built_in) == Some(value) { String::new() } else { value.to_string() }
            };
            view.api_edit = typed(&settings.api, BUILT_IN.api);
            view.server_edit = typed(&settings.server, BUILT_IN.server);
        }
        Action::SaveAddress => {
            // An empty field is the address of the build, which is not written down.
            let or = |typed: &str, default: &str| if typed.is_empty() { default.to_string() } else { typed.to_string() };
            let api = or(app.online.api_edit.trim(), BUILT_IN.api());
            let server = or(app.online.server_edit.trim(), BUILT_IN.server());
            if !api.starts_with("http://") && !api.starts_with("https://") {
                app.online.error = Some("L'adresse de l'API commence par http:// ou https://".into());
                return;
            }
            if !server.contains(':') {
                app.online.error = Some("Le serveur s'écrit hôte:port.".into());
                return;
            }
            app.online.error = None;
            app.online.edit_address = false;
            app.online.status = None;
            app.online.info = None;
            app.online.last_probe = None;
            let api_value = if api == BUILT_IN.api() { String::new() } else { api };
            let server_value = if server == BUILT_IN.server() { String::new() } else { server };
            persist(app, &[("api", api_value.as_str()), ("server", server_value.as_str())]);
        }
        Action::Join => {
            if app.online.join_pending {
                return;
            }
            app.online.join_pending = true;
            app.online.error = None;
            let api = settings.api.clone();
            let token = settings.token.clone();
            app.online.jobs.spawn(move || Reply::Ticket(ticket(&api, &token)));
        }
    }
}

fn action_button(text: String, fill: Color32, stroke: Color32, color: Color32) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text).family(theme::semibold()).color(color))
        .fill(fill)
        .stroke(if stroke == Color32::TRANSPARENT { Stroke::NONE } else { Stroke::new(1.0, stroke) })
        .corner_radius(CornerRadius::same(10))
}

pub fn address_card(view: &mut View, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        theme::section(ui, "Adresse du serveur");
        egui::Grid::new(ui.scope_id().with("online-address")).num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
            theme::muted(ui, "API HTTP");
            ui.add(egui::TextEdit::singleline(&mut view.api_edit).desired_width(360.0).hint_text(BuiltIn::shown(BUILT_IN.api(), BUILT_IN.api)));
            ui.end_row();
            theme::muted(ui, "Serveur UDP (hôte:port)");
            ui.add(egui::TextEdit::singleline(&mut view.server_edit).desired_width(360.0).hint_text(BuiltIn::shown(BUILT_IN.server(), BUILT_IN.server)));
            ui.end_row();
        });
        ui.horizontal(|ui| {
            if ui.add(action_button("Appliquer".into(), theme::ACCENT, Color32::TRANSPARENT, Color32::WHITE)).clicked() {
                actions.push(Action::SaveAddress);
            }
            if ui.add(egui::Button::new("Annuler").corner_radius(CornerRadius::same(10))).clicked() {
                view.edit_address = false;
            }
        });
    });
}

/// The screen of a build made without a server: no address, no account, no request.
fn no_server(ui: &mut egui::Ui) {
    theme::header(ui, ph::GLOBE, "En ligne", "");
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add_space(36.0);
            ui.label(theme::icon(ph::LOCK_SIMPLE, 46.0, theme::ACCENT));
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Pas de serveur").size(30.0).family(theme::bold()).color(Color32::WHITE));
            theme::muted(ui, "Ce launcher a été compilé sans l'adresse du serveur. La version publiée sur GitHub l'a.");
            ui.add_space(36.0);
        });
    });
}

/// The whole screen. Replies from the background threads are applied first,
/// then the cards are drawn and the clicks they produced are acted on.
pub fn online_panel(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    if !crate::PRIVATE && given(BUILT_IN.server).is_none() {
        no_server(ui);
        return;
    }
    let idle = app.launch.is_none();
    if app.pack.state(&app.root) != pack::State::On || app.pack.busy() {
        theme::header(ui, ph::GLOBE, "En ligne", "");
        let root = app.root.clone();
        app.pack.offer(ui, &root, idle);
        return;
    }
    for reply in app.online.jobs.poll() {
        handle(app, ctx, reply);
    }
    if app.online.jobs.pending > 0 {
        ctx.request_repaint_after(Duration::from_millis(100));
    }
    let settings = Settings::read(&app.doc);
    let mut actions = Vec::new();
    if app.online.last_probe.is_none_or(|t| t.elapsed() > PROBE_EVERY) && app.online.jobs.pending == 0 && app.launch.is_none() {
        actions.push(Action::Probe);
    }
    if !settings.logged_in() && !app.online.form.is_open() && app.online.form.login.is_empty() {
        app.online.form.login = settings.login.clone();
    }
    world::screen(app, ui, ctx, &settings, &mut actions);
    for action in actions {
        act(app, action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_launcher::store;

    #[test]
    fn the_character_shown_is_the_one_clicked_or_the_last_played() {
        let v = serde_json::json!({ "max": 5, "last": 7, "characters": [
            { "id": 3, "name": "Ana", "level": 0, "xp": 0, "xp_next": 109, "money": 5000, "played": 0 },
            { "id": 7, "name": "Beto", "level": 12, "xp": 40, "xp_next": 347, "money": -4, "played": 90 }] });
        let mut view = View { roster: Some(Ok(roster_of(&v))), ..View::default() };
        assert_eq!(view.shown().map(|c| (c.id, c.level, c.money)), Some((7, 12, 0)));
        view.picked = Some(3);
        assert_eq!(view.shown().map(|c| c.name.as_str()), Some("Ana"));
        view.picked = Some(99);
        assert_eq!(view.shown().map(|c| c.id), Some(7));
        view.roster = Some(Ok(roster_of(&Value::Null)));
        assert_eq!(view.shown(), None);
    }

    #[test]
    fn online_settings_read_defaults_and_round_trip_through_lmb_toml() {
        let empty = Settings::read(&LmbDoc::new());
        assert_eq!(empty.api, BUILT_IN.api());
        assert_eq!(empty.server, BUILT_IN.server());
        assert!(!empty.logged_in());

        let mut cfg = LmbConfig::default();
        let token = "0f".repeat(32);
        write(
            &mut cfg,
            &[
                ("api", "http://play.example.net:7790"),
                ("server", "play.example.net:7790"),
                ("login", "dohko"),
                ("token", token.as_str()),
            ],
        );
        let doc = cfg.document();
        let s = Settings::read(&doc);
        assert_eq!(s.api, "http://play.example.net:7790");
        assert_eq!(s.server, "play.example.net:7790");
        assert_eq!(s.login, "dohko");
        assert_eq!(s.token, token);
        assert!(s.logged_in());

        let dir = std::env::temp_dir().join(format!("7th-online-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        store::save_lmb(&dir, &cfg, "online").unwrap();
        let text = std::fs::read_to_string(dir.join("lmb.toml")).unwrap();
        assert!(text.contains("[online]"), "{text}");
        let loaded = store::load_lmb(&dir).unwrap();
        assert_eq!(Settings::read(&loaded.document()), s);

        // Logging out removes the token, keeps the rest.
        let mut loaded = loaded;
        write(&mut loaded, &[("token", "")]);
        store::save_lmb(&dir, &loaded, "logout").unwrap();
        let again = Settings::read(&store::load_lmb(&dir).unwrap().document());
        assert_eq!(again.login, "dohko");
        assert!(again.token.is_empty());
        assert!(!again.logged_in());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unreachable_server_is_reported_offline_without_blocking_for_long() {
        // A closed UDP port: no reply (ICMP unreachable or silence), within the timeout.
        let started = Instant::now();
        let r = info("127.0.0.1:1");
        assert!(r.is_err(), "{r:?}");
        assert!(started.elapsed() < Duration::from_secs(4));
        assert!(info("not a host").is_err());
        // The HTTP side: a refused connection is "serveur injoignable", not a panic.
        let e = status("http://127.0.0.1:1").unwrap_err();
        assert_eq!(e.status, None, "{e:?}");
        assert!(ApiError::offline("x").to_string() == "x");
    }

    fn leak(s: String) -> Option<&'static str> {
        Some(s.leak())
    }

    /// The build's server, `cert` for its certificate.
    fn build_of(api: String, cert: String) -> BuiltIn {
        BuiltIn {
            api: leak(api),
            server: Some("192.0.2.7:7791"),
            cert: leak(cert),
            invite: Some("open-sesame"),
        }
    }

    /// A certificate for the address `ip` that signs itself, as `install-online.sh` makes it.
    fn self_signed(ip: &str) -> (rcgen::Certificate, rcgen::KeyPair) {
        let key = rcgen::KeyPair::generate().unwrap();
        let mut params = rcgen::CertificateParams::new(vec![ip.to_string()]).unwrap();
        params.is_ca = rcgen::IsCa::ExplicitNoCa;
        params.key_usages = vec![rcgen::KeyUsagePurpose::DigitalSignature];
        params.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::ServerAuth];
        (params.self_signed(&key).unwrap(), key)
    }

    /// An HTTPS server on 127.0.0.1 with this certificate; it answers every request with its body.
    fn https_echo(cert: &rcgen::Certificate, key: &rcgen::KeyPair) -> String {
        use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
        use std::io::{BufRead, BufReader, Read, Write};
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
        let provider = std::sync::Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![cert.der().clone()], key)
            .unwrap();
        let config = std::sync::Arc::new(config);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let api = format!("https://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            for tcp in listener.incoming().flatten() {
                let conn = rustls::ServerConnection::new(config.clone()).unwrap();
                let mut s = BufReader::new(rustls::StreamOwned::new(conn, tcp));
                let (mut line, mut len) = (String::new(), 0);
                while s.read_line(&mut line).is_ok_and(|n| n > 2) {
                    let l = line.to_ascii_lowercase();
                    len = l.strip_prefix("content-length:").map_or(len, |v| v.trim().parse().unwrap());
                    line.clear();
                }
                let mut body = vec![0; len];
                if s.read_exact(&mut body).is_err() {
                    continue;
                }
                if body.is_empty() {
                    body = b"{}".to_vec();
                }
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.get_mut().write_all(&[head.as_bytes(), &body].concat());
            }
        });
        api
    }

    #[test]
    fn the_builds_online_server_is_known_by_its_certificate_alone() {
        use rcgen::PublicKeyData as _;
        let (cert, key) = self_signed("127.0.0.1");
        let api = https_echo(&cert, &key);
        let get = |b: &BuiltIn, api: &str| call_with(b, api, "/status", None, Method::Get);

        let pinned = build_of(api.clone(), cert.pem());
        assert_eq!(get(&pinned, &api), Ok(serde_json::json!({})));
        let sent = serde_json::json!({ "login": "ana_01" });
        assert_eq!(call_with(&pinned, &api, "/api/login", None, Method::Post(sent.clone())), Ok(sent));

        // Same address, same names, another key; then no certificate, so the web's authorities.
        let (other, other_key) = self_signed("127.0.0.1");
        assert_ne!(key.der_bytes(), other_key.der_bytes());
        for refuses in [
            build_of(api.clone(), other.pem()),
            build_of(api.clone(), String::new()),
            build_of("https://192.0.2.7:7791".into(), cert.pem()),
        ] {
            let e = get(&refuses, &api).unwrap_err();
            assert_eq!((e.status, e.message.as_str()), (None, "certificat du serveur refusé"));
        }
        // The right certificate at an address it is not for.
        let (elsewhere, its_key) = self_signed("192.0.2.7");
        let api = https_echo(&elsewhere, &its_key);
        let e = get(&build_of(api.clone(), elsewhere.pem()), &api).unwrap_err();
        assert_eq!(e.message, "certificat du serveur refusé");
    }

    #[test]
    fn a_certificate_of_the_online_build_is_pem_or_its_base64() {
        // Base64 of "-----BEGIN CERTIFICATE-----\nAAEC\n-----END CERTIFICATE-----\n".
        let pem = "-----BEGIN CERTIFICATE-----\nAAEC\n-----END CERTIFICATE-----\n";
        let base64 = "LS0tLS1CRUdJTiBDRVJUSUZJQ0FURS0tLS0tCkFBRUMKLS0tLS1FTkQgQ0VSVElGSUNBVEUtLS0tLQo=";
        assert_eq!(certificate(pem).unwrap().der(), [0, 1, 2]);
        assert_eq!(certificate(base64).unwrap().der(), [0, 1, 2]);
        assert!(certificate("not one").is_none() && certificate("AAEC").is_none());
        // One that cannot be read stops the call: it is not a build without a certificate.
        let api = "https://192.0.2.7:7791";
        let e = call_with(&build_of(api.into(), "not one".into()), api, "/status", None, Method::Get).unwrap_err();
        assert_eq!(e.message, "certificat du serveur illisible dans cette version");
    }

    #[test]
    fn the_online_builds_values_are_the_defaults_and_are_never_told() {
        let api = "https://192.0.2.7:7791";
        let build = build_of(api.into(), "not one".into());
        let ours = Settings::read_with(&LmbDoc::new(), &build);
        assert_eq!((ours.api.as_str(), ours.server.as_str(), ours.invite.as_str()), (api, "192.0.2.7:7791", "open-sesame"));
        let said = format!("{ours:?}");
        assert!(!said.contains("192.0.2.7") && !said.contains("sesame"), "{said}");
        assert_eq!(BuiltIn::shown(api, build.api), "serveur de 7th");
        assert_eq!(BuiltIn::shown("http://a:1", build.api), "http://a:1");

        // Set by hand they win, and the build's invite does not go to another server.
        let mut cfg = LmbConfig::default();
        write(&mut cfg, &[("api", "https://play.example.net"), ("server", "play.example.net:7790")]);
        let theirs = Settings::read_with(&cfg.document(), &build);
        assert_eq!((theirs.api.as_str(), theirs.server.as_str()), ("https://play.example.net", "play.example.net:7790"));
        assert_eq!(theirs.invite, "");
        write(&mut cfg, &[("invite", "theirs")]);
        assert_eq!(Settings::read_with(&cfg.document(), &build).invite, "theirs");
        assert!(build.owns("HTTPS://192.0.2.7:7791/") && !build.owns("https://192.0.2.70:7791"));

        // Plain HTTP to a server known by its certificate is refused, without its address.
        let plain = build_of("http://192.0.2.7:7791".into(), "-----BEGIN CERTIFICATE-----\nAAEC\n-----END CERTIFICATE-----\n".into());
        let e = call_with(&plain, "http://192.0.2.7:7791", "/status", None, Method::Get).unwrap_err();
        assert_eq!(e.message, "requête impossible");
    }

    #[test]
    fn an_online_refusal_says_what_to_do() {
        let e = |status| ApiError { status: Some(status), message: "bad invite".into() };
        assert_eq!(refused(&e(403), true), "Code d'invitation refusé.");
        let ban = |message: &str| banned(&ApiError { status: Some(403), message: message.into() });
        assert_eq!(ban("banned").unwrap(), "Tu es banni de ce serveur.");
        assert!(ban("banned 2026-12-28 14:05").unwrap().contains("2026-12-28 14:05"));
        assert_eq!(ban("bad invite"), None);
        assert!(refused(&e(429), true).contains("demain") && !refused(&e(429), false).contains("demain"));
        assert_eq!(refused(&e(409), true), "Ce pseudo est déjà pris.");
        // Nothing of the server's own words gets to the player.
        for status in [400, 401, 404, 413, 500, 503] {
            assert!(!refused(&e(status), false).contains("invite"), "{status}");
        }
        let bad = |message: &str| refused(&ApiError { status: Some(400), message: message.into() }, true);
        assert!(bad("login: 3 to 24 chars of a-z, A-Z, 0-9 or _").starts_with("Ce pseudo"));
        assert!(bad("password: at least 8 chars").contains("8 caractères"));
        assert!(bad("password: at most 256 bytes").contains("trop long") && bad("password: no control characters").contains("invisible"));
        assert_eq!(refused(&ApiError::offline("serveur injoignable"), false), "Connexion impossible : serveur injoignable.");
    }

    #[test]
    fn the_session_gives_the_login_as_the_server_keeps_it() {
        let s = |v| session_of(&v).unwrap().login;
        assert_eq!(s(serde_json::json!({ "token": "a", "account_id": 1, "login": "Dohko" })), "Dohko");
        assert_eq!(s(serde_json::json!({ "token": "a", "account_id": 1 })), "", "a server from before");
    }

    /// `cargo test -p seventh-launcher --features online built_in_online_server -- --ignored`, with
    /// the build's variables set: its real server answers, by its certificate and over UDP.
    #[test]
    #[ignore = "asks the server the build is made for"]
    fn the_built_in_online_server_answers() {
        assert!(given(BUILT_IN.cert).is_some(), "SEVENTH_ONLINE_CERT is not set");
        assert!(status(BUILT_IN.api()).is_ok_and(|s| s.max > 0));
        assert!(info(BUILT_IN.server()).is_ok_and(|i| i.max > 0));
    }

    #[test]
    fn jobs_answer_once_each_through_the_channel() {
        let mut jobs = Jobs::default();
        jobs.spawn(|| Reply::Info(Err("a".into())));
        jobs.spawn(|| Reply::Ticket(Ok("b".into())));
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut got = 0;
        while got < 2 && Instant::now() < deadline {
            got += jobs.poll().len();
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(got, 2);
        assert_eq!(jobs.pending, 0);
    }
}
