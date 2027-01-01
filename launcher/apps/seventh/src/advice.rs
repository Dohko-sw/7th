//! What this PC should play with, and what to do after a crash: the preset
//! for the card's memory, the Windows settings that make small PCs crash, and
//! a card of repairs the player only has to click.
use crate::{app::App, play, theme};
use eframe::egui::{self, CornerRadius};
use egui_phosphor::regular as ph;
use larp_launcher::{
    discover::{Hardware, parse_driver_version},
    frontier, launch, native_beside, pagefile,
    preflight::{self, CrashDiagnosis, HealthSeverity},
    preset_library, store,
};
use larp_settings_core::presets;

/// The shipped presets, from the lightest to the heaviest on video memory.
const BY_WEIGHT: [&str; 5] = ["low_spec_8gb", "series_s", "series_x", "ps5_pro", "high_end_pc"];

fn weight(preset: &str) -> Option<usize> {
    BY_WEIGHT.iter().position(|p| *p == preset)
}

/// The preset for a card with this much memory. `None`: the card's memory is
/// not known, nothing is advised.
pub fn preset_for(vram_mib: Option<usize>) -> Option<&'static str> {
    vram_mib.filter(|v| *v > 0)?;
    Some(match preflight::recommended_profile_for_vram(vram_mib) {
        "low-end" | "series-s" => "low_spec_8gb",
        "series-x" => "series_x",
        "ps5-pro" => "ps5_pro",
        _ => "high_end_pc",
    })
}

/// Whether `active` asks for more video memory than the card's preset does.
pub fn too_heavy(active: &str, vram_mib: Option<usize>) -> bool {
    let advised = preset_for(vram_mib).and_then(weight);
    matches!((weight(active), advised), (Some(a), Some(b)) if a > b)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    /// The Windows page where the page file is set.
    PageFile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    pub fix: Option<Fix>,
}

/// What on this PC makes the game crash or slow down, said once and only when it is so.
pub fn notes(hw: &Hardware, planned: Option<pagefile::Pagefile>) -> Vec<Note> {
    let mut notes = Vec::new();
    if let Some(commit) = hw.pagefile_mib {
        match preflight::pagefile_check(commit, hw.ram_mib, planned).severity {
            HealthSeverity::Ok => {}
            HealthSeverity::Tip => notes.push(Note {
                text: "Redémarre Windows une fois : le nouveau fichier d'échange ne sert qu'après.".into(),
                fix: None,
            }),
            _ => notes.push(Note {
                text: format!(
                    "Windows ne peut donner que {} Go de mémoire (RAM et fichier d'échange). Il en faut 24 pendant la préparation des shaders, sinon le jeu peut se fermer. Mets le fichier d'échange sur 16 Go ou plus.",
                    commit / 1024
                ),
                fix: Some(Fix::PageFile),
            }),
        }
    }
    let (major, minor) = preflight::MIN_NVIDIA_DRIVER;
    if hw.vendor_name() == "nvidia"
        && let Some(driver) = hw.driver_version.as_deref()
        && parse_driver_version(driver).is_some_and(|v| v < (major, minor))
    {
        notes.push(Note {
            text: format!("Pilote NVIDIA {driver} trop ancien : installe la version {major}.{minor:02} ou une plus récente."),
            fix: None,
        });
    }
    if hw.power_saver_active == Some(true) {
        notes.push(Note {
            text: "Windows est en économie d'énergie : passe sur Performances élevées pour jouer.".into(),
            fix: None,
        });
    }
    notes
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repair {
    NoMods,
    Preset(&'static str),
    Settings,
    Shaders,
    OldEngine,
    Report,
}

/// What this PC and this install offer against a crash.
#[derive(Clone, Copy, Debug, Default)]
pub struct Means<'a> {
    pub preset: &'a str,
    pub vram_mib: Option<usize>,
    /// The native engine is the one that starts.
    pub native: bool,
    /// An earlier version of the settings is kept.
    pub settings: bool,
}

/// The crash in the player's words, and the repairs worth trying, the best first.
pub fn explain(d: &CrashDiagnosis, means: &Means) -> (String, String, Vec<Repair>) {
    let mut repairs = Vec::new();
    if d.mods_active {
        repairs.push(Repair::NoMods);
    }
    let memory = matches!(d.exit_code, 0xC0000017 | 0xC000012D | 0x8007000E);
    let card = matches!(d.exit_code, 0x887A0005 | 0x887A0006 | 0x887A0007 | 0x887A0020);
    let (title, text) = if !d.damaged_files.is_empty() && !card && !memory {
        let shown = d.damaged_files.iter().take(3).map(String::as_str).collect::<Vec<_>>().join(", ");
        let more = d.damaged_files.len().saturating_sub(3);
        let more = if more > 0 { format!(" et {more} autres") } else { String::new() };
        repairs.push(Repair::Report);
        return (
            "Des fichiers du jeu sont abîmés".into(),
            format!("Le jeu n'a pas pu lire : {shown}{more}. Recopie-les depuis ta copie du jeu, puis relance."),
            repairs,
        );
    } else if card {
        (
            "La carte graphique a cessé de répondre",
            "Le plus souvent, sa mémoire déborde, un overclocking est trop fort ou le pilote a un défaut. Retire l'overclocking et essaie d'abord un preset plus léger.",
        )
    } else if memory {
        (
            "Le PC n'avait plus assez de mémoire",
            "Ferme les autres programmes et prends un preset plus léger. Un fichier d'échange Windows de 16 Go ou plus aide aussi.",
        )
    } else if matches!(d.exit_code, 0xC000001D | 0x4E4F4350) {
        repairs.push(Repair::Report);
        return (
            "Le processeur ne connaît pas une instruction du moteur".into(),
            "Il faut un processeur avec AVX2, sorti après 2013 chez Intel et 2015 chez AMD.".into(),
            repairs,
        );
    } else {
        (
            "Le jeu s'est arrêté sur une erreur",
            "Relance d'abord : beaucoup d'arrêts ne reviennent pas. Si ça recommence, essaie ces réparations dans l'ordre.",
        )
    };
    if (card || memory || too_heavy(means.preset, means.vram_mib))
        && let Some(lighter) = lighter(means)
    {
        repairs.push(Repair::Preset(lighter));
    }
    if means.native {
        repairs.push(Repair::OldEngine);
    }
    if !memory {
        repairs.push(Repair::Shaders);
    }
    if means.settings && !card && !memory {
        repairs.push(Repair::Settings);
    }
    repairs.push(Repair::Report);
    (title.into(), text.into(), repairs)
}

/// The card's preset when the active one is heavier or is no preset, else the one just under it.
fn lighter(means: &Means) -> Option<&'static str> {
    let advised = preset_for(means.vram_mib);
    match weight(means.preset) {
        None => advised,
        Some(_) if too_heavy(means.preset, means.vram_mib) => advised,
        Some(0) => None,
        Some(at) => Some(BY_WEIGHT[at - 1]),
    }
}

