//! The "En ligne" screen and its background client (`docs/online.md`,
//! "Launcher"): the server's HTTP API over `ureq`, the UDP INFO round trip
//! through `seventh_proto`, every call on a thread so the window never waits,
//! and the `[online]` keys of `lmb.toml`.
use crate::{app::App, theme};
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

pub const SECTION: &str = "online";
pub const DEFAULT_API: &str = "http://127.0.0.1:7790";
pub const DEFAULT_SERVER: &str = "127.0.0.1:7790";
/// Every HTTP call gives up after this.
pub const TIMEOUT: Duration = Duration::from_secs(5);
/// The UDP INFO round trip gives up after this.
const INFO_TIMEOUT: Duration = Duration::from_secs(2);
/// The server status is asked again after this while the tab is shown.
const PROBE_EVERY: Duration = Duration::from_secs(20);

/// Model choices for a new character: (label, 64-bit model key in hex). `0`
/// is "the ped the game gives": the engine does not switch the player's model
/// yet. The two lead characters' keys are those VI:MP 0.3.8 logged when it
/// switched to them (`player model 0x...: done`), to be confirmed in game.
pub const MODELS: &[(&str, &str)] = &[
    ("Personnage par défaut", "0"),
    ("Jason", "51ebb88a92dcc30f"),
    ("Lucia", "fbf1dae41545b75d"),
];

/// The label of a model key, or the key itself when unknown.
pub fn model_label(hex: &str) -> String {
    MODELS
        .iter()
        .find(|(_, key)| key.eq_ignore_ascii_case(hex.trim()))
        .map_or_else(|| format!("modèle {}", hex.trim()), |(label, _)| label.to_string())
}

// ---- settings ----------------------------------------------------------------------------------

/// The `[online]` section of `lmb.toml`.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub api: String,
    pub server: String,
    pub login: String,
    pub token: String,
    pub character: Option<i64>,
    pub character_name: String,
    pub character_model: String,
}

impl Settings {
    pub fn read(doc: &LmbDoc) -> Self {
        let text = |key: &str| {
            doc.get(SECTION, key)
                .and_then(|v| v.scalar_text())
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        };
        let or = |value: String, default: &str| if value.is_empty() { default.to_string() } else { value };
        Self {
            api: or(text("api"), DEFAULT_API),
            server: or(text("server"), DEFAULT_SERVER),
            login: text("login"),
            token: text("token"),
            character: text("character").parse().ok(),
            character_name: text("character_name"),
            character_model: text("character_model"),
        }
    }

    pub fn logged_in(&self) -> bool {
        self.token.len() == 64 && self.token.bytes().all(|b| b.is_ascii_hexdigit())
    }

    pub fn has_character(&self) -> bool {
        self.character.is_some() && !self.character_name.is_empty() && !self.character_model.is_empty()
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
}

#[derive(Clone, Debug, PartialEq)]
pub struct Character {
    pub id: i64,
    pub name: String,
    pub model: String,
    pub last_pos: Option<[f32; 4]>,
    pub money: i64,
}

/// What the UDP INFO round trip says.
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub name: String,
    pub players: u8,
    pub max: u8,
    pub version: u16,
    pub ping_ms: u64,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .http_status_as_error(false)
        .user_agent("7th-launcher")
        .build()
        .new_agent()
}

fn describe(e: ureq::Error) -> ApiError {
    ApiError::offline(match e {
        ureq::Error::Timeout(_) => "délai dépassé (5 s)".to_string(),
        ureq::Error::HostNotFound => "hôte introuvable".to_string(),
        ureq::Error::ConnectionFailed | ureq::Error::Io(_) => "serveur injoignable".to_string(),
        ureq::Error::BadUri(u) => format!("adresse invalide : {u}"),
        other => other.to_string(),
    })
}

enum Method {
    Get,
    Post(Value),
    Delete,
}

