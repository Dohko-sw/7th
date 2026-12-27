//! Visuals: black, white and blue; Poppins for the text, Phosphor for the
//! icons; the shared card and chip shapes.
use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke};
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(8, 10, 14);
pub const PANEL: Color32 = Color32::from_rgba_premultiplied(10, 12, 18, 215);
pub const CARD: Color32 = Color32::from_rgba_premultiplied(22, 26, 35, 225);
pub const CARD_SOLID: Color32 = Color32::from_rgb(22, 26, 35);
pub const CARD_EDGE: Color32 = Color32::from_rgba_premultiplied(18, 18, 18, 18);
pub const FIELD: Color32 = Color32::from_rgba_premultiplied(14, 14, 14, 14);
/// The opaque field colour, for controls painted by hand over a card.
pub const FIELD_SOLID: Color32 = Color32::from_rgb(34, 39, 50);
pub const ACCENT: Color32 = Color32::from_rgb(61, 139, 255);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(30, 76, 143);
pub const TEXT: Color32 = Color32::from_rgb(242, 244, 248);
pub const MUTED: Color32 = Color32::from_rgb(154, 163, 178);
pub const OK: Color32 = Color32::from_rgb(96, 205, 130);
pub const WARN: Color32 = Color32::from_rgb(240, 190, 80);
pub const BAD: Color32 = Color32::from_rgb(240, 95, 95);
/// A quieter red for a figure that got worse, next to `ACCENT` for better.
pub const BAD_MUTED: Color32 = Color32::from_rgb(205, 110, 110);
pub const VRAM: Color32 = Color32::from_rgb(90, 170, 255);

pub const SEMIBOLD: &str = "poppins-semibold";
pub const BOLD: &str = "poppins-bold";

pub fn semibold() -> FontFamily {
    FontFamily::Name(SEMIBOLD.into())
}

pub fn bold() -> FontFamily {
    FontFamily::Name(BOLD.into())
}

fn fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        ("poppins", &include_bytes!("../assets/fonts/Poppins-Regular.ttf")[..]),
        ("poppins-medium", &include_bytes!("../assets/fonts/Poppins-Medium.ttf")[..]),
        (SEMIBOLD, &include_bytes!("../assets/fonts/Poppins-SemiBold.ttf")[..]),
        (BOLD, &include_bytes!("../assets/fonts/Poppins-Bold.ttf")[..]),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(egui::FontData::from_static(bytes)));
    }
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "poppins".to_owned());
    for family in [SEMIBOLD, BOLD] {
        fonts
            .families
            .insert(FontFamily::Name(family.into()), vec![family.to_owned()]);
    }
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    // The icon font also backs the heavier families, so an icon inside a
    // bold title still renders.
    if let Some(phosphor) = fonts
        .families
        .get(&FontFamily::Proportional)
        .and_then(|list| list.iter().find(|n| n.contains("phosphor")).cloned())
    {
        for family in [SEMIBOLD, BOLD] {
            if let Some(list) = fonts.families.get_mut(&FontFamily::Name(family.into())) {
                list.push(phosphor.clone());
            }
        }
    }
    fonts
}

pub fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = CARD_SOLID;
    v.extreme_bg_color = FIELD;
    v.faint_bg_color = Color32::from_white_alpha(8);
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT_DIM;
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.hyperlink_color = ACCENT;
    v.text_edit_bg_color = Some(FIELD);
    v.widgets.noninteractive.bg_fill = CARD_SOLID;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, CARD_EDGE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.bg_fill = FIELD;
    v.widgets.inactive.weak_bg_fill = FIELD;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.hovered.bg_fill = Color32::from_white_alpha(30);
    v.widgets.hovered.weak_bg_fill = Color32::from_white_alpha(30);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.active.bg_fill = ACCENT_DIM;
    v.widgets.active.weak_bg_fill = ACCENT_DIM;
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.open.bg_fill = Color32::from_white_alpha(24);
    v.widgets.open.weak_bg_fill = Color32::from_white_alpha(24);
    v.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(8);
    }
    v.window_corner_radius = CornerRadius::same(14);
    v.menu_corner_radius = CornerRadius::same(10);
    v.slider_trailing_fill = true;
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        s.spacing.button_padding = egui::vec2(14.0, 7.0);
        s.spacing.slider_width = 220.0;
        s.spacing.combo_width = 180.0;
        s.text_styles.insert(egui::TextStyle::Body, FontId::new(15.0, FontFamily::Proportional));
        s.text_styles.insert(egui::TextStyle::Button, FontId::new(15.0, FontFamily::Proportional));
        s.text_styles.insert(egui::TextStyle::Small, FontId::new(12.5, FontFamily::Proportional));
        s.text_styles.insert(egui::TextStyle::Heading, FontId::new(22.0, bold()));
        s.text_styles.insert(egui::TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace));
    });
}

pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, CARD_EDGE))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(egui::Margin::same(18))
}

/// A screen header: icon, title, and a muted line under it.
pub fn header(ui: &mut egui::Ui, icon_name: &str, text: &str, sub: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(icon_name).size(26.0).color(ACCENT));
        ui.label(egui::RichText::new(text).size(26.0).family(bold()));
    });
    if !sub.is_empty() {
        ui.label(egui::RichText::new(sub).color(MUTED));
    }
    ui.add_space(8.0);
}

pub fn section(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(17.0).family(semibold()));
}

pub fn muted(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).color(MUTED));
}

pub fn icon(name: &str, size: f32, color: Color32) -> egui::RichText {
    egui::RichText::new(name).size(size).color(color)
}

/// The taskbar icon: the round 7th logo (`assets/images/logo-7th-round.png`,
/// 256 px, transparent outside the disc; `examples/make_icon.rs` makes it
/// and the `.ico` from the logo pack).
pub fn window_icon() -> egui::IconData {
    const BYTES: &[u8] = include_bytes!("../assets/images/logo-7th-round.png");
    const W: u32 = 256;
    match image::load_from_memory(BYTES) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            egui::IconData { rgba: rgba.into_raw(), width: w, height: h }
        }
        Err(_) => egui::IconData { rgba: vec![0; (W * W * 4) as usize], width: W, height: W },
    }
}