impl Repair {
    fn label(self) -> String {
        match self {
            Repair::NoMods => format!("{}  Relancer sans les mods", ph::PLAY),
            Repair::Preset(name) => format!("{}  Passer en {}", ph::GAUGE, preset_library::display_name(name)),
            Repair::Settings => format!("{}  Remettre les réglages d'avant", ph::ARROW_COUNTER_CLOCKWISE),
            Repair::Shaders => format!("{}  Refaire les shaders", ph::LIGHTNING),
            Repair::OldEngine => format!("{}  Utiliser l'ancien moteur", ph::ENGINE),
            Repair::Report => format!("{}  Créer le zip des logs", ph::ARCHIVE),
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Repair::NoMods => "Les mods restent installés. Tu peux les remettre dans l'onglet Mods.",
            Repair::Preset(_) => "Moins de mémoire vidéo utilisée. Tes touches et ton son ne changent pas.",
            Repair::Settings => "Reprend la version précédente de tes réglages. L'historique est dans Outils.",
            Repair::Shaders => "Efface les shaders préparés. Le prochain lancement les refait, compte plusieurs minutes.",
            Repair::OldEngine => "Un peu plus lent, à essayer si le nouveau s'arrête chez toi. Se remet dans Réglages, Démarrage et labo.",
            Repair::Report => "Un seul fichier à envoyer pour qu'on trouve la cause. Il part seulement si tu l'envoies.",
        }
    }
}

