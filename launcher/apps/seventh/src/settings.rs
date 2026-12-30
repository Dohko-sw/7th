//! The Réglages screen: the shared registry's settings, navigated by the
//! groups of `settings_text.rs` and drawn with the launcher's own controls
//! (`widgets.rs`): a switch for a yes or no, pills for a few choices, a
//! stepped slider for a list of values, a menu for long lists. Every row
//! has a French title and one line of help. Writes go through the document
//! the way the old launcher wrote them: the textual value, normalized on
//! disk by the shared migration.
use crate::settings_text::{GROUPS, Group, RETIRED, choice_label, text};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Sense, Stroke};
use egui_phosphor::regular as ph;
use larp_launcher::native_beside;
use larp_settings::lmb_config::LmbConfig;
use larp_settings_core::{
    registry::{Kind, REGISTRY, SettingDef, SettingId, Tier, When},
    toml::{LmbDoc, LmbValue, parse_tolerant_bool},
};

/// Settings the new launcher handles elsewhere or that the fork retired.
fn hidden(def: &SettingDef) -> bool {
    matches!(
        def.id,
        SettingId::GraphicsPreset | SettingId::CheckUpdates | SettingId::UpdateChannel
    ) || RETIRED.contains(&def.id)
        || def.tier == Tier::RawBlock
}

fn def_of(id: SettingId) -> Option<&'static SettingDef> {
    REGISTRY.iter().find(|d| d.id == id && !hidden(d))
}

/// The settings of one group, in the group's order.
pub fn of_group(group: &Group) -> Vec<&'static SettingDef> {
    group.ids.iter().filter_map(|&id| def_of(id)).collect()
}

/// Settings of the registry that no group names: shown last, so nothing
/// can go missing when the registry grows.
pub fn orphans() -> Vec<&'static SettingDef> {
    REGISTRY
        .iter()
        .filter(|d| !hidden(d))
        .filter(|d| !GROUPS.iter().any(|g| g.ids.contains(&d.id)))
        .collect()
}

/// Settings whose French title, key or section contains `filter`.
pub fn matching(filter: &str) -> Vec<&'static SettingDef> {
    let needle = filter.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    REGISTRY
        .iter()
        .filter(|d| !hidden(d))
        .filter(|d| {
            let (title, blurb) = text(d.id);
            title.to_lowercase().contains(&needle)
                || blurb.to_lowercase().contains(&needle)
                || d.label.to_ascii_lowercase().contains(&needle)
                || d.key.contains(&needle)
                || d.section.contains(&needle)
        })
        .collect()
}

pub fn current(doc: &LmbDoc, def: &SettingDef) -> String {
    doc.get(def.section, def.key)
        .and_then(|v| match v {
            LmbValue::Array(items) => Some(
                items
                    .iter()
                    .filter_map(LmbValue::scalar_text)
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
            other => other.scalar_text(),
        })
        .unwrap_or_else(|| def.default.to_string())
}

pub fn write(cfg: &mut LmbConfig, def: &SettingDef, raw: &str) {
    if !def.accepts(raw) {
        return;
    }
    if def.id == SettingId::ControlPreset && raw != "custom" {
        cfg.apply_controls_preset(raw);
    }
    cfg.edit_document(|doc| {
        doc.set(def.section, def.key, LmbValue::from(raw));
    });
}

/// A number the file stores, written the French way for the eye.
fn number_label(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v}").replace('.', ",")
    }
}

pub struct View {
    pub group: usize,
    pub filter: String,
    dlss5: crate::dlss5::View,
    text_edits: std::collections::BTreeMap<SettingId, String>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            group: 0,
            filter: String::new(),
            dlss5: Default::default(),
            text_edits: Default::default(),
        }
    }
}

const NAV_WIDTH: f32 = 236.0;
const CONTROL_WIDTH: f32 = 300.0;