/// One call of the design doc's API: JSON in, JSON out, `{"error"}` bodies
/// turned into `ApiError` with their status.
fn call(api: &str, path: &str, token: Option<&str>, method: Method) -> Result<Value, ApiError> {
    let url = format!("{}{}", api.trim().trim_end_matches('/'), path);
    let bearer = token.map(|t| format!("Bearer {t}"));
    let agent = agent();
    let sent = match method {
        Method::Get => {
            let mut r = agent.get(url.as_str());
            if let Some(b) = &bearer {
                r = r.header("Authorization", b.as_str());
            }
            r.call()
        }
        Method::Delete => {
            let mut r = agent.delete(url.as_str());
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

/// `POST /api/register`.
pub fn register(api: &str, login: &str, password: &str) -> Result<Session, ApiError> {
    let body = serde_json::json!({ "login": login, "password": password });
    session_of(&call(api, "/api/register", None, Method::Post(body))?)
}

/// `POST /api/login`.
pub fn login(api: &str, login: &str, password: &str) -> Result<Session, ApiError> {
    let body = serde_json::json!({ "login": login, "password": password });
    session_of(&call(api, "/api/login", None, Method::Post(body))?)
}

/// Parse the `characters` array of `GET /api/characters`.
pub fn parse_characters(v: &Value) -> Vec<Character> {
    v["characters"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|c| {
                    Some(Character {
                        id: int(&c["id"])?,
                        name: text(&c["name"]),
                        model: text(&c["model"]),
                        last_pos: c["last_pos"].as_array().and_then(|p| {
                            let mut out = [0f32; 4];
                            for (slot, x) in out.iter_mut().zip(p.iter()) {
                                *slot = x.as_f64()? as f32;
                            }
                            (p.len() >= 3).then_some(out)
                        }),
                        money: int(&c["money"]).unwrap_or_default(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `GET /api/characters`.
pub fn characters(api: &str, token: &str) -> Result<Vec<Character>, ApiError> {
    Ok(parse_characters(&call(api, "/api/characters", Some(token), Method::Get)?))
}

/// `POST /api/characters`: the new character's id.
pub fn create_character(api: &str, token: &str, name: &str, model_hex: &str) -> Result<i64, ApiError> {
    let body = serde_json::json!({ "name": name, "model": model_hex });
    let v = call(api, "/api/characters", Some(token), Method::Post(body))?;
    int(&v["id"]).ok_or_else(|| ApiError::offline("le serveur n'a pas renvoyé d'identifiant"))
}

/// `POST /api/characters/<id>/select`.
pub fn select_character(api: &str, token: &str, id: i64) -> Result<(), ApiError> {
    call(api, &format!("/api/characters/{id}/select"), Some(token), Method::Post(Value::Null)).map(|_| ())
}

/// `DELETE /api/characters/<id>`.
pub fn delete_character(api: &str, token: &str, id: i64) -> Result<(), ApiError> {
    call(api, &format!("/api/characters/{id}"), Some(token), Method::Delete).map(|_| ())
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
    socket
        .send(&seventh_proto::info_request(t))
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
        result: Result<Session, ApiError>,
    },
    Characters(Result<Vec<Character>, ApiError>),
    Created(Result<i64, ApiError>),
    Selected {
        id: i64,
        result: Result<(), ApiError>,
    },
    Deleted {
        id: i64,
        result: Result<(), ApiError>,
    },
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
    pub login: String,
    pub password: String,
    pub status: Option<Result<Status, ApiError>>,
    pub info: Option<Result<Info, String>>,
    pub characters: Option<Vec<Character>>,
    pub new_name: String,
    pub new_model: usize,
    pub confirm_delete: Option<i64>,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub edit_address: bool,
    pub api_edit: String,
    pub server_edit: String,
    last_probe: Option<Instant>,
    characters_for: Option<String>,
    auth_pending: bool,
}

impl View {
    pub fn online(&self) -> bool {
        matches!(self.status, Some(Ok(_))) || matches!(self.info, Some(Ok(_)))
    }

    fn chosen_model(&self) -> String {
        MODELS.get(self.new_model).map_or_else(|| "0".to_string(), |(_, key)| key.to_string())
    }
}

enum Action {
    Probe,
    Auth { register: bool },
    Logout,
    LoadCharacters,
    Create,
    Select(i64),
    Delete(i64),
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

fn forget_selection(app: &mut App) {
    persist(app, &[("character", ""), ("character_name", ""), ("character_model", "")]);
}

fn handle(app: &mut App, reply: Reply) {
    match reply {
        Reply::Status(r) => app.online.status = Some(r),
        Reply::Info(r) => app.online.info = Some(r),
        Reply::Session { login, result } => {
            app.online.auth_pending = false;
            match result {
                Ok(s) => {
                    app.online.password.clear();
                    app.online.error = None;
                    app.online.notice = Some(format!("Connecté en tant que {login}"));
                    app.online.characters = None;
                    app.online.characters_for = None;
                    persist(app, &[("token", s.token.as_str()), ("login", login.as_str())]);
                }
                Err(e) => {
                    app.online.error = Some(match e.status {
                        Some(401) => "Identifiant ou mot de passe refusé.".into(),
                        Some(409) => "Cet identifiant est déjà pris.".into(),
                        _ => e.message,
                    });
                }
            }
        }
        Reply::Characters(result) => match result {
            Ok(list) => {
                let settings = Settings::read(&app.doc);
                if let Some(id) = settings.character
                    && !list.iter().any(|c| c.id == id)
                {
                    forget_selection(app);
                }
                app.online.characters = Some(list);
            }
            Err(e) => {
                if e.status == Some(401) {
                    app.online.error = Some("Session expirée : reconnecte-toi.".into());
                    app.online.characters = None;
                    persist(app, &[("token", "")]);
                } else {
                    app.online.error = Some(format!("Personnages : {e}"));
                    app.online.characters_for = None;
                }
            }
        },
        Reply::Created(result) => match result {
            Ok(_) => {
                app.online.new_name.clear();
                app.online.error = None;
                app.online.notice = Some("Personnage créé".into());
                reload_characters(app);
            }
            Err(e) => app.online.error = Some(format!("Création : {e}")),
        },
        Reply::Selected { id, result } => match result {
            Ok(()) => {
                let found = app
                    .online
                    .characters
                    .as_ref()
                    .and_then(|list| list.iter().find(|c| c.id == id))
                    .map(|c| (c.name.clone(), c.model.clone()));
                if let Some((name, model)) = found {
                    let id = id.to_string();
                    app.online.error = None;
                    app.online.notice = Some(format!("{name} sélectionné"));
                    persist(app, &[("character", id.as_str()), ("character_name", name.as_str()), ("character_model", model.as_str())]);
                }
                reload_characters(app);
            }
            Err(e) => app.online.error = Some(format!("Sélection : {e}")),
        },
        Reply::Deleted { id, result } => match result {
            Ok(()) => {
                if Settings::read(&app.doc).character == Some(id) {
                    forget_selection(app);
                }
                app.online.error = None;
                app.online.notice = Some("Personnage supprimé".into());
                reload_characters(app);
            }
            Err(e) => app.online.error = Some(format!("Suppression : {e}")),
        },
    }
}

/// Ask the server for the character list again, right now (after a create,
/// a delete or a selection), without waiting for a logout.
fn reload_characters(app: &mut App) {
    let settings = Settings::read(&app.doc);
    if !settings.logged_in() {
        return;
    }
    app.online.characters_for = Some(settings.token.clone());
    let api = settings.api.clone();
    let token = settings.token.clone();
    app.online.jobs.spawn(move || Reply::Characters(characters(&api, &token)));
}

fn act(app: &mut App, ctx: &egui::Context, action: Action) {
    let settings = Settings::read(&app.doc);
    match action {
        Action::Probe => {
            app.online.last_probe = Some(Instant::now());
            let api = settings.api.clone();
            app.online.jobs.spawn(move || Reply::Status(status(&api)));
            let server = settings.server.clone();
            app.online.jobs.spawn(move || Reply::Info(info(&server)));
        }
        Action::Auth { register: wants_account } => {
            let login_name = app.online.login.trim().to_string();
            let password = app.online.password.clone();
            if login_name.len() < 3 || !login_name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
                app.online.error = Some("L'identifiant fait 3 à 24 caractères : a-z, 0-9, _".into());
                return;
            }
            if password.chars().count() < 8 {
                app.online.error = Some("Le mot de passe fait au moins 8 caractères.".into());
                return;
            }
            app.online.error = None;
            app.online.auth_pending = true;
            let api = settings.api.clone();
            app.online.jobs.spawn(move || {
                let result = if wants_account {
                    register(&api, &login_name, &password)
                } else {
                    login(&api, &login_name, &password)
                };
                Reply::Session {
                    login: login_name,
                    result,
                }
            });
        }
        Action::Logout => {
            app.online.characters = None;
            app.online.characters_for = None;
            app.online.confirm_delete = None;
            app.online.error = None;
            app.online.notice = Some("Déconnecté".into());
            persist(app, &[("token", "")]);
        }
        Action::LoadCharacters => {
            app.online.characters_for = Some(settings.token.clone());
            let api = settings.api.clone();
            let token = settings.token.clone();
            app.online.jobs.spawn(move || Reply::Characters(characters(&api, &token)));
        }
        Action::Create => {
            let name = app.online.new_name.trim().to_string();
            let model = app.online.chosen_model();
            if name.len() < 2 || name.len() > 32 {
                app.online.error = Some("Le nom fait 2 à 32 caractères.".into());
                return;
            }
            app.online.error = None;
            let api = settings.api.clone();
            let token = settings.token.clone();
            app.online.jobs.spawn(move || Reply::Created(create_character(&api, &token, &name, &model)));
        }
        Action::Select(id) => {
            let api = settings.api.clone();
            let token = settings.token.clone();
            app.online.jobs.spawn(move || Reply::Selected {
                id,
                result: select_character(&api, &token, id),
            });
        }
        Action::Delete(id) => {
            app.online.confirm_delete = None;
            let api = settings.api.clone();
            let token = settings.token.clone();
            app.online.jobs.spawn(move || Reply::Deleted {
                id,
                result: delete_character(&api, &token, id),
            });
        }
        Action::SaveAddress => {
            let api = app.online.api_edit.trim().to_string();
            let server = app.online.server_edit.trim().to_string();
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
            let api_value = if api == DEFAULT_API { String::new() } else { api };
            let server_value = if server == DEFAULT_SERVER { String::new() } else { server };
            persist(app, &[("api", api_value.as_str()), ("server", server_value.as_str())]);
        }
        Action::Join => app.start_online(ctx),
    }
}

fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.18))
        .stroke(Stroke::new(1.0, color))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(12.5).family(theme::semibold()).color(color));
        });
}

fn action_button(text: String, fill: Color32, stroke: Color32, color: Color32) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text).family(theme::semibold()).color(color))
        .fill(fill)
        .stroke(if stroke == Color32::TRANSPARENT { Stroke::NONE } else { Stroke::new(1.0, stroke) })
        .corner_radius(CornerRadius::same(10))
}

