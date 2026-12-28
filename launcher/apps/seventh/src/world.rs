//! What the "En ligne" screen shows: the character with their photo and
//! level, the account's five places, what is new, and the button into the
//! world. [`crate::online`] asks the server and does what is clicked.
use crate::{
    app::App,
    assets::{self, Tex},
    emblem,
    online::{Action, Character, Settings, View},
    theme,
};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, StrokeKind, UiBuilder, pos2, vec2};
use egui_phosphor::regular as ph;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const GAP: f32 = 16.0;
const SLOTS_H: f32 = 132.0;
const BUTTON_H: f32 = 60.0;
/// The photos folder is looked at again after this.
const LOOK_EVERY: Duration = Duration::from_secs(3);

/// The photos the game took ([`larp_launcher::launch::online_photos_dir`]).
#[derive(Default)]
pub struct Photos {
    looked: Option<Instant>,
    /// By character: the file, and it in memory (none when it cannot be read).
    kept: HashMap<i64, (PathBuf, Option<Tex>)>,
}

/// The newest `<id>-<look>.png` of each character in `dir`.
fn newest(dir: &Path) -> HashMap<i64, PathBuf> {
    let mut found: HashMap<i64, (std::time::SystemTime, PathBuf)> = HashMap::new();
    for file in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        let id = name.strip_suffix(".png").and_then(|n| n.split_once('-')).and_then(|(id, _)| id.parse::<i64>().ok());
        let at = file.metadata().and_then(|m| m.modified());
        if let (Some(id), Ok(at)) = (id, at)
            && found.get(&id).is_none_or(|(t, _)| at > *t)
        {
            found.insert(id, (at, file.path()));
        }
    }
    found.into_iter().map(|(id, (_, path))| (id, path)).collect()
}

impl Photos {
    fn look(&mut self, ctx: &egui::Context, root: &Path) {
        if self.looked.is_some_and(|t| t.elapsed() < LOOK_EVERY) {
            return;
        }
        self.looked = Some(Instant::now());
        let now = newest(&larp_launcher::launch::online_photos_dir(root));
        self.kept.retain(|id, (path, _)| now.get(id) == Some(path));
        for (id, path) in now {
            self.kept.entry(id).or_insert_with(|| {
                let tex = std::fs::read(&path).ok().and_then(|b| assets::picture(ctx, &format!("photo-{id}"), &b));
                (path, tex)
            });
        }
    }

    fn of(&self, id: i64) -> Option<&Tex> {
        self.kept.get(&id)?.1.as_ref()
    }
}

/// `12500` as `12 500`.
pub fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{a0}');
        }
        out.push(d);
    }
    if n < 0 { format!("-{out}") } else { out }
}

fn played(seconds: u64) -> String {
    match (seconds / 3600, seconds / 60 % 60) {
        (0, 0) => "Pas encore joué".into(),
        (0, m) => format!("{m} min de jeu"),
        (h, m) => format!("{h} h {m:02} de jeu"),
    }
}

/// `2026-12-28` as `28 décembre`; anything else as it is.
pub fn day(date: &str) -> String {
    const MONTHS: [&str; 12] = [
        "janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre",
    ];
    let parts: Vec<_> = date.split('-').map(str::parse::<usize>).collect();
    match parts.as_slice() {
        [Ok(_), Ok(m @ 1..=12), Ok(d @ 1..=31)] => format!("{d}{} {}", if *d == 1 { "er" } else { "" }, MONTHS[m - 1]),
        _ => date.to_string(),
    }
}

