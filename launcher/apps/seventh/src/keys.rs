//! The Touches screen: every keyboard and mouse action of the game, its two
//! keys and the mouse sensitivities, with the table and the rules of the
//! in-game panel (`larp_settings_core::controls`).
//!
//! A change is saved at once in `lmb.toml`. A copy of the player's own keys
//! is kept per Windows user in `%LOCALAPPDATA%\7th\touches.toml`, outside the
//! install, so a new version extracted elsewhere starts with them.
use crate::{theme, widgets};
use eframe::egui::{self, Color32, RichText};
use egui_phosphor::regular as ph;
use larp_settings::lmb_config::LmbConfig;
use larp_settings_core::{
    controls::{
        BINDING_SLOTS, ControlGroup, ControlMeta, MAX_ADS_SENS, MIN_ADS_SENS, WHEEL_DOWN_VK,
        WHEEL_UP_VK, all_controls, cleared_slot, control_group, french_label, key_label_fr,
        parse_vk, rebind_plan, single_slot, slots_of, vk_name,
    },
    toml::{LmbDoc, LmbValue},
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const VK_ESCAPE: u8 = 0x1B;
const VK_DELETE: u8 = 0x2E;
/// F10 opens the in-game panel, so no action can take it.
const VK_F10: u8 = 0x79;

/// The `[controls]` options that belong to the player's keyboard and mouse.
const OPTIONS: [&str; 7] = [
    "sensitivity",
    "ads_sensitivity",
    "invert_y",
    "wheel_invert",
    "keyboard_driving",
    "vehicle_auto_center",
    "shift_sprint_toggle",
];

fn preset_table(preset: &str) -> &'static [(&'static str, &'static str)] {
    match preset.trim().to_ascii_lowercase().as_str() {
        "vodka" => LmbConfig::VODKA_CONTROL_BINDINGS,
        "classic" => LmbConfig::CLASSIC_CONTROL_BINDINGS,
        _ => &[],
    }
}

/// The file's preset name as the choice at the top of the screen.
fn preset_token(preset: &str) -> &'static str {
    match preset.trim().to_ascii_lowercase().as_str() {
        "vodka" => "vodka",
        "classic" => "classic",
        "custom" => "custom",
        _ => "default",
    }
}

fn action_of(name: &str) -> Option<&'static ControlMeta> {
    all_controls().find(|m| {
        m.key.eq_ignore_ascii_case(name) || m.aliases.iter().any(|a| a.eq_ignore_ascii_case(name))
    })
}