fn address_card(view: &mut View, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        theme::section(ui, "Adresse du serveur");
        egui::Grid::new(ui.scope_id().with("online-address")).num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
            theme::muted(ui, "API HTTP");
            ui.add(egui::TextEdit::singleline(&mut view.api_edit).desired_width(360.0).hint_text(DEFAULT_API));
            ui.end_row();
            theme::muted(ui, "Serveur UDP (hôte:port)");
            ui.add(egui::TextEdit::singleline(&mut view.server_edit).desired_width(360.0).hint_text(DEFAULT_SERVER));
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

fn auth_card(view: &mut View, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(theme::icon(ph::USER_CIRCLE, 22.0, theme::ACCENT));
            theme::section(ui, "Compte");
        });
        theme::muted(ui, "Identifiant : 3 à 24 caractères (a-z, 0-9, _). Mot de passe : 8 caractères au moins.");
        ui.add_space(6.0);
        let mut submit = false;
        egui::Grid::new(ui.scope_id().with("online-auth")).num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
            theme::muted(ui, "Identifiant");
            let r = ui.add(egui::TextEdit::singleline(&mut view.login).desired_width(260.0));
            submit |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.end_row();
            theme::muted(ui, "Mot de passe");
            let r = ui.add(egui::TextEdit::singleline(&mut view.password).password(true).desired_width(260.0));
            submit |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.end_row();
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let busy = view.auth_pending;
            if ui.add_enabled(!busy, action_button(format!("{}  Se connecter", ph::SIGN_IN), theme::ACCENT, Color32::TRANSPARENT, Color32::WHITE)).clicked() || (submit && !busy) {
                actions.push(Action::Auth { register: false });
            }
            if ui.add_enabled(!busy, action_button(format!("{}  Créer un compte", ph::USER_PLUS), theme::FIELD, theme::ACCENT, theme::ACCENT)).clicked() {
                actions.push(Action::Auth { register: true });
            }
            if busy {
                ui.spinner();
            }
        });
    });
}

