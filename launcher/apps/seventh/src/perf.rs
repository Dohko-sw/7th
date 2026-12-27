//! The Performance screen: the fork's CPU and VRAM knobs as `[overrides]`
//! entries of `lmb.toml`, each with its engine default and a "défaut" state
//! that removes the key. See `docs/dohko-changes.md`.
use crate::theme;
use egui_phosphor::regular as ph;
use eframe::egui;
use larp_settings::lmb_config::LmbConfig;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KnobKind {
    /// `1`/`0` in the file; the engine also reads `on`/`off`.
    Switch,
    Int {
        min: i64,
        max: i64,
        step: i64,
        unit: &'static str,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Cpu,
    Vram,
    /// Rendering switches of the 0.9.0 base worth an A/B in game.
    Image,
}

#[derive(Clone, Copy, Debug)]
pub struct Knob {
    pub var: &'static str,
    pub title: &'static str,
    pub help: &'static str,
    pub default: &'static str,
    pub kind: KnobKind,
    pub group: Group,
}

const fn int(min: i64, max: i64, step: i64, unit: &'static str) -> KnobKind {
    KnobKind::Int {
        min,
        max,
        step,
        unit,
    }
}

pub const KNOBS: &[Knob] = &[
    Knob {
        var: "LARP_OPT_FENCE_WAIT",
        title: "Détour de l'attente fence du jeu",
        help: "Remplace l'attente active du jeu sur sa fence par un court spin puis une vraie attente. Actif par défaut dans ce fork; désactiver donne la référence d'avant.",
        default: "activé",
        kind: KnobKind::Switch,
        group: Group::Cpu,
    },
    Knob {
        var: "LARP_SUBRENDER_WORKERS",
        title: "Threads de traduction des listes différées",
        help: "Nombre de workers qui traduisent les listes de commandes. Par défaut selon la topologie du CPU (8 sur cette machine). Essayer 6.",
        default: "auto",
        kind: int(1, 16, 1, "threads"),
        group: Group::Cpu,
    },
    Knob {
        var: "LARP_IN_PLAY_WORKERS",
        title: "Workers de pipelines une fois en jeu",
        help: "Combien de threads compilent encore des pipelines après le préchauffage. 0 = tous.",
        default: "2",
        kind: int(0, 8, 1, "threads"),
        group: Group::Cpu,
    },
    Knob {
        var: "LARP_TTAS_SPIN_CAP",
        title: "Spin du verrou de jobs du jeu",
        help: "Itérations de spin avant l'attente dans le verrou de jobs. Plus court cède le CPU plus tôt.",
        default: "1024 (512 sur Intel)",
        kind: int(16, 4096, 16, "itérations"),
        group: Group::Cpu,
    },
    Knob {
        var: "LARP_FRAME_SPIN_US",
        title: "Queue de spin du limiteur de FPS",
        help: "Avance du réveil du timer avant l'échéance, le reste étant spinné. Non fixé, chaque thread la mesure (150 à 1200 µs).",
        default: "mesuré",
        kind: int(0, 3000, 50, "µs"),
        group: Group::Cpu,
    },
    Knob {
        var: "LARP_FG_SPIN_US",
        title: "Spin avant chaque image générée",
        help: "Marge spinnée par le pacer de génération d'images avant la présentation.",
        default: "750",
        kind: int(0, 3000, 50, "µs"),
        group: Group::Cpu,
    },
    Knob {
        var: "LARP_SDL_TICK_MS",
        title: "Période du thread SDL (manettes)",
        help: "Le hub lit toutes les 2 ms; 1 ms ne sert qu'à la latence minimale.",
        default: "2",
        kind: int(1, 8, 1, "ms"),
        group: Group::Cpu,
    },
    Knob {
        var: "LARP_CPU_TELEMETRY",
        title: "Recensement CPU par minute dans les logs",
        help: "Écrit cpu_minute_summary chaque minute: cœurs occupés et threads les plus actifs. Sert à l'onglet Logs.",
        default: "activé",
        kind: KnobKind::Switch,
        group: Group::Cpu,
    },
    Knob {
        var: "LARP_SPARE_UNDER_TARGET",
        title: "Plafond des tas vides sous la cible",
        help: "Borne l'espace libre que la couche garde en réserve tant que la carte est sous sa cible (94 % du budget). Le correctif principal de la croissance VRAM.",
        default: "activé",
        kind: KnobKind::Switch,
        group: Group::Vram,
    },
    Knob {
        var: "LARP_SPARE_HOLD_S",
        title: "Refroidissement avant de rendre un tas vide",
        help: "Un tas doit être vide depuis ce temps avant d'être rendu. 0 rend aussitôt.",
        default: "20",
        kind: int(0, 3600, 5, "s"),
        group: Group::Vram,
    },
    Knob {
        var: "LARP_SPARE_UNDER_TARGET_MB",
        title: "Plafond d'espace libre retenu",
        help: "Espace libre maximal gardé en tas de textures sous la cible. Par défaut un trente-deuxième du budget, entre 256 et 512 Mio.",
        default: "≈475 sur 16 Go",
        kind: int(64, 2048, 32, "Mio"),
        group: Group::Vram,
    },
    Knob {
        var: "LARP_MID_TIER_COMPACT",
        title: "Compaction des tas de textures",
        help: "Déjà active par défaut pour les cartes de 12 à 16 Gio. Désactiver pour comparer.",
        default: "activé",
        kind: KnobKind::Switch,
        group: Group::Vram,
    },
    Knob {
        var: "LARP_GI_STEADY",
        title: "Résolveur GI stable (corrigé 7th)",
        help: "Le résolveur d'éclairage indirect de la 0.9.0, avec le correctif 7th contre la traînée sombre derrière les véhicules. Désactiver rend le résolveur du jeu (plus de grain dans l'ombre et sur le feuillage).",
        default: "activé",
        kind: KnobKind::Switch,
        group: Group::Image,
    },
    Knob {
        var: "LARP_RR_REFLECTION_CUT",
        title: "Reflets bruts des surfaces opaques vers RR",
        help: "Ray Reconstruction reçoit les reflets bruts des surfaces opaques (routes mouillées comprises) au lieu de ceux débruités par le jeu. À comparer sous la pluie : grain en mouvement signalé sur les routes mouillées.",
        default: "activé",
        kind: KnobKind::Switch,
        group: Group::Image,
    },
    Knob {
        var: "LARP_RR_WATER_CUT",
        title: "Reflets bruts de l'eau vers RR",
        help: "Même chose pour l'eau (mer, flaques d'eau profonde). Désactiver rend les reflets d'eau débruités par le jeu.",
        default: "activé",
        kind: KnobKind::Switch,
        group: Group::Image,
    },
    Knob {
        var: "LARP_RR_GLASS_CUT",
        title: "Reflets bruts du verre vers RR",
        help: "Même chose pour les vitres et vitrines.",
        default: "activé",
        kind: KnobKind::Switch,
        group: Group::Image,
    },
];

pub fn knob(var: &str) -> Option<&'static Knob> {
    KNOBS.iter().find(|k| k.var == var)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchState {
    Default,
    On,
    Off,
}

pub fn switch_state(value: Option<&str>) -> SwitchState {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") => SwitchState::Default,
        Some("0" | "off" | "false" | "no") => SwitchState::Off,
        Some(_) => SwitchState::On,
    }
}

