//! Renders every showcase state to a PNG with the software rasteriser, so the
//! overlay's look can be checked without a GPU. Writes nothing unless
//! `LARP_SHOWCASE_SHOTS=<dir>` is set (then the 4K frames over the dark scene
//! are written too); the test itself only checks that every state renders at
//! 1080p over a bright and a dark scene.

use std::path::PathBuf;

use larp_ingame_ui::showcase;
use larp_ui::primitives::OutputSpec;
use larp_ui::raster::{Image, render};
use larp_ui::shade::UiParams;
use larp_ui::text::{ATLAS_SIZE, TextSystem};

const W: u32 = 1920;
const H: u32 = 1080;

fn scene(bright: bool) -> Image {
    scene_sized(bright, W, H)
}

fn scene_sized(bright: bool, w: u32, h: u32) -> Image {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let v = y as f32 / h as f32;
            let u = x as f32 / w as f32;
            let [r, g, b] = if bright {
                [150.0 + 70.0 * v + 20.0 * u, 190.0 + 40.0 * v, 230.0 - 60.0 * v]
            } else {
                [18.0 + 30.0 * v + 10.0 * u, 20.0 + 24.0 * v, 30.0 + 26.0 * v]
            };
            rgba.extend([r.min(255.0) as u8, g.min(255.0) as u8, b.min(255.0) as u8, 255]);
        }
    }
    Image { width: w, height: h, rgba }
}

#[test]
fn every_showcase_state_renders_at_1080p() {
    let out = std::env::var_os("LARP_SHOWCASE_SHOTS").map(PathBuf::from);
    if let Some(dir) = &out {
        std::fs::create_dir_all(dir).unwrap();
    }
    let spec = OutputSpec::new(W, H, 1);
    for (tag, bright) in [("light", true), ("dark", false)] {
        let backdrop = scene(bright);
        let mut text = TextSystem::new();
        let frames = showcase::frames(spec, &mut text).unwrap();
        assert_eq!(frames.len(), showcase::NAMES.len());
        for (name, packet) in &frames {
            let img = render(packet, &backdrop, text.atlas().pixels(), ATLAS_SIZE, UiParams::default());
            assert_ne!(img.rgba, backdrop.rgba, "{name}: nothing drawn");
            if let Some(dir) = &out {
                let file = name.replace("_4k.png", &format!("_1080p_{tag}.png"));
                larp_ui::soft::write_png(&img, &dir.join(file)).unwrap();
            }
        }
    }
    if let Some(dir) = &out {
        let (w, h) = (3840, 2160);
        let backdrop = scene_sized(false, w, h);
        let mut text = TextSystem::new();
        let frames = showcase::frames(OutputSpec::new(w, h, 1), &mut text).unwrap();
        for (name, packet) in &frames {
            let img = render(packet, &backdrop, text.atlas().pixels(), ATLAS_SIZE, UiParams::default());
            larp_ui::soft::write_png(&img, &dir.join(name)).unwrap();
        }
    }
}
