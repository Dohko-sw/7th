use std::path::PathBuf;

use larp_ingame_ui::prewarm::boot_bar;
use larp_ingame_ui::settings::{SettingId, Settings, value};
use larp_ingame_ui::showcase::{RecordingHost, display_4k};
use larp_ingame_ui::{OverlayShell, PrewarmLook, PrewarmReport};
use larp_ui::primitives::{FramePacket, OutputSpec};
use larp_ui::raster::{Image, render};
use larp_ui::shade::UiParams;
use larp_ui::text::{ATLAS_SIZE, TextSystem};

const W: u32 = 1920;
const H: u32 = 1080;

fn solid(rgb: [u8; 3]) -> Image {
    let rgba = (0..W * H).flat_map(|_| [rgb[0], rgb[1], rgb[2], 255]).collect();
    Image { width: W, height: H, rgba }
}

fn bright_scene() -> Image {
    let mut rgba = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        for x in 0..W {
            let v = y as f32 / H as f32;
            let sun = (1.0 - ((x as f32 - 1300.0).hypot(y as f32 - 160.0) / 900.0)).max(0.0);
            let [r, g, b] = if v < 0.62 {
                [168.0 + 80.0 * sun + 40.0 * v, 206.0 + 49.0 * sun, 244.0 + 11.0 * sun]
            } else {
                [196.0 - 60.0 * (v - 0.62), 182.0 - 70.0 * (v - 0.62), 150.0 - 60.0 * (v - 0.62)]
            };
            rgba.extend([r.min(255.0) as u8, g.min(255.0) as u8, b.min(255.0) as u8, 255]);
        }
    }
    Image { width: W, height: H, rgba }
}

fn shot(report: PrewarmReport, backdrop: &Image) -> Image {
    let quiet = Settings::defaults().with(SettingId::BootHint, value::OFF).with(SettingId::PerfHud, value::HUD_OFF);
    let spec = OutputSpec::new(W, H, 1);
    let mut shell = OverlayShell::new(quiet, display_4k(), 0.0);
    let mut host = RecordingHost::default();
    let mut text = TextSystem::new();
    let mut packet = FramePacket::with_capacity();
    shell.set_prewarm(report, 0.1);
    let t = 1.5;
    shell.set_prewarm(report, t);
    shell.tick(t, &mut host);
    assert_ne!(shell.build(&mut packet, &mut text, spec, 1).unwrap(), 0);
    render(&packet, backdrop, text.atlas().pixels(), ATLAS_SIZE, UiParams::default())
}

fn changed(shown: &Image, backdrop: &Image) -> Vec<(u32, u32)> {
    shown
        .rgba
        .chunks_exact(4)
        .zip(backdrop.rgba.chunks_exact(4))
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, _)| (i as u32 % W, i as u32 / W))
        .collect()
}

fn bounds(px: &[(u32, u32)]) -> (u32, u32, u32, u32) {
    px.iter().fold((u32::MAX, u32::MAX, 0, 0), |(x0, y0, x1, y1), &(x, y)| (x0.min(x), y0.min(y), x1.max(x), y1.max(y)))
}

fn save(name: &str, img: &Image) {
    let Some(dir) = std::env::var_os("LARP_PREWARM_SHOTS").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    larp_ui::soft::write_png(img, &dir.join(name)).unwrap();
}

const BOOT_SLATE: [u8; 3] = [0x35, 0x36, 0x43];

/// Pixels bright enough to be the wordmark, the percentage or the bar's fill (the backdrop and the dim text are far darker).
fn bright(img: &Image) -> Vec<(u32, u32)> {
    img.rgba
        .chunks_exact(4)
        .enumerate()
        .filter(|(_, px)| px[0].max(px[1]).max(px[2]) > 200)
        .map(|(i, _)| (i as u32 % W, i as u32 / W))
        .collect()
}