impl View {
    /// Returns true when the configuration changed.
    pub fn ui(&mut self, ui: &mut egui::Ui, root: &std::path::Path, cfg: &mut LmbConfig, doc: &LmbDoc) -> bool {
        let mut changed = false;
        if !self.filter.trim().is_empty() {
            return self.search_results(ui, root, cfg, doc);
        }
        let groups_len = GROUPS.len() + usize::from(!orphans().is_empty());
        self.group = self.group.min(groups_len.saturating_sub(1));
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(NAV_WIDTH, ui.available_height()),
                Layout::top_down(Align::Min),
                |ui| self.nav(ui),
            );
            ui.add_space(6.0);
            ui.vertical(|ui| {
                let (name, blurb, icon, defs) = self.selected();
                egui::ScrollArea::vertical()
                    .id_salt(("settings-scroll", self.group))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        theme::card().show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(theme::icon(icon, 24.0, theme::ACCENT));
                                ui.label(
                                    egui::RichText::new(name).size(21.0).family(theme::bold()),
                                );
                            });
                            theme::muted(ui, blurb);
                            ui.add_space(10.0);
                            let engine = self.group == ENGINE_GROUP && native_beside::offered(root);
                            if engine && let Some(on) = engine_row(ui, native_beside::wanted(doc) && !native_beside::refused(root)) {
                                cfg.edit_document(|doc| {
                                    if on {
                                        doc.remove("launcher", native_beside::KEY);
                                    } else {
                                        doc.set("launcher", native_beside::KEY, "off");
                                    }
                                });
                                if on {
                                    native_beside::retry(root);
                                }
                                changed = true;
                            }
                            for (i, def) in defs.iter().enumerate() {
                                if i > 0 || engine {
                                    rule(ui);
                                }
                                let value = current(doc, def);
                                if let Some(raw) = self.row(ui, def, &value) {
                                    write(cfg, def, &raw);
                                    changed = true;
                                }
                                self.under(ui, root, doc, def, &value);
                            }
                        });
                    });
            });
        });
        changed
    }

    fn selected(
        &self,
    ) -> (
        &'static str,
        &'static str,
        &'static str,
        Vec<&'static SettingDef>,
    ) {
        match GROUPS.get(self.group) {
            Some(g) => (g.name, g.blurb, g.icon, of_group(g)),
            None => (
                "Autres",
                "Réglages que le launcher ne classe pas encore.",
                ph::DOTS_THREE_CIRCLE,
                orphans(),
            ),
        }
    }

    /// The group list on the left: icon, name, count, the picked one filled
    /// with the accent.
    fn nav(&mut self, ui: &mut egui::Ui) {
        theme::card()
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_min_width(NAV_WIDTH - 16.0);
                let extra = orphans();
                let mut entries: Vec<(&str, &str, usize)> = GROUPS
                    .iter()
                    .map(|g| (g.icon, g.name, of_group(g).len()))
                    .collect();
                if !extra.is_empty() {
                    entries.push((ph::DOTS_THREE_CIRCLE, "Autres", extra.len()));
                }
                for (i, (icon, name, count)) in entries.into_iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 40.0),
                        Sense::click(),
                    );
                    let selected = i == self.group;
                    let p = ui.painter();
                    if selected {
                        p.rect_filled(rect, CornerRadius::same(10), theme::ACCENT);
                    } else if response.hovered() {
                        p.rect_filled(rect, CornerRadius::same(10), Color32::from_white_alpha(12));
                    }
                    let fg = if selected {
                        Color32::WHITE
                    } else {
                        theme::TEXT
                    };
                    p.text(
                        egui::pos2(rect.left() + 22.0, rect.center().y),
                        egui::Align2::CENTER_CENTER,
                        icon,
                        egui::FontId::new(19.0, egui::FontFamily::Proportional),
                        if selected {
                            Color32::WHITE
                        } else {
                            theme::ACCENT
                        },
                    );
                    p.text(
                        egui::pos2(rect.left() + 42.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        name,
                        egui::FontId::new(
                            14.5,
                            if selected {
                                theme::semibold()
                            } else {
                                egui::FontFamily::Proportional
                            },
                        ),
                        fg,
                    );
                    p.text(
                        egui::pos2(rect.right() - 12.0, rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        count.to_string(),
                        egui::FontId::new(12.0, egui::FontFamily::Proportional),
                        if selected {
                            Color32::from_white_alpha(200)
                        } else {
                            theme::MUTED
                        },
                    );
                    if response.clicked() {
                        self.group = i;
                    }
                    ui.add_space(2.0);
                }
            });
    }

    /// The rows that match the top bar's search, each under its group.
    fn search_results(&mut self, ui: &mut egui::Ui, root: &std::path::Path, cfg: &mut LmbConfig, doc: &LmbDoc) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label(theme::icon(ph::MAGNIFYING_GLASS, 18.0, theme::MUTED));
            theme::muted(
                ui,
                &format!("Réglages contenant « {} »", self.filter.trim()),
            );
            if ui.small_button("Effacer").clicked() {
                self.filter.clear();
            }
        });
        ui.add_space(6.0);
        let hits = matching(&self.filter);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    if hits.is_empty() {
                        theme::muted(ui, "Aucun réglage ne correspond.");
                    }
                    for (i, def) in hits.iter().enumerate() {
                        if i > 0 {
                            rule(ui);
                        }
                        let value = current(doc, def);
                        if let Some(raw) = self.row(ui, def, &value) {
                            write(cfg, def, &raw);
                            changed = true;
                        }
                        self.under(ui, root, doc, def, &value);
                    }
                });
            });
        changed
    }

    /// What a setting needs besides its control: the file of DLSS 5.
    fn under(&mut self, ui: &mut egui::Ui, root: &std::path::Path, doc: &LmbDoc, def: &SettingDef, value: &str) {
        if def.id == SettingId::DlssNr {
            let on = parse_tolerant_bool(value).unwrap_or(false);
            let dlss = def_of(SettingId::Upscaler).is_none_or(|d| current(doc, d).starts_with("dlss"));
            let auto = def_of(SettingId::DlssNrBuild).is_none_or(|d| current(doc, d).eq_ignore_ascii_case("auto"));
            self.dlss5.ui(ui, root, on, dlss, auto);
        }
    }

    /// One setting: title and help on the left, the control on the right.
    /// `Some(raw)` when the user changed it.
    fn row(&mut self, ui: &mut egui::Ui, def: &'static SettingDef, value: &str) -> Option<String> {
        let (title, blurb) = text(def.id);
        let mut out = None;
        ui.horizontal(|ui| {
            let text_width = (ui.available_width() - CONTROL_WIDTH).max(160.0);
            ui.allocate_ui_with_layout(
                egui::vec2(text_width, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_max_width(text_width);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(title)
                                .size(15.0)
                                .family(theme::semibold()),
                        );
                        if def.when == When::Restart {
                            tag(ui, "redémarrage");
                        }
                    });
                    ui.label(egui::RichText::new(blurb).size(12.5).color(theme::MUTED));
                },
            )
            .response
            .on_hover_text(format!("{}.{}", def.section, def.key));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                out = self.control(ui, def, value);
            });
        });
        out
    }

    /// A small pill after a title: this setting needs a restart of the game.
    fn control(
        &mut self,
        ui: &mut egui::Ui,
        def: &'static SettingDef,
        value: &str,
    ) -> Option<String> {
        let id = ui.scope_id().with(("setting", def.section, def.key));
        match def.kind {
            Kind::Bool => {
                let on = parse_tolerant_bool(value).unwrap_or(false);
                widgets::switch(ui, id, on).map(|on| if on { "on" } else { "off" }.to_string())
            }
            Kind::Enum(choices) => {
                let options: Vec<(&str, String)> = choices
                    .iter()
                    .map(|c| (c.text, choice_label(c.text)))
                    .collect();
                let picked = choices
                    .iter()
                    .find(|c| c.text.eq_ignore_ascii_case(value))
                    .map_or(value, |c| c.text);
                let short = options.len() <= 4
                    && options
                        .iter()
                        .map(|(_, l)| l.chars().count())
                        .sum::<usize>()
                        <= 44;
                if short {
                    widgets::segmented(ui, &options, picked)
                } else {
                    widgets::menu(ui, id, &options, picked)
                }
            }
            Kind::IntRange {
                min,
                max,
                step,
                unit,
            } => {
                let v = value.trim().parse::<i64>().unwrap_or(0);
                let wide = (max - min) / step.max(1) > 600;
                if wide {
                    widgets::number(ui, min, max, unit, v).map(|v| v.to_string())
                } else {
                    widgets::range(ui, id, min, max, step, unit, v).map(|v| v.to_string())
                }
            }
            Kind::FloatStep { values } => {
                let labels: Vec<String> = values.iter().map(|&v| number_label(v)).collect();
                let now = value.trim().parse::<f64>().ok();
                let index = values
                    .iter()
                    .position(|&v| Some(v) == now)
                    .unwrap_or_else(|| {
                        now.map_or(0, |n| {
                            values
                                .iter()
                                .enumerate()
                                .min_by(|a, b| (a.1 - n).abs().total_cmp(&(b.1 - n).abs()))
                                .map_or(0, |(i, _)| i)
                        })
                    });
                widgets::stepped(ui, id, &labels, index).map(|i| values[i].to_string())
            }
            Kind::Text => {
                let edit = self
                    .text_edits
                    .entry(def.id)
                    .or_insert_with(|| value.to_string());
                let response = ui.add(egui::TextEdit::singleline(edit).desired_width(220.0));
                if response.lost_focus()
                    || ui.input(|i| i.key_pressed(egui::Key::Enter)) && response.has_focus()
                {
                    let raw = edit.trim().to_string();
                    self.text_edits.remove(&def.id);
                    return (raw != value).then_some(raw);
                }
                if !response.has_focus() && edit.as_str() != value {
                    *edit = value.to_string();
                }
                None
            }
        }
    }
}