fn position_text(c: &Character) -> String {
    match c.last_pos {
        Some([x, y, z, _]) => format!("dernière position {}, {}, {}", x.round(), y.round(), z.round()),
        None => "nouveau".to_string(),
    }
}

fn characters_card(view: &mut View, ui: &mut egui::Ui, settings: &Settings, actions: &mut Vec<Action>) {
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(theme::icon(ph::USERS_THREE, 22.0, theme::ACCENT));
            theme::section(ui, "Personnages");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(action_button(format!("{}  Se déconnecter", ph::SIGN_OUT), theme::FIELD, theme::CARD_EDGE, theme::TEXT)).clicked() {
                    actions.push(Action::Logout);
                }
                theme::muted(ui, &format!("compte {}", settings.login));
            });
        });
        ui.add_space(6.0);
        match &view.characters {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    theme::muted(ui, "Lecture des personnages…");
                });
            }
            Some(list) if list.is_empty() => {
                theme::muted(ui, "Aucun personnage : crée le premier ci-dessous.");
            }
            Some(list) => {
                let list = list.clone();
                for c in &list {
                    let selected = settings.character == Some(c.id);
                    let frame = egui::Frame::new()
                        .fill(if selected { theme::ACCENT.gamma_multiply(0.16) } else { theme::FIELD })
                        .stroke(Stroke::new(1.0, if selected { theme::ACCENT } else { theme::CARD_EDGE }))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(egui::Margin::symmetric(14, 10));
                    frame.show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(&c.name).size(16.0).family(theme::semibold()).color(Color32::WHITE));
                                    if selected {
                                        pill(ui, "sélectionné", theme::ACCENT);
                                    }
                                });
                                theme::muted(ui, &format!("{} · {} · {} $", model_label(&c.model), position_text(c), c.money));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if view.confirm_delete == Some(c.id) {
                                    if ui.add(action_button("Confirmer la suppression".into(), theme::BAD, Color32::TRANSPARENT, Color32::WHITE)).clicked() {
                                        actions.push(Action::Delete(c.id));
                                    }
                                    if ui.add(egui::Button::new("Annuler").corner_radius(CornerRadius::same(10))).clicked() {
                                        view.confirm_delete = None;
                                    }
                                } else {
                                    if ui.add(action_button(format!("{} Supprimer", ph::TRASH), theme::FIELD, theme::BAD, theme::BAD)).clicked() {
                                        view.confirm_delete = Some(c.id);
                                    }
                                    if !selected && ui.add(action_button(format!("{} Sélectionner", ph::CHECK), theme::FIELD, theme::ACCENT, theme::ACCENT)).clicked() {
                                        actions.push(Action::Select(c.id));
                                    }
                                }
                            });
                        });
                    });
                    ui.add_space(4.0);
                }
            }
        }
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        theme::section(ui, "Créer un personnage");
        theme::muted(ui, "Trois personnages par compte au plus.");
        egui::Grid::new(ui.scope_id().with("online-create")).num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
            theme::muted(ui, "Nom");
            ui.add(egui::TextEdit::singleline(&mut view.new_name).desired_width(260.0).char_limit(32));
            ui.end_row();
            theme::muted(ui, "Modèle");
            let current = MODELS.get(view.new_model).map_or("", |(label, _)| *label);
            egui::ComboBox::from_id_salt(ui.scope_id().with("online-model"))
                .selected_text(current)
                .width(320.0)
                .show_ui(ui, |ui| {
                    for (i, (label, _)) in MODELS.iter().enumerate() {
                        ui.selectable_value(&mut view.new_model, i, *label);
                    }
                });
            ui.end_row();
        });
        ui.add_space(4.0);
        let full = view.characters.as_ref().is_some_and(|l| l.len() >= 3);
        let r = ui.add_enabled(!full, action_button(format!("{}  Créer un personnage", ph::PLUS), theme::ACCENT, Color32::TRANSPARENT, Color32::WHITE));
        if r.clicked() {
            actions.push(Action::Create);
        }
        if full {
            r.on_disabled_hover_text("Trois personnages au plus par compte.");
        }
    });
}