pub fn set_override(cfg: &mut LmbConfig, var: &str, value: Option<&str>) {
    cfg.edit_document(|doc| match value {
        Some(v) => doc.set("overrides", var, v),
        None => {
            doc.remove("overrides", var);
        }
    });
}

/// The overrides that are not one of the knobs above: the engine's other
/// environment variables the user typed by hand.
pub fn extras(cfg: &LmbConfig) -> Vec<(String, String)> {
    cfg.overrides
        .iter()
        .filter(|(k, _)| knob(k).is_none())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

#[derive(Default)]
pub struct View {
    new_key: String,
    new_value: String,
}

impl View {
    /// Returns true when the configuration changed.
    pub fn ui(&mut self, ui: &mut egui::Ui, cfg: &mut LmbConfig) -> bool {
        let mut changed = false;
        theme::header(
            ui,
            ph::GAUGE,
            "Performance",
            "Réglages CPU et VRAM du fork, écrits dans [overrides] de lmb.toml. « Défaut » enlève la clé et laisse le moteur décider. Un seul changement à la fois, dix minutes de jeu, puis l'onglet Logs.",
        );
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (group, name, icon) in [
                    (Group::Cpu, "CPU", ph::CPU),
                    (Group::Vram, "VRAM", ph::GRAPHICS_CARD),
                    (Group::Image, "Image", ph::IMAGE),
                ] {
                    theme::card().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(theme::icon(icon, 22.0, theme::ACCENT));
                            theme::section(ui, name);
                        });
                        ui.add_space(4.0);
                        for k in KNOBS.iter().filter(|k| k.group == group) {
                            changed |= knob_row(ui, cfg, k);
                        }
                    });
                    ui.add_space(8.0);
                }
                theme::card().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(theme::icon(ph::TERMINAL_WINDOW, 22.0, theme::ACCENT));
                        theme::section(ui, "Autres variables");
                    });
                    theme::muted(ui, "Toute variable LARP_* du moteur, passée telle quelle dans l'environnement du jeu.");
                    let mut remove = None;
                    for (k, v) in extras(cfg) {
                        ui.horizontal(|ui| {
                            ui.monospace(&k);
                            ui.monospace("=");
                            ui.monospace(&v);
                            if ui.small_button("Retirer").clicked() {
                                remove = Some(k.clone());
                            }
                        });
                    }
                    if let Some(k) = remove {
                        set_override(cfg, &k, None);
                        changed = true;
                    }
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_key)
                                .hint_text("LARP_…")
                                .desired_width(260.0),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_value)
                                .hint_text("valeur")
                                .desired_width(160.0),
                        );
                        let key = self.new_key.trim().to_ascii_uppercase();
                        let ok = key.starts_with("LARP_") && !self.new_value.trim().is_empty();
                        if ui.add_enabled(ok, egui::Button::new("Ajouter")).clicked() {
                            set_override(cfg, &key, Some(self.new_value.trim()));
                            self.new_key.clear();
                            self.new_value.clear();
                            changed = true;
                        }
                    });
                });
            });
        changed
    }
}