/// The group that has the engine's switch, "Démarrage et labo".
const ENGINE_GROUP: usize = GROUPS.len() - 1;

/// The new engine's switch: `Some` when the player turned it.
fn engine_row(ui: &mut egui::Ui, on: bool) -> Option<bool> {
    let mut out = None;
    ui.horizontal(|ui| {
        let width = (ui.available_width() - CONTROL_WIDTH).max(160.0);
        ui.allocate_ui_with_layout(egui::vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_max_width(width);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Nouveau moteur").size(15.0).family(theme::semibold()));
                tag(ui, "redémarrage");
            });
            let blurb = "Fabriqué à partir de ton jeu au premier lancement. Coupe-le pour revenir à l'ancien moteur.";
            ui.label(egui::RichText::new(blurb).size(12.5).color(theme::MUTED));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            out = widgets::switch(ui, egui::Id::new("native-engine"), on);
        });
    });
    out
}

fn rule(ui: &mut egui::Ui) {
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, Color32::from_white_alpha(18)),
    );
    ui.add_space(6.0);
}

fn tag(ui: &mut egui::Ui, label: &str) {
    let font = egui::FontId::new(10.5, theme::semibold());
    let w = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE)
        .size()
        .x
        + 14.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 18.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(9), theme::ACCENT_DIM);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        Color32::WHITE,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_group_shows_settings_and_none_is_left_out() {
        for g in GROUPS {
            assert!(!of_group(g).is_empty(), "{}", g.name);
        }
        assert!(
            orphans().is_empty(),
            "unplaced settings: {:?}",
            orphans().iter().map(|d| d.id).collect::<Vec<_>>()
        );
        let hits = matching("hdr");
        assert!(hits.iter().any(|d| d.section == "display"));
        assert!(
            matching("mise")
                .iter()
                .all(|d| d.id != SettingId::CheckUpdates)
        );
    }

    #[test]
    fn the_retired_style_rows_are_shown_nowhere() {
        assert_eq!(
            RETIRED,
            [SettingId::OverlayStyle, SettingId::PerfOverlayStyle]
        );
        for &id in RETIRED {
            let def = REGISTRY.iter().find(|d| d.id == id).unwrap();
            assert!(GROUPS.iter().all(|g| !g.ids.contains(&id)), "{id:?}");
            assert!(orphans().iter().all(|d| d.id != id), "{id:?}");
            assert!(matching(def.key).iter().all(|d| d.id != id), "{id:?}");
        }
        assert!(
            matching("perf_overlay")
                .iter()
                .any(|d| d.id == SettingId::PerfOverlay)
        );
    }

    #[test]
    fn a_written_value_reads_back_and_a_rejected_one_is_ignored() {
        let mut cfg = LmbConfig::default();
        let vsync = REGISTRY.iter().find(|d| d.id == SettingId::Vsync).unwrap();
        write(&mut cfg, vsync, "on");
        assert_eq!(current(&cfg.document(), vsync), "true");
        let fps = REGISTRY
            .iter()
            .find(|d| d.id == SettingId::FrameRate)
            .unwrap();
        write(&mut cfg, fps, "5000");
        assert_eq!(current(&cfg.document(), fps), "0");
        write(&mut cfg, fps, "120");
        assert_eq!(current(&cfg.document(), fps), "120");
    }

    #[test]
    fn numbers_read_the_french_way() {
        assert_eq!(number_label(1.0), "1");
        assert_eq!(number_label(0.5), "0,5");
        assert_eq!(number_label(1.25), "1,25");
    }
}