impl App {
    pub fn advised_preset(&self) -> Option<&'static str> {
        preset_for(self.hw.as_ref()?.dedicated_mib)
    }

    /// The warnings about this PC, over the preset. Nothing when all is well.
    pub fn notes_card(&mut self, ui: &mut egui::Ui) {
        if self.pc_notes.is_none()
            && let Some(hw) = &self.hw
        {
            self.pc_notes = Some(notes(hw, pagefile::planned_on_system_drive()));
        }
        let Some(notes) = self.pc_notes.as_ref().filter(|n| !n.is_empty()) else { return };
        let mut fix = None;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            for note in notes {
                ui.label(egui::RichText::new(format!("{} {}", ph::WARNING, note.text)).color(theme::WARN));
                if note.fix.is_some() && ui.button("Ouvrir le réglage Windows").clicked() {
                    fix = note.fix;
                }
            }
        });
        ui.add_space(14.0);
        if fix == Some(Fix::PageFile) {
            match std::process::Command::new("SystemPropertiesPerformance.exe").spawn() {
                Ok(_) => self.say("Onglet Avancé, puis Mémoire virtuelle, Modifier", false),
                Err(e) => self.say(format!("Réglage Windows introuvable : {e}"), true),
            }
        }
    }

    pub fn crash_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, d: &CrashDiagnosis) {
        let native = native_beside::expected(&self.root);
        let active = presets::detect_active_preset(&self.doc, &self.presets).to_string();
        let (title, text, repairs) = explain(
            d,
            &Means {
                preset: &active,
                vram_mib: self.hw.as_ref().and_then(|h| h.dedicated_mib),
                native,
                settings: self.tools.has_snapshots(&self.root),
            },
        );
        let mut picked = None;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(theme::icon(ph::WARNING, 22.0, theme::BAD));
                theme::section(ui, &title);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    theme::muted(ui, &d.code_hex);
                });
            });
            ui.label(&text);
            if native_beside::refused(&self.root) {
                theme::muted(ui, "Le nouveau moteur n'a pas marché ici : l'ancien démarrera la prochaine fois.");
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                for (i, repair) in repairs.iter().enumerate() {
                    let text = egui::RichText::new(repair.label()).family(theme::semibold());
                    let button = egui::Button::new(text)
                        .fill(if i == 0 { theme::ACCENT } else { theme::FIELD })
                        .corner_radius(CornerRadius::same(10))
                        .min_size(egui::vec2(0.0, 36.0));
                    if ui.add(button).on_hover_text(repair.hint()).clicked() {
                        picked = Some(*repair);
                    }
                }
            });
        });
        if let Some(repair) = picked {
            match self.repair(repair, ctx) {
                Ok(said) => self.say(said, false),
                Err(e) => self.say(format!("Réparation impossible : {e:#}"), true),
            }
        }
    }

    fn repair(&mut self, repair: Repair, ctx: &egui::Context) -> anyhow::Result<String> {
        launch::ensure_idle(&self.root)?;
        let said = match repair {
            Repair::NoMods => {
                self.cfg.mods.clean_launch = true;
                self.cfg.edit_document(|doc| doc.set("mods", "clean_launch", "true"));
                self.touched();
                self.save()?;
                self.outcome = None;
                self.start_game(ctx);
                "Lancement sans les mods".to_owned()
            }
            Repair::Preset(name) => {
                self.apply_preset(name);
                self.save()?;
                self.outcome = None;
                format!("Preset {} appliqué", preset_library::display_name(name))
            }
            Repair::Settings => {
                let last = store::list_snapshots(&self.root)?
                    .into_iter()
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("aucun réglage plus ancien"))?;
                store::restore(&self.root, &last.id, false)?;
                self.reload(false);
                self.tools.reload_snapshots(&self.root);
                self.outcome = None;
                "Réglages précédents remis".to_owned()
            }
            Repair::Shaders => {
                let dirs = shader_folders(&self.root, &self.cfg);
                let mut bytes = 0;
                for dir in dirs {
                    bytes += frontier::clear_cache(&dir)?;
                }
                play::forget_prepared(&self.root);
                self.prepared = None;
                self.outcome = None;
                format!("{} Mo de shaders effacés", bytes >> 20)
            }
            Repair::OldEngine => {
                self.cfg.edit_document(|doc| doc.set("launcher", native_beside::KEY, "off"));
                self.touched();
                self.save()?;
                self.outcome = None;
                "L'ancien moteur démarrera au prochain lancement".to_owned()
            }
            Repair::Report => {
                self.tools.start_zip(&self.root);
                self.tab = crate::app::Tab::Tools;
                "Zip des logs en cours".to_owned()
            }
        };
        Ok(said)
    }

    /// Puts a shipped preset in the settings, not saved yet.
    pub fn apply_preset(&mut self, name: &str) -> bool {
        let Some(preset) = preset_library::find(&self.presets, name).cloned() else { return false };
        preset_library::apply(&mut self.cfg, &preset);
        self.touched();
        true
    }
}