/// The bindings the game would read: the file's, an old alias taken as its
/// action unless the action itself is there, over those of the named preset.
fn entries(cfg: &LmbConfig) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = preset_table(&cfg.controls.preset)
        .iter()
        .map(|&(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    for alias_pass in [true, false] {
        for (name, keys) in &cfg.controls.bindings {
            if let Some(meta) = action_of(name)
                && meta.key.eq_ignore_ascii_case(name) != alias_pass
            {
                out.insert(meta.key.to_owned(), keys.clone());
            }
        }
    }
    out
}

fn write(cfg: &mut LmbConfig, changes: Vec<(&'static ControlMeta, String)>) {
    // Leaving a preset keeps its other keys: the file lists them all from now on.
    let full = entries(cfg);
    if preset_token(&cfg.controls.preset) != "custom" {
        for (key, keys) in &full {
            cfg.controls.bindings.insert(key.clone(), keys.clone());
        }
    }
    for (meta, keys) in changes {
        cfg.controls
            .bindings
            .retain(|name, _| action_of(name).is_none_or(|m| m.key != meta.key));
        cfg.set_control_binding(meta.key, &keys);
    }
}

/// Gives `vk` to a slot; returns the labels of the actions that lost it.
pub fn rebind(cfg: &mut LmbConfig, meta: &'static ControlMeta, slot: usize, vk: u8) -> Vec<&'static str> {
    let plan = rebind_plan(&entries(cfg), meta, slot, vk);
    let displaced = plan
        .iter()
        .filter(|(m, _)| m.key != meta.key)
        .map(|(m, _)| french_label(m))
        .collect();
    write(cfg, plan);
    displaced
}

pub fn clear(cfg: &mut LmbConfig, meta: &'static ControlMeta, slot: usize) {
    let text = cleared_slot(&entries(cfg), meta, slot);
    write(cfg, vec![(meta, text)]);
}

// ---- the copy kept outside the install -------------------------------------

fn copy_path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("7th").join("touches.toml"))
}

fn is_custom(doc: &LmbDoc) -> bool {
    doc.get("controls", "preset")
        .and_then(LmbValue::scalar_text)
        .is_some_and(|p| preset_token(&p) == "custom")
        && doc.section("controls.bindings").next().is_some()
}

/// What the copy becomes after the install's settings changed: the options
/// always follow, the keys only when they are the player's own, so trying a
/// preset never loses them.
fn updated_copy(old: Option<&LmbDoc>, doc: &LmbDoc) -> LmbDoc {
    let mut copy = old.cloned().unwrap_or_default();
    for key in OPTIONS {
        if let Some(value) = doc.get("controls", key) {
            copy.set("controls", key, value.clone());
        }
    }
    if is_custom(doc) || !is_custom(&copy) {
        copy_keys(doc, &mut copy);
    }
    copy
}

fn copy_keys(from: &LmbDoc, to: &mut LmbDoc) {
    let stale: Vec<String> = to.section("controls.bindings").map(|(k, _)| k.to_owned()).collect();
    for key in stale {
        to.remove("controls.bindings", &key);
    }
    for key in ["preset", "bindings_rev"] {
        if let Some(value) = from.get("controls", key) {
            to.set("controls", key, value.clone());
        }
    }
    for (key, value) in from.section("controls.bindings") {
        to.set("controls.bindings", key, value.clone());
    }
}

fn read_copy(path: &Path) -> Option<LmbDoc> {
    let text = std::fs::read_to_string(path).ok()?;
    let (doc, issues) = LmbDoc::parse_with_issues(&text);
    (issues.is_empty() && doc.section("controls").next().is_some()).then_some(doc)
}

/// Keeps the player's keys outside the install. A failure costs only the copy.
pub fn remember(doc: &LmbDoc) {
    let Some(path) = copy_path() else { return };
    let old = read_copy(&path);
    let new = updated_copy(old.as_ref(), doc);
    if new.section("controls").next().is_none() || old.as_ref() == Some(&new) {
        return;
    }
    let _ = (|| {
        std::fs::create_dir_all(path.parent()?).ok()?;
        let draft = path.with_extension("toml.new");
        std::fs::write(&draft, new.to_toml()).ok()?;
        std::fs::rename(&draft, &path).ok()
    })();
}

/// Puts the kept keys and options into `cfg`.
fn restore(cfg: &mut LmbConfig, copy: &LmbDoc) {
    cfg.edit_document(|doc| {
        for key in OPTIONS {
            if let Some(value) = copy.get("controls", key) {
                doc.set("controls", key, value.clone());
            }
        }
        copy_keys(copy, doc);
    });
}

/// A new install, with no keys of its own, takes the player's kept ones.
pub fn restore_into_new(cfg: &mut LmbConfig) -> bool {
    let doc = cfg.document();
    if doc.section("controls.bindings").next().is_some() {
        return false;
    }
    let Some(copy) = copy_path().and_then(|p| read_copy(&p)) else {
        return false;
    };
    restore(cfg, &copy);
    true
}

// ---- the capture -----------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Heard {
    Nothing,
    Key(u8),
    Clear,
    Cancel,
}

/// The rules of the in-game capture: Esc gives up, Suppr empties the slot, a
/// modifier counts when it is released alone. Keys already down when the
/// capture opens are ignored until they come up.
struct Listener {
    down: [bool; 256],
    modifier: Option<u8>,
    chord: bool,
}

impl Listener {
    fn new(down: [bool; 256]) -> Self {
        Self { down, modifier: None, chord: false }
    }