/// From `a` to `b` across `rect`, left to right (or down).
fn fade(p: &egui::Painter, rect: Rect, a: Color32, b: Color32, down: bool) {
    let mut mesh = egui::Mesh::default();
    let colors = if down { [a, a, b, b] } else { [a, b, b, a] };
    for (at, color) in [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()].into_iter().zip(colors) {
        mesh.colored_vertex(at, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(mesh);
}

const HERO: Color32 = Color32::from_rgb(13, 18, 29);

pub fn screen(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context, settings: &Settings, actions: &mut Vec<Action>) {
    let root = app.root.clone();
    app.online.photos.look(ctx, &root);
    top(&app.online, ui, settings, actions);
    ui.add_space(6.0);
    let room = ui.available_height();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if app.online.edit_address {
            crate::online::address_card(&mut app.online, ui, actions);
            ui.add_space(GAP);
        }
        let h = (room - 4.0).clamp(520.0, 760.0);
        let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let side = (all.width() * 0.34).clamp(250.0, 340.0);
        let right = Rect::from_min_max(pos2(all.right() - side, all.top()), all.max);
        let left = Rect::from_min_max(all.min, pos2(right.left() - GAP, all.bottom()));
        if settings.logged_in() {
            let hero_rect = Rect::from_min_max(left.min, pos2(left.right(), left.bottom() - SLOTS_H - GAP));
            hero(app, ui, hero_rect, actions);
            slots(&mut app.online, ui, Rect::from_min_max(pos2(left.left(), hero_rect.bottom() + GAP), left.max));
        } else {
            welcome(&mut app.online, ui, left, actions);
        }
        let foot = if settings.logged_in() { 64.0 + GAP } else { 0.0 };
        news(&app.online, ui, Rect::from_min_max(right.min, pos2(right.right(), right.bottom() - foot)));
        if foot > 0.0 {
            account(ui, Rect::from_min_max(pos2(right.left(), right.bottom() - 64.0), right.max), settings, actions);
        }
        if !crate::PRIVATE {
            ui.add_space(GAP);
            let idle = app.launch.is_none();
            if let crate::pack::Event::Changed(said) = app.pack.off_card(ui, &root, idle) {
                app.probe_engine();
                app.say(said, false);
            }
        }
        ui.add_space(8.0);
    });
}

/// The title, and at its right whether the server is there.
fn top(view: &View, ui: &mut egui::Ui, settings: &Settings, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.label(theme::icon(ph::GLOBE, 26.0, theme::ACCENT));
        ui.label(RichText::new("En ligne").size(26.0).family(theme::bold()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if crate::PRIVATE && App::icon_button(ui, ph::GEAR, "Adresse du serveur") {
                actions.push(Action::EditAddress);
            }
            if App::icon_button(ui, ph::ARROWS_CLOCKWISE, "Actualiser") {
                actions.push(Action::Probe);
            }
            let (dot, text) = view.server_line();
            egui::Frame::new().fill(theme::CARD).corner_radius(CornerRadius::same(18)).inner_margin(egui::Margin::symmetric(16, 8)).show(ui, |ui| {
                ui.label(RichText::new(text).family(theme::semibold()));
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 5.0, dot);
            }).response.on_hover_text(settings.where_shown());
        });
    });
}

/// The card everything important is on: `tex` at its right, fading into it.
fn ground(ui: &egui::Ui, rect: Rect, tex: Option<&Tex>) -> Rect {
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    p.rect_filled(rect, 16, HERO);
    let photo = Rect::from_min_max(pos2(rect.right() - (rect.height() * 0.68).min(rect.width() * 0.56), rect.top()), rect.max);
    match tex {
        Some(tex) => {
            assets::cover(ui, tex, photo, 16, Color32::WHITE);
            // Its left corners are square under the fade.
            let edge = Rect::from_min_max(pos2(photo.left() + 15.0, photo.top()), pos2(photo.left() + photo.width() * 0.43, photo.bottom()));
            p.rect_filled(Rect::from_min_max(photo.min, pos2(photo.left() + 16.0, photo.bottom())), 0, HERO);
            fade(&p, edge, HERO, Color32::TRANSPARENT, false);
        }
        None => {
            let glow = theme::ACCENT.gamma_multiply(0.20);
            fade(&p, Rect::from_min_max(photo.min, photo.max - vec2(16.0, 0.0)), Color32::TRANSPARENT, glow, false);
            p.rect_filled(Rect::from_min_max(pos2(photo.right() - 16.0, photo.top()), photo.max), CornerRadius { nw: 0, sw: 0, ne: 16, se: 16 }, glow);
        }
    }
    p.rect_stroke(rect, 16, Stroke::new(1.0, theme::CARD_EDGE), StrokeKind::Inside);
    photo
}