/// Where the two engines keep their shaders on this PC.
fn shader_folders(root: &std::path::Path, cfg: &larp_settings::lmb_config::LmbConfig) -> Vec<std::path::PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    let hosted = frontier::resolve_cache_dir(root, cfg, var("LOCALAPPDATA").as_deref(), var("LARP_CACHE_DIR").as_deref());
    vec![root.join(native_beside::CACHE), hosted.display_path().to_path_buf()]
}


#[cfg(test)]
mod tests {
    use super::*;

    fn crash(code: u32) -> CrashDiagnosis {
        let dir = std::env::temp_dir().join("7th-no-such-install");
        preflight::decode_crash(code as i32, &dir, "nvidia")
    }

    #[test]
    fn each_card_gets_a_preset_that_exists_and_fits() {
        for (gib, name) in [(4, "low_spec_8gb"), (6, "low_spec_8gb"), (8, "low_spec_8gb"), (12, "series_x"), (16, "ps5_pro"), (24, "high_end_pc")] {
            assert_eq!(preset_for(Some(gib * 1024)), Some(name), "{gib} GiB");
            assert!(presets::BUILTIN_PRESETS.iter().any(|p| p.name == name));
        }
        assert_eq!((preset_for(None), preset_for(Some(0))), (None, None));
        assert!(too_heavy("ps5_pro", Some(8 * 1024)) && !too_heavy("ps5_pro", Some(16 * 1024)));
        assert!(!too_heavy("Custom", Some(8 * 1024)) && !too_heavy("ps5_pro", None));
    }

    #[test]
    fn a_healthy_pc_is_left_alone_and_a_small_one_is_told() {
        let good = Hardware { vendor: Some(0x10de), ram_mib: 32 << 10, pagefile_mib: Some(48 << 10), driver_version: Some("621.01".into()), ..Default::default() };
        assert_eq!(notes(&good, None), []);
        let small = Hardware { ram_mib: 16 << 10, pagefile_mib: Some(18 << 10), driver_version: Some("560.10".into()), power_saver_active: Some(true), ..good };
        let said = notes(&small, None);
        assert_eq!(said.len(), 3);
        assert!(said[0].fix == Some(Fix::PageFile) && said[0].text.contains("18 Go"));
        assert!(said[1].text.contains("560.10"));
    }

    #[test]
    fn a_lost_card_gets_a_lighter_preset_first() {
        let means = Means { preset: "ps5_pro", vram_mib: Some(8 << 10), native: true, settings: true };
        let (title, _, repairs) = explain(&crash(0x887A0006), &means);
        assert!(title.contains("carte graphique"));
        assert_eq!(repairs, [Repair::Preset("low_spec_8gb"), Repair::OldEngine, Repair::Shaders, Repair::Report]);
        // On the card's own preset: the one under it. On the lightest: none.
        let repairs = |preset| explain(&crash(0x887A0005), &Means { preset, vram_mib: Some(16 << 10), ..means }).2;
        assert_eq!(repairs("ps5_pro")[0], Repair::Preset("series_x"));
        assert_eq!(repairs("low_spec_8gb")[0], Repair::OldEngine);
        assert_eq!(repairs("Custom")[0], Repair::Preset("ps5_pro"));
    }

    #[test]
    fn mods_come_first_and_damaged_files_are_named() {
        let means = Means { preset: "ps5_pro", vram_mib: Some(16 << 10), native: false, settings: true };
        let mut d = crash(0xC0000005);
        d.mods_active = true;
        assert_eq!(explain(&d, &means).2, [Repair::NoMods, Repair::Shaders, Repair::Settings, Repair::Report]);
        d.mods_active = false;
        d.damaged_files = ["a.rpf", "b.rpf", "c.rpf", "d.rpf"].map(str::to_owned).into();
        let (title, text, repairs) = explain(&d, &means);
        assert!(title.contains("abîmés") && text.contains("a.rpf, b.rpf, c.rpf et 1 autres"));
        assert_eq!(repairs, [Repair::Report]);
        // The words are the player's: none of the runtime's English.
        for code in [0x887A0005, 0xC0000005, 0xC0000017, 0xC000001D, 1] {
            let (title, text, _) = explain(&crash(code), &means);
            assert!(!format!("{title} {text}").contains("shader cache"), "{code:x}");
        }
    }
}