    fn bindable(vk: u8) -> bool {
        // Left and right modifiers also report their common key, the one bound.
        !matches!(vk, 0 | 0x03 | 0x07 | 0x0E | 0x0F | 0xA0..=0xA5 | VK_F10)
            && parse_vk(&vk_name(vk)) == Some(vk)
    }

    fn hear(&mut self, now: &[bool; 256]) -> Heard {
        for vk in 1..=0xFEu8 {
            let (was, is) = (self.down[usize::from(vk)], now[usize::from(vk)]);
            self.down[usize::from(vk)] = is;
            if was == is || !Self::bindable(vk) {
                continue;
            }
            match (vk, is) {
                (VK_ESCAPE, true) => return Heard::Cancel,
                (VK_DELETE, true) => return Heard::Clear,
                (VK_ESCAPE | VK_DELETE, false) => {}
                (0x10..=0x12, true) => {
                    self.chord = self.modifier.is_some();
                    self.modifier.get_or_insert(vk);
                }
                (0x10..=0x12, false) => {
                    if self.modifier == Some(vk) {
                        self.modifier = None;
                        if !std::mem::take(&mut self.chord) {
                            return Heard::Key(vk);
                        }
                    }
                }
                (_, true) => return Heard::Key(vk),
                (_, false) => {}
            }
        }
        Heard::Nothing
    }
}

/// The keys and mouse buttons down now, or pressed since the last call.
#[cfg(windows)]
fn keys_down() -> [bool; 256] {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    std::array::from_fn(|vk| {
        // SAFETY: a user32 query that takes the key's number and no pointer.
        (1..0xFF).contains(&vk) && unsafe { GetAsyncKeyState(vk as i32) } != 0
    })
}

#[cfg(not(windows))]
fn keys_down() -> [bool; 256] {
    [false; 256]
}

struct Capture {
    meta: &'static ControlMeta,
    slot: usize,
    listener: Listener,
}

pub enum Event {
    None,
    /// The settings changed and have to be saved now; the text is for the player.
    Save(String),
}

#[derive(Default)]
pub struct View {
    capture: Option<Capture>,
    /// The wheel notch the input hook took during a capture.
    wheel: Option<u8>,
    /// The click or key that ended a capture must not also press a button.
    quiet_until: Option<Instant>,
    filter: String,
    /// The kept copy, when it holds keys the current preset does not use.
    kept: Option<(Instant, Option<LmbDoc>)>,
}

impl View {
    /// Leaving the screen gives the capture up.
    pub fn leave(&mut self) {
        self.capture = None;
        self.wheel = None;
    }

    /// During a capture the window's own widgets see no key, click or wheel:
    /// Tab, Espace and the mouse buttons are answers here.
    pub fn filter_input(&mut self, input: &mut egui::RawInput) {
        let quiet = self.quiet_until.is_some_and(|t| Instant::now() < t);
        if self.capture.is_none() && !quiet {
            return;
        }
        let capturing = self.capture.is_some();
        let wheel = &mut self.wheel;
        input.events.retain(|e| match e {
            egui::Event::MouseWheel { delta, .. } => {
                if capturing && delta.y != 0.0 {
                    *wheel = Some(if delta.y > 0.0 { WHEEL_UP_VK } else { WHEEL_DOWN_VK });
                }
                false
            }
            egui::Event::Key { .. } | egui::Event::Text(_) => false,
            egui::Event::PointerButton { pressed, .. } => !pressed,
            _ => true,
        });
    }

    fn listen(&mut self, ctx: &egui::Context, cfg: &mut LmbConfig) -> Event {
        let Some(capture) = &mut self.capture else {
            return Event::None;
        };
        ctx.request_repaint_after(Duration::from_millis(12));
        let heard = if !ctx.input(|i| i.focused) {
            Heard::Cancel
        } else if let Some(vk) = self.wheel.take() {
            Heard::Key(vk)
        } else {
            capture.listener.hear(&keys_down())
        };
        let (meta, slot) = (capture.meta, capture.slot);
        if heard == Heard::Nothing {
            return Event::None;
        }
        self.leave();
        self.quiet_until = Some(Instant::now() + Duration::from_millis(300));
        match heard {
            Heard::Key(vk) => {
                let lost = rebind(cfg, meta, slot, vk);
                let mut said = format!("{} : {}, enregistré", french_label(meta), key_label_fr(vk));
                if !lost.is_empty() {
                    said += &format!(". Touche retirée de : {}", lost.join(", "));
                }
                Event::Save(said)
            }
            Heard::Clear => {
                clear(cfg, meta, slot);
                Event::Save(format!("{} : touche retirée", french_label(meta)))
            }
            Heard::Nothing | Heard::Cancel => Event::None,
        }
    }

