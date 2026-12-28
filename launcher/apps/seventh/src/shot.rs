//! Debug builds only: `SEVENTH_SHOT=<file.png>` opens the "En ligne" screen,
//! saves what the window shows after a few seconds and closes it, so a
//! screen can be looked at without a hand on the mouse.
use crate::app::{App, Tab};
use eframe::egui;
use std::{
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const AFTER: Duration = Duration::from_secs(4);

pub fn step(app: &mut App, ctx: &egui::Context) {
    static SHOT: OnceLock<Option<(String, Instant)>> = OnceLock::new();
    let Some((path, since)) = SHOT.get_or_init(|| Some((std::env::var("SEVENTH_SHOT").ok()?, Instant::now()))) else {
        return;
    };
    app.tab = Tab::Online;
    if std::env::var_os("SEVENTH_SHOT_SMALL").is_some() {
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(980.0, 640.0)));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
    static ASKED: AtomicBool = AtomicBool::new(false);
    if since.elapsed() < AFTER || ASKED.swap(true, Ordering::Relaxed) {
        return;
    }
    let (path, close) = (path.clone(), ctx.clone());
    ctx.request_screenshot(move |image| {
        let [w, h] = image.resolution();
        let rgba: Vec<u8> = image.pixels().iter().flat_map(|p| p.to_array()).collect();
        let _ = image::save_buffer(path, &rgba, w as u32, h as u32, image::ColorType::Rgba8);
        close.send_viewport_cmd(egui::ViewportCommand::Close);
    });
}
