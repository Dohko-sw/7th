//! The Accueil screen: the title, the preset to play with, a few quick
//! settings, and the two Play buttons (story, and online through the "En
//! ligne" screen).
use crate::{
    app::{App, Tab},
    play, settings, theme,
};
use eframe::egui::{self, Color32, CornerRadius, Stroke};
use egui_phosphor::regular as ph;
use larp_launcher::preset_library;
use larp_settings_core::{
    presets,
    registry::{Kind, REGISTRY, SettingDef, SettingId},
};
use std::time::SystemTime;

/// The settings shown as quick combos under the preset row.
const QUICK: &[(SettingId, &str)] = &[
    (SettingId::Upscaler, "Upscaler"),
    (SettingId::UpscalerMode, "Qualité d'upscaling"),
    (SettingId::FgMultiplier, "Génération d'images"),
    (SettingId::RtUltra, "Ray tracing"),
];

fn def(id: SettingId) -> Option<&'static SettingDef> {
    REGISTRY.iter().find(|d| d.id == id)
}

impl App {
    pub fn home_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(8.0);
                self.title_block(ui);
                ui.add_space(18.0);
                if let Some(play::Outcome::Crash(d)) = self.outcome.clone() {
                    self.crash_card(ui, ctx, &d);
                    ui.add_space(14.0);
                }
                self.notes_card(ui);
                self.preset_card(ui);
                ui.add_space(14.0);
                self.quick_card(ui);
                ui.add_space(22.0);
                self.play_block(ui, ctx);
                ui.add_space(12.0);
            });
    }

    fn title_block(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(&self.game_title)
                .size(40.0)
                .family(theme::bold())
                .color(Color32::WHITE),
        );
        let engine = match &self.engine {
            None => "Vérification du moteur…".to_string(),
            Some(Ok(e)) => format!("7th.exe {} · {}", crate::update::shown(&e.version), e.cpu_variant),
            Some(Err(_)) => "Moteur non vérifié".to_string(),
        };
        let console = self
            .cfg
            .meta
            .console
            .replace("series-", "Series ")
            .to_uppercase();
        let hw = self
            .hw
            .as_ref()
            .map(|h| {
                let vram = h.dedicated_mib.map_or(String::new(), |m| {
                    format!(" · {} Gio", (m as f32 / 1024.0).round() as u32)
                });
                format!("{}{vram}", h.gpu.as_deref().unwrap_or("GPU inconnu"))
            })
            .unwrap_or_else(|| "Détection du matériel…".to_string());
        theme::muted(ui, &format!("{engine}   ·   profil {console}   ·   {hw}"));
    }

    fn preset_card(&mut self, ui: &mut egui::Ui) {
        let active = presets::detect_active_preset(&self.doc, &self.presets).to_string();
        let mut apply = None;
        let advised = self.advised_preset();
        let vram = self.hw.as_ref().and_then(|h| h.dedicated_mib);
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(theme::icon(ph::SQUARES_FOUR, 22.0, theme::ACCENT));
                theme::section(ui, "Preset graphique");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if active == "Custom" {
                        theme::muted(
                            ui,
                            "Réglages personnalisés : choisir un preset les remplace.",
                        );
                    }
                });
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                for preset in &self.presets {
                    let selected = preset.name == active;
                    let label = egui::RichText::new(if advised == Some(preset.name.as_str()) {
                        format!("{}  {}", ph::STAR, preset_library::display_name(&preset.name))
                    } else {
                        preset_library::display_name(&preset.name).to_owned()
                    })
                        .size(15.0)
                        .family(theme::semibold())
                        .color(if selected {
                            Color32::WHITE
                        } else {
                            theme::TEXT
                        });
                    let button = egui::Button::new(label)
                        .fill(if selected {
                            theme::ACCENT
                        } else {
                            theme::FIELD
                        })
                        .stroke(if selected {
                            Stroke::NONE
                        } else {
                            Stroke::new(1.0, theme::CARD_EDGE)
                        })
                        .corner_radius(CornerRadius::same(12))
                        .min_size(egui::vec2(130.0, 44.0));
                    if ui.add(button).clicked() && !selected {
                        apply = Some(preset.name.clone());
                    }
                }
            });
            if advised.is_some() {
                ui.add_space(6.0);
                if crate::advice::too_heavy(&active, vram) {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} Ce preset demande plus de mémoire vidéo que ta carte n'en a : risque de saccades et de plantage.",
                            ph::WARNING
                        ))
                        .color(theme::WARN),
                    );
                } else {
                    theme::muted(ui, &format!("{}  Conseillé pour la mémoire de ta carte graphique.", ph::STAR));
                }
            }
        });
        if let Some(name) = apply
            && self.apply_preset(&name)
        {
            self.say(
                format!("Preset {} appliqué", preset_library::display_name(&name)),
                false,
            );
        }
    }

    fn quick_card(&mut self, ui: &mut egui::Ui) {
        let mut changed: Option<(&'static SettingDef, String)> = None;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(theme::icon(ph::SLIDERS_HORIZONTAL, 22.0, theme::ACCENT));
                theme::section(ui, "Réglages rapides");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Tous les réglages").family(theme::semibold()),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        self.tab = Tab::Settings;
                    }
                });
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(18.0, 10.0);
                for (id, title) in QUICK {
                    let Some(d) = def(*id) else { continue };
                    let Kind::Enum(choices) = d.kind else {
                        continue;
                    };
                    let value = settings::current(&self.doc, d);
                    let mut picked = choices
                        .iter()
                        .find(|c| c.text.eq_ignore_ascii_case(&value))
                        .map_or(value.clone(), |c| c.text.to_string());
                    let before = picked.clone();
                    ui.vertical(|ui| {
                        theme::muted(ui, title);
                        egui::ComboBox::from_id_salt(("quick", *id as u16))
                            .selected_text(
                                egui::RichText::new(picked.as_str()).family(theme::semibold()),
                            )
                            .width(190.0)
                            .show_ui(ui, |ui| {
                                for c in choices {
                                    ui.selectable_value(&mut picked, c.text.to_string(), c.text);
                                }
                            });
                    });
                    if picked != before {
                        changed = Some((d, picked));
                    }
                }
            });
        });
        if let Some((d, raw)) = changed {
            settings::write(&mut self.cfg, d, &raw);
            self.touched();
        }
    }

    fn play_block(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if let Some(l) = &self.launch {
            let phase = l.phase();
            let fraction = l.fraction();
            let counter = l
                .progress
                .as_ref()
                .map(|p| format!("{} / {}", p.done, p.total))
                .unwrap_or_default();
            let message = l
                .progress
                .as_ref()
                .map(|p| p.message.clone())
                .unwrap_or_default();
            let mut stop = false;
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(
                        egui::RichText::new(phase)
                            .size(17.0)
                            .family(theme::semibold())
                            .color(Color32::WHITE),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(format!("{} Arrêter", ph::STOP))
                                    .corner_radius(CornerRadius::same(10)),
                            )
                            .clicked()
                        {
                            stop = true;
                        }
                    });
                });
                if let Some(f) = fraction {
                    ui.add(egui::ProgressBar::new(f).text(counter).fill(theme::ACCENT));
                } else if !message.is_empty() {
                    theme::muted(ui, &message);
                }
            });
            if stop
                && let Some(l) = &mut self.launch
                && let Err(e) = l.cancel()
            {
                self.say(format!("{e:#}"), true);
            }
            return;
        }

        if self.game_exe.is_none() {
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(theme::icon(ph::WARNING, 22.0, theme::WARN));
                    ui.label(
                        egui::RichText::new("Dossier du jeu introuvable").family(theme::semibold()),
                    );
                });
                theme::muted(
                    ui,
                    "Indique le dossier qui contient l'exécutable du jeu pour pouvoir le lancer.",
                );
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(format!(
                                "{}  Choisir le dossier du jeu",
                                ph::FOLDER_OPEN
                            ))
                            .family(theme::semibold()),
                        )
                        .corner_radius(CornerRadius::same(12))
                        .min_size(egui::vec2(220.0, 46.0)),
                    )
                    .clicked()
                {
                    self.pick_game_dir();
                }
            });
            return;
        }

        let ready = self.ready_to_play();
        let mut start = false;
        let mut go_online = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            let story = egui::Button::new(
                egui::RichText::new(format!("{}   JOUER EN MODE HISTOIRE", ph::PLAY))
                    .size(18.0)
                    .family(theme::bold())
                    .color(Color32::WHITE),
            )
            .fill(if ready {
                theme::ACCENT
            } else {
                theme::ACCENT_DIM
            })
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(14))
            .min_size(egui::vec2(360.0, 64.0));
            let r = ui.add_enabled(ready, story);
            let r = if ready {
                r
            } else if self.hw.is_none() {
                r.on_disabled_hover_text("Détection du matériel en cours…")
            } else if !matches!(self.engine, Some(Ok(_))) {
                r.on_disabled_hover_text("Le moteur n'est pas vérifié")
            } else {
                r
            };
            if r.clicked() {
                start = true;
            }
            let online = egui::Button::new(
                egui::RichText::new(format!("{}   JOUER EN LIGNE", ph::GLOBE))
                .size(18.0)
                .family(theme::bold())
                .color(theme::ACCENT),
            )
            .fill(theme::FIELD)
            .stroke(Stroke::new(1.5, theme::ACCENT))
            .corner_radius(CornerRadius::same(14))
            .min_size(egui::vec2(300.0, 64.0));
            if ui
                .add(online)
                .on_hover_text("Ouvre l'écran En ligne.")
                .clicked()
            {
                go_online = true;
            }
        });
        if start {
            self.start_game(ctx);
        }
        if go_online {
            self.tab = Tab::Online;
        }
        self.cache_line(ui, ctx);
        // A crash has its own card, at the top.
        if let Some(o) = self.outcome.as_ref().filter(|o| !matches!(o, play::Outcome::Crash(_))) {
            ui.add_space(10.0);
            let (icon, text, color) = match o {
                play::Outcome::Clean => (
                    ph::CHECK,
                    "Jeu fermé · réglages relus".to_string(),
                    theme::OK,
                ),
                play::Outcome::Canceled => (ph::STOP, "Lancement annulé".to_string(), theme::WARN),
                play::Outcome::Failed(r) => (
                    ph::WARNING,
                    format!("Le jeu n'a pas démarré · {r}"),
                    theme::BAD,
                ),
                play::Outcome::Crash(_) => return,
                play::Outcome::Prepared { listed, seconds } => (
                    ph::CHECK,
                    format!(
                        "Cache de shaders prêt · {listed} pipelines · {} min {:02} s",
                        seconds / 60,
                        seconds % 60
                    ),
                    theme::OK,
                ),
            };
            ui.label(egui::RichText::new(format!("{icon} {text}")).color(color));
        }
    }

    /// Under the play buttons: the shader cache's state for the installed
    /// engine, and the button that prepares it ahead of a launch. A new
    /// engine build means the first launch translates the shaders and
    /// compiles the pipelines again, several minutes with input held; the
    /// preparation run does that work now and leaves on its own.
    fn cache_line(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let state = play::cache_state(
            play::engine_stamp(&self.root).as_ref(),
            self.prepared.as_ref(),
        );
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or_default();
        let (icon, text, color) = match &state {
            play::CacheState::NoEngine => return,
            play::CacheState::Never => (
                ph::INFO,
                "Cache de shaders jamais préparé : le premier lancement traduit et compile tout, entrées bloquées."
                    .to_string(),
                theme::MUTED,
            ),
            play::CacheState::Fresh(p) => (
                ph::CHECK,
                format!("Cache de shaders prêt pour ce moteur · préparé {}", play::ago(now, p.at_unix)),
                theme::OK,
            ),
            play::CacheState::Stale(p) => (
                ph::WARNING,
                format!(
                    "Nouveau moteur installé : le cache date d'un autre build (préparé {}). Prépare-le maintenant plutôt qu'au lancement.",
                    play::ago(now, p.at_unix)
                ),
                theme::WARN,
            ),
        };
        ui.add_space(10.0);
        let mut prepare = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("{icon} {text}")).color(color));
            let ready = self.ready_to_play();
            let button = egui::Button::new(
                egui::RichText::new(format!("{}  Préparer le cache", ph::LIGHTNING)).family(theme::semibold()),
            )
            .corner_radius(CornerRadius::same(10));
            let r = ui.add_enabled(ready, button).on_hover_text(
                "Lance le moteur avec les réglages actuels, traduit les shaders et compile toutes les pipelines connues, puis quitte avant la première entrée. Compte 6 à 7 minutes après un nouveau moteur, quelques secondes sinon.",
            );
            if r.clicked() {
                prepare = true;
            }
        });
        if prepare {
            self.start_prepare(ctx);
        }
    }
}