    fn kept_copy(&mut self) -> Option<&LmbDoc> {
        if self.kept.as_ref().is_none_or(|(at, _)| at.elapsed() > Duration::from_secs(2)) {
            let copy = copy_path().and_then(|p| read_copy(&p)).filter(is_custom);
            self.kept = Some((Instant::now(), copy));
        }
        self.kept.as_ref().and_then(|(_, copy)| copy.as_ref())
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, cfg: &mut LmbConfig, playing: bool) -> Event {
        if playing {
            self.leave();
        }
        let mut event = self.listen(ui.ctx(), cfg);
        theme::header(
            ui,
            ph::KEYBOARD,
            "Touches",
            "Clavier et souris. Clique sur une case, puis appuie sur la touche, le bouton de la souris ou tourne la molette.",
        );
        if playing {
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::muted(ui, "Le jeu est lancé : change tes touches en jeu avec F10. Elles seront reprises ici à la fermeture du jeu.");
            });
            return event;
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if let Event::Save(said) = self.presets_card(ui, cfg) {
                event = Event::Save(said);
            }
            ui.add_space(12.0);
            let needle = self.filter.trim().to_lowercase();
            let entries = entries(cfg);
            for group in ControlGroup::ALL {
                let rows: Vec<&'static ControlMeta> = all_controls()
                    .filter(|m| control_group(m) == group && matches(m, &entries, &needle))
                    .collect();
                if rows.is_empty() {
                    continue;
                }
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    theme::section(ui, group.label_fr());
                    ui.add_space(4.0);
                    for meta in rows {
                        if let Event::Save(said) = self.row(ui, cfg, meta, &entries) {
                            event = Event::Save(said);
                        }
                    }
                });
                ui.add_space(12.0);
            }
        });
        event
    }

    fn presets_card(&mut self, ui: &mut egui::Ui, cfg: &mut LmbConfig) -> Event {
        let mut event = Event::None;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let preset = preset_token(&cfg.controls.preset);
            let mut options = vec![
                ("default", "Moderne".to_owned()),
                ("vodka", "Vodka".to_owned()),
                ("classic", "Classique".to_owned()),
            ];
            if preset == "custom" {
                options.push(("custom", "Personnalisé".to_owned()));
            }
            line(ui, "Disposition", "Choisir une disposition remplace toutes les touches.", |ui| {
                if let Some(picked) = widgets::segmented(ui, &options, preset) {
                    cfg.apply_controls_preset(&picked);
                    event = Event::Save("Disposition enregistrée".into());
                }
            });
            if preset != "custom" && self.kept_copy().is_some() {
                line(ui, "Mes touches", "Tes touches personnalisées ont été gardées sur ce PC.", |ui| {
                    if ui.button(format!("{}  Reprendre mes touches", ph::ARROW_COUNTER_CLOCKWISE)).clicked()
                        && let Some(copy) = self.kept_copy()
                    {
                        restore(cfg, copy);
                        event = Event::Save("Tes touches ont été reprises".into());
                    }
                });
            }
            for (key, label, about, min, max) in [
                ("sensitivity", "Sensibilité de la souris", "Vitesse de la caméra.", 0.10, 5.0),
                ("ads_sensitivity", "Sensibilité en visée", "Multiplie la vitesse de la caméra pendant la visée.", MIN_ADS_SENS, MAX_ADS_SENS),
            ] {
                let percent = |v: f32| (v * 100.0).round() as i64;
                let now = cfg
                    .document()
                    .get("controls", key)
                    .and_then(LmbValue::scalar_text)
                    .and_then(|t| t.trim().parse::<f32>().ok())
                    .unwrap_or(1.0);
                line(ui, label, about, |ui| {
                    if let Some(v) = widgets::range(ui, egui::Id::unique(key), percent(min), percent(max), 5, "%", percent(now)) {
                        cfg.edit_document(|doc| doc.set("controls", key, LmbValue::Float(v as f64 / 100.0)));
                        event = Event::Save(format!("{label} : {v} %, enregistré"));
                    }
                });
            }
            line(ui, "Chercher", "Une action ou une touche.", |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("avancer, klaxon, molette…").desired_width(240.0));
            });
        });
        event
    }

    fn row(&mut self, ui: &mut egui::Ui, cfg: &mut LmbConfig, meta: &'static ControlMeta, entries: &HashMap<String, String>) -> Event {
        let mut event = Event::None;
        let slots = slots_of(entries, meta);
        ui.push_id(meta.key, |ui| {
            line(ui, french_label(meta), "", |ui| {
                // Right to left: the second key is laid out first.
                for slot in (0..BINDING_SLOTS).rev() {
                    if slot == 1 && single_slot(meta.key) {
                        ui.allocate_exact_size(SLOT, egui::Sense::hover());
                        continue;
                    }
                    let open = self.capture.as_ref().is_some_and(|c| c.meta.key == meta.key && c.slot == slot);
                    let (text, fill, color) = if open {
                        ("Appuie…".into(), theme::ACCENT, Color32::WHITE)
                    } else {
                        (key_label_fr(slots[slot]), theme::FIELD_SOLID, if slots[slot] == 0 { theme::MUTED } else { theme::TEXT })
                    };
                    let plate = egui::Button::new(RichText::new(text).size(13.5).family(theme::semibold()).color(color)).fill(fill).min_size(SLOT);
                    let response = ui
                        .add(plate)
                        .on_hover_text("Clic : changer. Clic droit : retirer. Pendant l'attente, Échap annule et Suppr retire.");
                    if response.clicked() {
                        self.capture = Some(Capture { meta, slot, listener: Listener::new(keys_down()) });
                        self.wheel = None;
                        ui.ctx().request_repaint();
                    } else if response.secondary_clicked() && slots[slot] != 0 {
                        clear(cfg, meta, slot);
                        event = Event::Save(format!("{} : touche retirée", french_label(meta)));
                    }
                }
            });
        });
        event
    }
}