/// The big button; false while it cannot be used, with why under the pointer.
fn big_button(ui: &mut egui::Ui, icon: &str, text: &str, no: Option<&str>) -> bool {
    let ready = no.is_none();
    let button = egui::Button::new(RichText::new(format!("{icon}   {text}")).size(18.0).family(theme::bold()).color(Color32::WHITE))
        .fill(if ready { theme::ACCENT } else { theme::ACCENT_DIM })
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(12))
        .min_size(vec2(ui.available_width(), BUTTON_H));
    let r = ui.vertical_centered(|ui| ui.add_enabled(ready, button)).inner;
    match no {
        Some(why) => r.on_disabled_hover_text(why).clicked(),
        None => r.clicked(),
    }
}

fn hero(app: &mut App, ui: &mut egui::Ui, rect: Rect, actions: &mut Vec<Action>) {
    let playing = app.launch.is_some();
    let ready = app.ready_to_play();
    let view = &app.online;
    let who = view.shown().cloned();
    let tex = who.as_ref().and_then(|c| view.photos.of(c.id));
    let photo = ground(ui, rect, tex);
    if tex.is_none() {
        let p = ui.painter();
        p.text(photo.center() - vec2(0.0, 16.0), Align2::CENTER_CENTER, if who.is_some() { ph::USER } else { ph::USER_PLUS }, FontId::proportional(110.0), theme::ACCENT.gamma_multiply(0.55));
        if who.is_some() {
            p.text(photo.center() + vec2(0.0, 74.0), Align2::CENTER_CENTER, "La photo se prend en jeu", FontId::proportional(13.0), theme::MUTED);
        }
    }
    let area = Rect::from_min_max(rect.min + vec2(28.0, 26.0), pos2((photo.left() + 46.0).max(rect.left() + 300.0), rect.bottom() - 24.0));
    ui.scope_builder(UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
        match (&view.roster, &who) {
            (_, Some(c)) => {
                emblem::cut(ui.painter(), area.min, Align2::LEFT_TOP, &c.name, FontId::new(32.0, theme::bold()), Color32::WHITE, area.width());
                ui.add_space(62.0);
                level(ui, c);
                ui.add_space(18.0);
                for (icon, text) in [(ph::WALLET, format!("{} $", grouped(c.money))), (ph::CLOCK, played(c.played))] {
                    ui.horizontal(|ui| {
                        ui.label(theme::icon(icon, 20.0, theme::ACCENT));
                        ui.label(RichText::new(text).size(16.0));
                    });
                }
            }
            (Some(Ok(_)), None) => {
                ui.label(RichText::new("Crée ton premier\npersonnage").size(30.0).family(theme::bold()).color(Color32::WHITE));
                ui.add_space(6.0);
                ui.label(RichText::new("Visage, coiffure, tatouages, vêtements\u{a0}: tout se choisit dans le jeu, à ton arrivée.").color(theme::MUTED));
            }
            (Some(Err(e)), None) => {
                ui.label(RichText::new("Personnages indisponibles").size(24.0).family(theme::bold()).color(Color32::WHITE));
                ui.label(RichText::new(e.message.clone()).color(theme::MUTED));
            }
            (None, None) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Chargement de tes personnages").color(theme::MUTED));
                });
            }
        }
    });
    let foot = Rect::from_min_max(pos2(area.left(), rect.bottom() - 24.0 - BUTTON_H), area.max);
    let no = if playing {
        Some("Le jeu tourne déjà.")
    } else if !view.online() {
        Some("Le serveur ne répond pas.")
    } else if !ready {
        Some("Le moteur ou le matériel n'est pas encore vérifié.")
    } else {
        None
    };
    let (icon, text) = match who {
        _ if playing => (ph::PLAY, "EN JEU"),
        None if matches!(view.roster, Some(Ok(_))) => (ph::USER_PLUS, "LANCER ET CRÉER"),
        _ => (ph::PLAY, "GO, LANCER"),
    };
    ui.scope_builder(UiBuilder::new().max_rect(foot), |ui| {
        if big_button(ui, icon, text, no) {
            actions.push(Action::Join);
        }
    });
    if let Some(e) = &view.error {
        let at = Rect::from_min_max(pos2(area.left(), foot.top() - 50.0), pos2(area.right(), foot.top() - 6.0));
        ui.scope_builder(UiBuilder::new().max_rect(at).layout(egui::Layout::bottom_up(egui::Align::Min)), |ui| {
            ui.label(RichText::new(format!("{} {e}", ph::WARNING)).color(theme::BAD));
        });
    }
}