/// The whole screen. Replies from the background threads are applied first,
/// then the cards are drawn and the clicks they produced are acted on.
/// The screen of a build without the online mode: no address, no account, no request.
fn coming_soon(ui: &mut egui::Ui) {
    theme::header(ui, ph::GLOBE, "En ligne", "");
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add_space(36.0);
            ui.label(theme::icon(ph::LOCK_SIMPLE, 46.0, theme::ACCENT));
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Bientôt").size(30.0).family(theme::bold()).color(Color32::WHITE));
            theme::muted(ui, "Le mode en ligne est en préparation. Il s'ouvrira dans une prochaine version.");
            ui.add_space(36.0);
        });
    });
}

pub fn online_panel(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    if !crate::ONLINE {
        coming_soon(ui);
        return;
    }
    for reply in app.online.jobs.poll() {
        handle(app, reply);
    }
    if app.online.jobs.pending > 0 {
        ctx.request_repaint_after(Duration::from_millis(100));
    }
    let settings = Settings::read(&app.doc);
    let mut actions = Vec::new();
    if app.online.last_probe.is_none_or(|t| t.elapsed() > PROBE_EVERY) && app.online.jobs.pending == 0 {
        actions.push(Action::Probe);
    }
    if settings.logged_in() && app.online.characters.is_none() && app.online.characters_for.as_deref() != Some(settings.token.as_str()) {
        actions.push(Action::LoadCharacters);
    }
    if !settings.logged_in() && app.online.login.is_empty() {
        app.online.login = settings.login.clone();
    }

    theme::header(ui, ph::GLOBE, "En ligne", "Un serveur, un personnage gardé sur le serveur, le monde en liberté. Le profil de jeu en ligne est séparé des sauvegardes de l'histoire.");
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let mut toggle_address = false;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(theme::icon(ph::BROADCAST, 22.0, theme::ACCENT));
                theme::section(ui, "Serveur");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if app.online.jobs.pending > 0 {
                        ui.spinner();
                    }
                    if ui.add(egui::Button::new(format!("{} Actualiser", ph::ARROWS_CLOCKWISE)).corner_radius(CornerRadius::same(10))).clicked() {
                        actions.push(Action::Probe);
                    }
                    if ui.add(egui::Button::new(format!("{} Adresse", ph::GEAR)).corner_radius(CornerRadius::same(10))).clicked() {
                        toggle_address = true;
                    }
                });
            });
            ui.add_space(4.0);
            let view = &app.online;
            let (dot, line) = match (&view.status, &view.info) {
                (None, None) => (theme::WARN, "Interrogation du serveur…".to_string()),
                (Some(Ok(s)), info) => {
                    let ping = match info {
                        Some(Ok(i)) => format!(" · ping {} ms", i.ping_ms),
                        _ => String::new(),
                    };
                    let name = if s.name.is_empty() { settings.server.clone() } else { s.name.clone() };
                    (theme::OK, format!("{name} · {} / {} joueurs · version {}{ping}", s.players, s.max, s.version))
                }
                (_, Some(Ok(i))) => (
                    theme::OK,
                    format!("{} · {} / {} joueurs · protocole v{} · ping {} ms · API HTTP injoignable", i.name, i.players, i.max, i.version, i.ping_ms),
                ),
                (Some(Err(e)), _) => (theme::BAD, format!("hors ligne · {e}")),
                (None, Some(Err(e))) => (theme::BAD, format!("hors ligne · {e}")),
            };
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 5.0, dot);
                ui.label(egui::RichText::new(line).size(15.0));
            });
            theme::muted(ui, &format!("API {}   ·   UDP {}", settings.api, settings.server));
        });
        if toggle_address {
            app.online.edit_address = !app.online.edit_address;
            if app.online.edit_address {
                app.online.api_edit = settings.api.clone();
                app.online.server_edit = settings.server.clone();
            }
        }
        ui.add_space(12.0);
        if app.online.edit_address {
            address_card(&mut app.online, ui, &mut actions);
            ui.add_space(12.0);
        }
        if settings.logged_in() {
            characters_card(&mut app.online, ui, &settings, &mut actions);
        } else {
            auth_card(&mut app.online, ui, &mut actions);
        }
        if let Some(e) = &app.online.error {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(format!("{} {e}", ph::WARNING)).color(theme::BAD));
        } else if let Some(n) = &app.online.notice {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(format!("{} {n}", ph::CHECK)).color(theme::OK));
        }
        ui.add_space(18.0);
        let ready = settings.logged_in() && settings.has_character() && app.online.online() && app.ready_to_play();
        let join = egui::Button::new(
            egui::RichText::new(format!("{}   REJOINDRE", ph::GLOBE)).size(18.0).family(theme::bold()).color(Color32::WHITE),
        )
        .fill(if ready { theme::ACCENT } else { theme::ACCENT_DIM })
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(14))
        .min_size(egui::vec2(360.0, 64.0));
        let r = ui.add_enabled(ready, join);
        let r = if ready {
            r
        } else if !settings.logged_in() {
            r.on_disabled_hover_text("Connecte-toi d'abord.")
        } else if !settings.has_character() {
            r.on_disabled_hover_text("Sélectionne un personnage.")
        } else if !app.online.online() {
            r.on_disabled_hover_text("Le serveur ne répond pas.")
        } else if app.launch.is_some() {
            r.on_disabled_hover_text("Le jeu tourne déjà.")
        } else {
            r.on_disabled_hover_text("Le moteur ou le matériel n'est pas encore vérifié.")
        };
        if r.clicked() {
            actions.push(Action::Join);
        }
        if settings.has_character() {
            theme::muted(
                ui,
                &format!(
                    "Rejoint avec {} ({}) sur {}, {}.",
                    settings.character_name,
                    model_label(&settings.character_model),
                    settings.server,
                    "monde vide : pas d'histoire, pas de sauvegarde"
                ),
            );
        }
        ui.add_space(12.0);
    });
    for action in actions {
        act(app, ctx, action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_launcher::store;

    #[test]
    fn online_settings_read_defaults_and_round_trip_through_lmb_toml() {
        let empty = Settings::read(&LmbDoc::new());
        assert_eq!(empty.api, DEFAULT_API);
        assert_eq!(empty.server, DEFAULT_SERVER);
        assert!(!empty.logged_in());
        assert!(!empty.has_character());

        let mut cfg = LmbConfig::default();
        let token = "0f".repeat(32);
        write(
            &mut cfg,
            &[
                ("api", "http://play.example.net:7790"),
                ("server", "play.example.net:7790"),
                ("login", "dohko"),
                ("token", token.as_str()),
                ("character", "7"),
                ("character_name", "Dohko"),
                ("character_model", "1a2b"),
            ],
        );
        let doc = cfg.document();
        let s = Settings::read(&doc);
        assert_eq!(s.api, "http://play.example.net:7790");
        assert_eq!(s.server, "play.example.net:7790");
        assert_eq!(s.login, "dohko");
        assert_eq!(s.token, token);
        assert_eq!(s.character, Some(7));
        assert!(s.logged_in() && s.has_character());

        let dir = std::env::temp_dir().join(format!("7th-online-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        store::save_lmb(&dir, &cfg, "online").unwrap();
        let text = std::fs::read_to_string(dir.join("lmb.toml")).unwrap();
        assert!(text.contains("[online]"), "{text}");
        let loaded = store::load_lmb(&dir).unwrap();
        assert_eq!(Settings::read(&loaded.document()), s);

        // Logging out removes the token and the selection, keeps the rest.
        let mut loaded = loaded;
        write(&mut loaded, &[("token", ""), ("character", ""), ("character_name", ""), ("character_model", "")]);
        store::save_lmb(&dir, &loaded, "logout").unwrap();
        let again = Settings::read(&store::load_lmb(&dir).unwrap().document());
        assert_eq!(again.login, "dohko");
        assert!(again.token.is_empty() && again.character.is_none());
        assert!(!again.logged_in());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn characters_parse_from_the_api_shape_and_models_have_labels() {
        let v: Value = serde_json::from_str(
            r#"{"characters":[
                {"id":1,"name":"Dohko","model":"1a2b","created":10,"last_pos":[-2283.9,-5936.5,2.9,0.0],"money":500},
                {"id":"2","name":"Shiryu","model":"0","created":11,"last_pos":null,"money":0}
            ]}"#,
        )
        .unwrap();
        let list = parse_characters(&v);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, 1);
        assert_eq!(list[0].last_pos.map(|p| p[0].round()), Some(-2284.0));
        assert_eq!(position_text(&list[0]), "dernière position -2284, -5937, 3");
        assert_eq!(list[1].id, 2);
        assert_eq!(position_text(&list[1]), "nouveau");
        assert_eq!(model_label("0"), "Personnage par défaut");
        assert_eq!(model_label("dead"), "modèle dead");
        assert_eq!(parse_characters(&Value::Null), vec![]);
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

    #[test]
    fn jobs_answer_once_each_through_the_channel() {
        let mut jobs = Jobs::default();
        jobs.spawn(|| Reply::Info(Err("a".into())));
        jobs.spawn(|| Reply::Created(Ok(3)));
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