fn knob_row(ui: &mut egui::Ui, cfg: &mut LmbConfig, k: &Knob) -> bool {
    let current = cfg.overrides.get(k.var).cloned();
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width() - 360.0);
            ui.label(egui::RichText::new(k.title).strong());
            theme::muted(ui, k.help);
            theme::muted(ui, &format!("{} · défaut: {}", k.var, k.default));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match k.kind {
            KnobKind::Switch => {
                let mut state = switch_state(current.as_deref());
                let before = state;
                ui.selectable_value(&mut state, SwitchState::Off, "Désactivé");
                ui.selectable_value(&mut state, SwitchState::On, "Activé");
                ui.selectable_value(&mut state, SwitchState::Default, "Défaut");
                if state != before {
                    let value = match state {
                        SwitchState::Default => None,
                        SwitchState::On => Some("1"),
                        SwitchState::Off => Some("0"),
                    };
                    set_override(cfg, k.var, value);
                    changed = true;
                }
            }
            KnobKind::Int {
                min,
                max,
                step,
                unit,
            } => {
                let forced = current.as_deref().and_then(|v| v.trim().parse::<i64>().ok());
                let mut on = forced.is_some();
                if ui.checkbox(&mut on, "Forcer").changed() {
                    if on {
                        let start = forced.unwrap_or(min.max((min + max) / 2 / step * step));
                        set_override(cfg, k.var, Some(&start.to_string()));
                    } else {
                        set_override(cfg, k.var, None);
                    }
                    changed = true;
                }
                if let Some(v) = forced {
                    let mut value = v.clamp(min, max);
                    let slider = egui::Slider::new(&mut value, min..=max)
                        .step_by(step as f64)
                        .suffix(format!(" {unit}"));
                    if ui.add(slider).changed() {
                        set_override(cfg, k.var, Some(&value.to_string()));
                        changed = true;
                    }
                } else {
                    theme::muted(ui, "(défaut du moteur)");
                }
            }
        });
    });
    ui.separator();
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knob_names_are_unique_and_switch_states_read_the_engine_spellings() {
        let mut names: Vec<_> = KNOBS.iter().map(|k| k.var).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), KNOBS.len());
        assert_eq!(switch_state(None), SwitchState::Default);
        assert_eq!(switch_state(Some("off")), SwitchState::Off);
        assert_eq!(switch_state(Some("0")), SwitchState::Off);
        assert_eq!(switch_state(Some("1")), SwitchState::On);
        assert_eq!(switch_state(Some("yes")), SwitchState::On);
    }

    #[test]
    fn overrides_round_trip_through_the_document() {
        let mut cfg = LmbConfig::default();
        set_override(&mut cfg, "LARP_SPARE_HOLD_S", Some("45"));
        set_override(&mut cfg, "LARP_SOMETHING", Some("x"));
        assert_eq!(cfg.overrides.get("LARP_SPARE_HOLD_S").map(String::as_str), Some("45"));
        assert_eq!(extras(&cfg), vec![("LARP_SOMETHING".to_string(), "x".to_string())]);
        let text = cfg.document().to_toml();
        assert!(text.contains("[overrides]"), "{text}");
        assert!(text.contains("LARP_SPARE_HOLD_S"), "{text}");
        set_override(&mut cfg, "LARP_SPARE_HOLD_S", None);
        assert!(!cfg.overrides.contains_key("LARP_SPARE_HOLD_S"));
    }
}