/// The backdrop is a smooth gradient: along a column left of the block and along a row
/// under the help line, neighbouring pixels never jump (a 36 px grid line would).
fn assert_no_grid_lines(img: &Image, name: &str) {
    let px = |x: u32, y: u32| &img.rgba[((y * W + x) * 4) as usize..((y * W + x) * 4 + 3) as usize];
    let step = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
    for y in 1..H {
        assert!(step(px(100, y), px(100, y - 1)) <= 2, "{name}: a line at y {y}");
    }
    let y = H - 30;
    for x in 1..W {
        assert!(step(px(x, y), px(x - 1, y)) <= 2, "{name}: a line at x {x}");
    }
}

fn assert_block_centered(px: &[(u32, u32)], name: &str) {
    let (x0, y0, x1, y1) = bounds(px);
    let mid_x = (x0 + x1) as i64 / 2 - W as i64 / 2;
    assert!(mid_x.abs() <= 3, "{name}: bright pixels {x0}..{x1}, off centre by {mid_x}");
    assert!(y0 >= H * 28 / 100 && y1 <= H * 72 / 100, "{name}: bright rows {y0}..{y1}");
    assert!(x1 - x0 <= 700, "{name}: {} px wide", x1 - x0);
}

#[test]
fn the_boot_screen_covers_the_frame_and_centres_its_block() {
    let backdrop = solid(BOOT_SLATE);
    let bar = boot_bar(W as f32, H as f32);
    for (name, report) in [
        ("01_boot_compiling_97pct_1080p.png", PrewarmReport::active(58_565, 60_620, false, PrewarmLook::Boot)),
        ("02_boot_loading_42pct_1080p.png", PrewarmReport::active(25_460, 60_620, true, PrewarmLook::Boot)),
    ] {
        let img = shot(report, &backdrop);
        let px = changed(&img, &backdrop);
        assert!(px.len() as u32 > W * H * 95 / 100, "{name}: the boot screen is opaque, {} pixels changed", px.len());
        let lit = bright(&img);
        assert!(lit.len() > 3000, "{name}: {} bright pixels", lit.len());
        assert_no_grid_lines(&img, name);
        assert_block_centered(&lit, name);
        assert!(lit.iter().any(|&(_, y)| y as f32 > bar.bottom() + 4.0), "{name}: no percentage under the bar");
        assert!(lit.iter().any(|&(_, y)| y as f32 > bar.y && (y as f32) < bar.bottom()), "{name}: no fill in the bar");
        save(name, &img);
    }
}

#[test]
fn an_unknown_total_pulses_the_bar_and_shows_no_count() {
    let backdrop = solid(BOOT_SLATE);
    let bar = boot_bar(W as f32, H as f32);
    let img = shot(PrewarmReport::active(0, 0, false, PrewarmLook::Boot), &backdrop);
    let lit = bright(&img);
    // The pulse travels along the bar, so the bar's rows are left out of the centring check.
    let text: Vec<(u32, u32)> = lit.iter().copied().filter(|&(_, y)| (y as f32) < bar.y - 1.0 || y as f32 > bar.bottom() + 1.0).collect();
    assert_block_centered(&text, "of == 0");
    // The help line under the bar is dim text; nothing bright (a count or a percentage) sits there.
    assert!(
        lit.iter().all(|&(_, y)| (y as f32) <= bar.bottom() + 2.0),
        "a count or percent was drawn for an unknown total"
    );
    assert!(lit.iter().any(|&(_, y)| y as f32 > bar.y && (y as f32) < bar.bottom()), "no pulse in the bar");
    save("03_boot_compiling_0pct_init_1080p.png", &img);
}

#[test]
fn the_gameplay_banner_is_a_top_pill_that_leaves_the_middle_alone() {
    let backdrop = bright_scene();
    let img = shot(PrewarmReport::active(812, 4_096, false, PrewarmLook::Banner), &backdrop);
    let px = changed(&img, &backdrop);
    let (x0, y0, x1, y1) = bounds(&px);
    assert!(px.len() > 2000, "{} pixels", px.len());
    assert!(y0 >= 4 && y1 <= 40, "the pill spans rows {y0}..{y1}");
    assert!(((x0 + x1) as i64 / 2 - W as i64 / 2).abs() <= 2, "the pill spans {x0}..{x1}");
    assert!(x1 - x0 < W / 3);
    save("04_gameplay_banner_optin_1080p.png", &img);
}
