//! Debug builds only: `SEVENTH_SHOT=<file.png>` opens the "En ligne" screen,
//! saves what the window shows after a few seconds and closes it, so a
//! screen can be looked at without a hand on the mouse. Logged out,
//! `SEVENTH_SHOT_FORM=login` or `register` chooses the form,
//! `SEVENTH_SHOT_TYPED=pseudo|password|again` fills it, `SEVENTH_SHOT_SHOWN`
//! shows the passwords and `SEVENTH_SHOT_SEND` sends it. `SEVENTH_SHOT_HOME`
//! opens the Accueil screen instead, `SEVENTH_SHOT_CRASH=<hex code>` as after
//! that crash, `SEVENTH_SHOT_VRAM=<MiB>` with a card of that memory.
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
    app.tab = if std::env::var_os("SEVENTH_SHOT_HOME").is_some() { Tab::Home } else { Tab::Online };
    if let Some(mib) = std::env::var("SEVENTH_SHOT_VRAM").ok().and_then(|v| v.parse().ok())
        && let Some(hw) = &mut app.hw
    {
        hw.dedicated_mib = Some(mib);
        hw.pagefile_mib = Some(18 << 10);
    }
    if app.outcome.is_none()
        && let Some(code) = std::env::var("SEVENTH_SHOT_CRASH").ok().and_then(|v| u32::from_str_radix(&v, 16).ok())
    {
        app.outcome = Some(crate::play::Outcome::Crash(larp_launcher::preflight::decode_crash(code as i32, &app.root, "nvidia")));
    }
    if std::env::var_os("SEVENTH_SHOT_SMALL").is_some() {
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(980.0, 640.0)));
    }
    static FILLED: AtomicBool = AtomicBool::new(false);
    if let Ok(form) = std::env::var("SEVENTH_SHOT_FORM")
        && !FILLED.swap(true, Ordering::Relaxed)
    {
        let typed = std::env::var("SEVENTH_SHOT_TYPED").unwrap_or_default();
        let mut typed = typed.split('|');
        let typed = [(); 3].map(|()| typed.next().unwrap_or_default());
        let on = |name: &str| std::env::var_os(name).is_some();
        app.online.form.fill(form == "register", typed, on("SEVENTH_SHOT_SHOWN"), on("SEVENTH_SHOT_SEND"));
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
