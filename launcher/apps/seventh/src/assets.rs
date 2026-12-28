//! Bundled pictures (see `assets/CREDITS.md`): one night photo, blurred,
//! for the window backdrop, and the logo. A `hero.jpg` next to the launcher
//! replaces the photo.
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::path::Path;

pub struct Tex {
    pub handle: TextureHandle,
    pub size: egui::Vec2,
}

impl Tex {
    pub fn image(&self) -> egui::Image<'static> {
        egui::Image::from_texture(egui::load::SizedTexture::new(self.handle.id(), self.size))
    }
}

pub struct Assets {
    pub backdrop: Option<Tex>,
    /// The 7th logo alone, on nothing (`assets/images/logo-7th.png`), for
    /// the sidebar's head.
    pub logo: Option<Tex>,
}

const BACKDROP: &[u8] = include_bytes!("../assets/images/hero-4.jpg");
const LOGO: &[u8] = include_bytes!("../assets/images/logo-7th.png");
/// The logo is painted at about 60 px: 192 px keeps its edges clean on a
/// high-DPI screen without carrying the 1024 px original.
const LOGO_PX: u32 = 192;

fn decode(bytes: &[u8]) -> Option<image::RgbaImage> {
    image::load_from_memory(bytes).ok().map(|img| img.to_rgba8())
}

fn upload(ctx: &egui::Context, name: &str, img: &image::RgbaImage) -> Tex {
    let (w, h) = img.dimensions();
    let color = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
    Tex {
        handle: ctx.load_texture(name, color, TextureOptions::LINEAR),
        size: egui::vec2(w as f32, h as f32),
    }
}

/// A heavily downscaled, blurred, darkened copy: stretched back over the
/// window with linear filtering it reads as a frosted backdrop.
fn backdrop(img: &image::RgbaImage) -> image::RgbaImage {
    let small = image::imageops::resize(img, 96, 54, image::imageops::FilterType::Triangle);
    let mut blurred = image::imageops::blur(&small, 3.0);
    for px in blurred.pixels_mut() {
        px.0[0] = (px.0[0] as f32 * 0.55) as u8;
        px.0[1] = (px.0[1] as f32 * 0.55) as u8;
        px.0[2] = (px.0[2] as f32 * 0.60) as u8;
    }
    blurred
}

impl Assets {
    pub fn load(ctx: &egui::Context, root: &Path) -> Self {
        let source = std::fs::read(root.join("hero.jpg"))
            .ok()
            .and_then(|b| decode(&b))
            .or_else(|| decode(BACKDROP));
        let backdrop = source.map(|img| upload(ctx, "backdrop", &backdrop(&img)));
        let logo = decode(LOGO).map(|img| {
            let small = image::imageops::resize(&img, LOGO_PX, LOGO_PX, image::imageops::FilterType::Lanczos3);
            upload(ctx, "logo", &small)
        });
        Self { backdrop, logo }
    }
}

/// A picture read from the disk.
pub fn picture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<Tex> {
    decode(bytes).map(|img| upload(ctx, name, &img))
}

/// Paint `tex` covering `rect` like CSS `object-fit: cover`, with rounded
/// corners.
pub fn cover(ui: &egui::Ui, tex: &Tex, rect: egui::Rect, radius: u8, tint: egui::Color32) {
    let scale = (rect.width() / tex.size.x).max(rect.height() / tex.size.y);
    let shown = egui::vec2(rect.width() / (tex.size.x * scale), rect.height() / (tex.size.y * scale));
    let uv = egui::Rect::from_center_size(egui::pos2(0.5, 0.5), shown);
    tex.image()
        .uv(uv)
        .corner_radius(egui::CornerRadius::same(radius))
        .tint(tint)
        .paint_at(ui, rect);
}