/// The emblem, the tier's name and the way to the next level.
fn level(ui: &mut egui::Ui, c: &Character) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 74.0), Sense::hover());
    let p = ui.painter();
    emblem::paint(p, pos2(r.left() + 46.0, r.center().y), 22.0, c.level);
    let x = r.left() + 108.0;
    p.text(pos2(x, r.top() + 8.0), Align2::LEFT_TOP, format!("Niveau {}", c.level), FontId::new(18.0, theme::semibold()), Color32::WHITE);
    p.text(pos2(r.right(), r.top() + 12.0), Align2::RIGHT_TOP, emblem::tier_name(c.level), FontId::proportional(13.0), theme::ACCENT);
    let bar = Rect::from_min_max(pos2(x, r.top() + 38.0), pos2(r.right(), r.top() + 45.0));
    let part = if c.xp_next == 0 { 1.0 } else { c.xp as f32 / c.xp_next as f32 };
    emblem::bar(p, bar, part);
    let text = if c.xp_next == 0 { "Dernier niveau".into() } else { format!("{} / {} XP", grouped(c.xp), grouped(c.xp_next)) };
    p.text(pos2(x, r.top() + 52.0), Align2::LEFT_TOP, text, FontId::proportional(12.5), theme::MUTED);
}

/// The account's places: whoever is in one is shown when it is clicked.
fn slots(view: &mut View, ui: &mut egui::Ui, rect: Rect) {
    let Some(Ok(roster)) = &view.roster else { return };
    let n = roster.max.max(roster.characters.len()).max(1);
    let gap = 10.0;
    let w = (rect.width() - gap * (n - 1) as f32) / n as f32;
    let shown = view.shown().map(|c| c.id);
    let mut pick = None;
    for i in 0..n {
        let r = Rect::from_min_size(pos2(rect.left() + i as f32 * (w + gap), rect.top()), vec2(w, rect.height()));
        let c = roster.characters.get(i);
        let response = ui.interact(r, ui.scope_id().with(("place", i)), Sense::click());
        let hovered = response.hovered();
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let Some(c) = c else {
            p.rect_filled(r, 12, Color32::from_rgba_premultiplied(8, 10, 16, 120));
            p.rect_stroke(r, 12, Stroke::new(1.0, Color32::from_white_alpha(22)), StrokeKind::Inside);
            p.text(r.center() - vec2(0.0, 10.0), Align2::CENTER_CENTER, ph::PLUS, FontId::proportional(24.0), theme::MUTED);
            p.text(r.center() + vec2(0.0, 20.0), Align2::CENTER_CENTER, "Libre", FontId::proportional(13.0), theme::MUTED);
            response.on_hover_text("Un personnage se crée dans le jeu.");
            continue;
        };
        p.rect_filled(r, 12, HERO);
        match view.photos.of(c.id) {
            Some(tex) => {
                // Head and shoulders: the top of the photo.
                let part = (r.height() / r.width() * tex.size.x / tex.size.y * 0.62).min(0.5);
                let uv = Rect::from_min_max(pos2(0.19, 0.04), pos2(0.81, 0.04 + part));
                tex.image().uv(uv).corner_radius(CornerRadius::same(12)).paint_at(ui, r);
            }
            None => {
                p.text(r.center() - vec2(0.0, 16.0), Align2::CENTER_CENTER, ph::USER, FontId::proportional(40.0), theme::ACCENT.gamma_multiply(0.6));
            }
        }
        let low = Rect::from_min_max(pos2(r.left(), r.bottom() - 62.0), r.max - vec2(0.0, 12.0));
        fade(&p, low, Color32::TRANSPARENT, Color32::from_black_alpha(215), true);
        p.rect_filled(Rect::from_min_max(pos2(r.left(), low.bottom()), r.max), CornerRadius { nw: 0, ne: 0, sw: 12, se: 12 }, Color32::from_black_alpha(215));
        emblem::cut(&p, pos2(r.left() + 10.0, r.bottom() - 40.0), Align2::LEFT_TOP, &c.name, FontId::new(13.0, theme::semibold()), Color32::WHITE, w - 20.0);
        p.text(pos2(r.left() + 10.0, r.bottom() - 22.0), Align2::LEFT_TOP, format!("Niveau {}", c.level), FontId::proportional(11.5), theme::MUTED);
        let on = shown == Some(c.id);
        if on || hovered {
            p.rect_stroke(r, 12, Stroke::new(2.0, if on { theme::ACCENT } else { Color32::from_white_alpha(90) }), StrokeKind::Inside);
        }
        if response.on_hover_text(&c.name).clicked() {
            pick = Some(c.id);
        }
    }
    if pick.is_some() {
        view.picked = pick;
    }
}

