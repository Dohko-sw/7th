//! Under the switch of DLSS 5 Neural Rendering: its file. Turning it on is
//! enough: the original is looked for in the player's own games and copied
//! (`larp_launcher::dlss5`). Where there is none the player can pick one.
use crate::theme;
use eframe::egui::{self, RichText};
use larp_launcher::dlss5::{self, Found};
use std::{path::Path, sync::mpsc, time::Duration};

type Outcome = Result<Found, String>;

#[derive(Default)]
pub struct View {
    job: Option<mpsc::Receiver<Outcome>>,
    last: Option<Outcome>,
}

impl View {
    fn start(&mut self, work: impl FnOnce() -> anyhow::Result<Found> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(work().map_err(|e| format!("{e:#}")));
        });
        (self.job, self.last) = (Some(rx), None);
    }

    /// `dlss`: the upscaler is DLSS, without which it does nothing. `auto`: no build is named,
    /// or the engine looks in that build's folder only.
    pub fn ui(&mut self, ui: &mut egui::Ui, root: &Path, on: bool, dlss: bool, auto: bool) {
        if !on {
            // Turned on again: looked at again.
            self.last = None;
            return;
        }
        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok(outcome) => (self.job, self.last) = (None, Some(outcome)),
                Err(mpsc::TryRecvError::Disconnected) => (self.job, self.last) = (None, Some(Err("la recherche s'est arrêtée".into()))),
                Err(mpsc::TryRecvError::Empty) => ui.ctx().request_repaint_after(Duration::from_millis(100)),
            }
        } else if self.last.is_none() {
            let root = root.to_path_buf();
            self.start(move || dlss5::ensure(&root));
        }
        ui.add_space(4.0);
        let Some(outcome) = &self.last else {
            ui.horizontal(|ui| {
                ui.spinner();
                theme::muted(ui, "Recherche du fichier de NVIDIA dans tes jeux...");
            });
            return;
        };
        let (color, text) = say(outcome);
        ui.label(RichText::new(text).size(13.0).color(color));
        if !dlss {
            ui.label(RichText::new("Choisis aussi DLSS comme upscaler, sinon il ne fait rien.").size(13.0).color(theme::WARN));
        }
        if !auto {
            ui.label(RichText::new("Remets « Modèle DLSS 5 » sur automatique : un autre choix ne lit pas ce fichier.").size(13.0).color(theme::WARN));
        }
        if matches!(outcome, Ok(Found::Here | Found::From(_))) {
            return;
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button("Chercher encore").clicked() {
                self.last = None;
            }
            if ui.button("Choisir le fichier").clicked()
                && let Some(file) = rfd::FileDialog::new().add_filter("nvngx_dlssnr.dll", &["dll"]).pick_file()
            {
                let root = root.to_path_buf();
                self.start(move || dlss5::take(&root, &file));
            }
        });
    }
}

fn say(outcome: &Outcome) -> (egui::Color32, String) {
    match outcome {
        Ok(Found::Here) => (theme::OK, "Le fichier de NVIDIA est en place.".into()),
        Ok(Found::From(from)) => {
            let folder = from.parent().unwrap_or(from).display();
            (theme::OK, format!("Le fichier de NVIDIA est installé, copié depuis {folder}."))
        }
        Ok(Found::Nowhere { changed }) => {
            let also = if *changed > 0 { " Celui qui a été trouvé a été modifié : il ne marcherait pas." } else { "" };
            (
                theme::WARN,
                format!(
                    "Il manque nvngx_dlssnr.dll, le fichier de NVIDIA. NVIDIA ne le propose pas en téléchargement : il vient avec les jeux \
                     qui utilisent DLSS 5.{also}"
                ),
            )
        }
        Err(e) => (theme::BAD, format!("Le fichier n'a pas pu être installé. Ferme le jeu, puis réessaie. Détail : {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_outcome_is_said_and_a_changed_file_is_told_apart() {
        assert_eq!(say(&Ok(Found::Here)).0, theme::OK);
        assert!(say(&Ok(Found::From("C:/Games/One/nvngx_dlssnr.dll".into()))).1.contains("C:/Games/One."));
        assert!(!say(&Ok(Found::Nowhere { changed: 0 })).1.contains("modifié"));
        assert!(say(&Ok(Found::Nowhere { changed: 1 })).1.contains("modifié"));
        assert_eq!(say(&Err("x".into())).0, theme::BAD);
    }

    #[test]
    fn it_looks_only_when_on_and_once() {
        let ctx = egui::Context::default();
        let d = tempfile::tempdir().unwrap();
        let mut v = View { last: Some(Ok(Found::Here)), ..View::default() };
        let frame = |v: &mut View, on| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| v.ui(ui, d.path(), on, true, true));
            out.textures_delta.clear();
        };
        frame(&mut v, true);
        assert!(v.job.is_none() && v.last.is_some());
        frame(&mut v, false);
        assert!(v.job.is_none() && v.last.is_none());
    }
}