const SLOT: egui::Vec2 = egui::vec2(138.0, 30.0);

fn matches(meta: &ControlMeta, entries: &HashMap<String, String>, needle: &str) -> bool {
    needle.is_empty()
        || french_label(meta).to_lowercase().contains(needle)
        || slots_of(entries, meta)
            .iter()
            .any(|&vk| vk != 0 && key_label_fr(vk).to_lowercase().contains(needle))
}

/// A label on the left, its control on the right.
fn line(ui: &mut egui::Ui, label: &str, about: &str, control: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(label).family(theme::semibold()));
            if !about.is_empty() {
                ui.label(RichText::new(about).size(12.5).color(theme::MUTED));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
    });
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(key: &str) -> &'static ControlMeta {
        all_controls().find(|m| m.key == key).unwrap()
    }

    fn saved(cfg: &LmbConfig) -> LmbConfig {
        let text = cfg.document().to_toml();
        LmbConfig::from_document(LmbDoc::parse_with_issues(&text).0)
    }

    #[test]
    fn every_action_keeps_its_new_key_through_the_file() {
        for preset in ["default", "vodka", "classic"] {
            for m in all_controls() {
                for vk in [b'K', 0x05, WHEEL_UP_VK, 0xDE, 0x12] {
                    let mut cfg = LmbConfig::default();
                    cfg.apply_controls_preset(preset);
                    let before = entries(&cfg);
                    let lost = rebind(&mut cfg, m, 0, vk);
                    let back = saved(&cfg);
                    let after = entries(&back);
                    assert_eq!(slots_of(&after, m)[0], vk, "{preset} {} {vk:#x}", m.key);
                    assert_eq!(preset_token(&back.controls.preset), "custom");
                    for other in all_controls().filter(|o| o.key != m.key) {
                        // Throttle and brake follow the walking keys until they get their own.
                        if matches!(other.key, "vehicle_throttle" | "vehicle_brake") {
                            continue;
                        }
                        let (was, is) = (slots_of(&before, other), slots_of(&after, other));
                        assert!(was == is || lost.contains(&french_label(other)), "{preset} {}: {} {was:?} -> {is:?}", m.key, other.key);
                    }
                }
            }
        }
    }

    #[test]
    fn the_presets_match_the_shared_table_and_an_alias_is_the_action() {
        for preset in ["vodka", "classic"] {
            for (key, _) in preset_table(preset) {
                assert!(all_controls().any(|m| m.key == *key), "{preset}: {key}");
            }
        }
        let mut cfg = LmbConfig::default();
        cfg.controls.preset = "custom".into();
        cfg.controls.bindings.insert("X".into(), "K".into());
        assert_eq!(slots_of(&entries(&cfg), meta("jump"))[0], b'K');
        rebind(&mut cfg, meta("jump"), 0, b'L');
        assert_eq!(slots_of(&entries(&saved(&cfg)), meta("jump"))[0], b'L');
        clear(&mut cfg, meta("jump"), 0);
        assert_eq!(slots_of(&entries(&saved(&cfg)), meta("jump")), [0, 0]);
    }

    #[test]
    fn the_copy_keeps_the_players_keys_when_a_preset_is_tried() {
        let mut cfg = LmbConfig::default();
        rebind(&mut cfg, meta("move_up"), 0, b'Z');
        cfg.edit_document(|doc| doc.set("controls", "ads_sensitivity", LmbValue::Float(0.65)));
        let copy = updated_copy(None, &cfg.document());
        cfg.apply_controls_preset("classic");
        cfg.edit_document(|doc| doc.set("controls", "ads_sensitivity", LmbValue::Float(0.8)));
        let copy = updated_copy(Some(&copy), &cfg.document());
        assert!(is_custom(&copy));

        let mut fresh = LmbConfig::default();
        restore(&mut fresh, &LmbDoc::parse_with_issues(&copy.to_toml()).0);
        let fresh = saved(&fresh);
        assert_eq!(slots_of(&entries(&fresh), meta("move_up"))[0], b'Z');
        assert_eq!(fresh.document().get("controls", "ads_sensitivity").and_then(LmbValue::scalar_text).as_deref(), Some("0.8"));
        // An install that never set anything writes nothing over the copy.
        assert_eq!(updated_copy(Some(&copy), &LmbDoc::new()), copy);
    }

    #[test]
    fn the_capture_follows_the_in_game_rules() {
        let held = |vks: &[u8]| {
            let mut down = [false; 256];
            for &vk in vks {
                down[usize::from(vk)] = true;
            }
            down
        };
        // The click that opened the capture does not answer it; the next one does.
        let mut l = Listener::new(held(&[0x01]));
        assert_eq!(l.hear(&held(&[0x01])), Heard::Nothing);
        assert_eq!(l.hear(&held(&[])), Heard::Nothing);
        assert_eq!(l.hear(&held(&[0x01])), Heard::Key(0x01));
        // A modifier counts on release, unless another one came with it.
        let mut l = Listener::new(held(&[]));
        assert_eq!(l.hear(&held(&[0x10, 0xA0])), Heard::Nothing);
        assert_eq!(l.hear(&held(&[])), Heard::Key(0x10));
        let mut l = Listener::new(held(&[]));
        assert_eq!(l.hear(&held(&[0x11, 0x12])), Heard::Nothing);
        assert_eq!(l.hear(&held(&[])), Heard::Nothing);
        for (vk, heard) in [(0x1B, Heard::Cancel), (0x2E, Heard::Clear), (0x79, Heard::Nothing), (0x05, Heard::Key(0x05)), (0x20, Heard::Key(0x20)), (0xDE, Heard::Key(0xDE))] {
            assert_eq!(Listener::new(held(&[])).hear(&held(&[vk])), heard, "{vk:#x}");
        }
    }
}