/// Nobody logged in: who one is, or becomes.
fn welcome(view: &mut View, ui: &mut egui::Ui, rect: Rect, actions: &mut Vec<Action>) {
    let photo = ground(ui, rect, None);
    let c = photo.center();
    ui.painter().text(c, Align2::CENTER_CENTER, ph::USERS_THREE, FontId::proportional(130.0), theme::ACCENT.gamma_multiply(0.5));
    let width = (photo.left() - rect.left() - 8.0).clamp(300.0, 420.0);
    let area = Rect::from_min_max(rect.min + vec2(28.0, 26.0), pos2(rect.left() + 28.0 + width, rect.bottom() - 24.0));
    ui.scope_builder(UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
        ui.label(RichText::new("Rejoins le monde").size(30.0).family(theme::bold()).color(Color32::WHITE));
        ui.label(RichText::new("Un compte garde tes personnages, leur argent et leur niveau.").color(theme::MUTED));
        ui.add_space(20.0);
        let mut submit = false;
        let mut field = |ui: &mut egui::Ui, title: &str, text: &mut String, hint: &str, secret: bool| {
            ui.label(RichText::new(title).family(theme::semibold()));
            let edit = egui::TextEdit::singleline(text)
                .password(secret)
                .hint_text(RichText::new(hint).color(theme::MUTED))
                .margin(egui::Margin::symmetric(14, 11))
                .desired_width(f32::INFINITY);
            let r = ui.add(edit);
            submit |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(8.0);
        };
        field(ui, "Identifiant", &mut view.login, "a-z, 0-9 et _", false);
        field(ui, "Mot de passe", &mut view.password, "8 caractères au moins", true);
        ui.add_space(6.0);
        let busy = view.auth_pending();
        if big_button(ui, ph::SIGN_IN, "SE CONNECTER", busy.then_some("Un instant…")) || (submit && !busy) {
            actions.push(Action::Auth { register: false });
        }
        ui.add_space(4.0);
        let new = egui::Button::new(RichText::new(format!("{}   Créer un compte", ph::USER_PLUS)).family(theme::semibold()).color(theme::ACCENT))
            .fill(theme::FIELD)
            .stroke(Stroke::new(1.0, theme::ACCENT))
            .corner_radius(CornerRadius::same(12))
            .min_size(vec2(ui.available_width(), 46.0));
        if ui.vertical_centered(|ui| ui.add_enabled(!busy, new)).inner.clicked() {
            actions.push(Action::Auth { register: true });
        }
        if let Some(e) = &view.error {
            ui.add_space(4.0);
            ui.label(RichText::new(format!("{} {e}", ph::WARNING)).color(theme::BAD));
        }
    });
}

fn card(ui: &egui::Ui, rect: Rect) {
    ui.painter().rect(rect, 16, theme::CARD, Stroke::new(1.0, theme::CARD_EDGE), StrokeKind::Inside);
}

fn news(view: &View, ui: &mut egui::Ui, rect: Rect) {
    card(ui, rect);
    ui.scope_builder(UiBuilder::new().max_rect(rect.shrink2(vec2(20.0, 18.0))).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
        ui.horizontal(|ui| {
            ui.label(theme::icon(ph::MEGAPHONE, 22.0, theme::ACCENT));
            theme::section(ui, "Nouveautés");
        });
        ui.add_space(6.0);
        if view.news.is_empty() {
            theme::muted(ui, if view.online() { "Rien de nouveau pour l'instant." } else { "Elles s'affichent quand le serveur répond." });
            return;
        }
        egui::ScrollArea::vertical().id_salt("news").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 10.0);
            for (i, n) in view.news.iter().enumerate() {
                if i > 0 {
                    ui.add_space(8.0);
                    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(line, 0, Color32::from_white_alpha(22));
                    ui.add_space(8.0);
                }
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(RichText::new(day(&n.date)).size(12.0).family(theme::semibold()).color(theme::ACCENT));
                ui.label(RichText::new(&n.title).size(15.5).family(theme::semibold()).color(Color32::WHITE));
                ui.label(RichText::new(&n.text).size(13.5).color(theme::MUTED));
            }
        });
    });
}

fn account(ui: &mut egui::Ui, rect: Rect, settings: &Settings, actions: &mut Vec<Action>) {
    card(ui, rect);
    let name = Rect::from_min_max(rect.min, pos2(rect.right() - 60.0, rect.bottom()));
    let p = ui.painter();
    p.text(pos2(name.left() + 30.0, name.center().y), Align2::CENTER_CENTER, ph::USER_CIRCLE, FontId::proportional(24.0), theme::ACCENT);
    emblem::cut(p, pos2(name.left() + 52.0, name.center().y), Align2::LEFT_CENTER, &settings.login, FontId::new(15.0, theme::semibold()), theme::TEXT, name.width() - 56.0);
    let at = Rect::from_center_size(pos2(rect.right() - 32.0, rect.center().y), vec2(40.0, 40.0));
    ui.scope_builder(UiBuilder::new().max_rect(at), |ui| {
        if App::icon_button(ui, ph::SIGN_OUT, "Se déconnecter") {
            actions.push(Action::Logout);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_days_and_time_read_in_french() {
        assert_eq!([0, 999, 12_500, 1_234_567].map(grouped), ["0", "999", "12\u{a0}500", "1\u{a0}234\u{a0}567"]);
        assert_eq!((day("2026-12-28"), day("2027-01-01"), day("bientôt")), ("28 décembre".into(), "1er janvier".into(), "bientôt".into()));
        assert_eq!((played(20), played(660), played(11_100)), ("Pas encore joué".into(), "11 min de jeu".into(), "3 h 05 de jeu".into()));
    }

    #[test]
    fn a_characters_photo_is_the_newest_file_of_their_number() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["3-00ff.png", "31-00ff.png", "3-00aa.part", "x-1.png", "note.txt"] {
            std::fs::write(dir.path().join(name), name).unwrap();
        }
        let later = std::time::SystemTime::now() + Duration::from_secs(5);
        std::fs::File::create(dir.path().join("3-0a0a.png")).unwrap().set_modified(later).unwrap();
        let found = newest(dir.path());
        assert_eq!(found.len(), 2);
        assert!(found[&3].ends_with("3-0a0a.png") && found[&31].ends_with("31-00ff.png"));
        assert!(newest(&dir.path().join("none")).is_empty());
    }
}
