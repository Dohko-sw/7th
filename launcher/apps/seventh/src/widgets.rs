//! The launcher's own controls, drawn by hand so every screen reads the
//! same: a switch instead of a check box, a segmented choice for a few
//! options, a stepped slider for a list of values, a menu for long lists.
//! All of them return `Some(new value)` only when the user changed it.
use crate::theme;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Sense, Stroke, Vec2};

/// A switch: a pill with a knob that slides to the right when on.
pub fn switch(ui: &mut egui::Ui, id: egui::Id, on: bool) -> Option<bool> {
    let size = Vec2::new(46.0, 26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let t = ui.ctx().animate_bool_with_time(id, on, 0.12);
    let fill = lerp_color(theme::FIELD_SOLID, theme::ACCENT, t);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(13), fill);
    if response.hovered() {
        p.rect_stroke(
            rect,
            CornerRadius::same(13),
            Stroke::new(1.0, Color32::from_white_alpha(60)),
            egui::StrokeKind::Inside,
        );
    }
    let knob_x = egui::lerp(rect.left() + 13.0..=rect.right() - 13.0, t);
    p.circle_filled(egui::pos2(knob_x, rect.center().y), 9.5, Color32::WHITE);
    response.clicked().then_some(!on)
}

/// A row of pills; the picked one is filled with the accent. `options` are
/// (token written to the file, label shown).
pub fn segmented(ui: &mut egui::Ui, options: &[(&str, String)], picked: &str) -> Option<String> {
    let mut out = None;
    let font = FontId::new(13.5, theme::semibold());
    let pad = Vec2::new(14.0, 7.0);
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, label)| {
            ui.painter()
                .layout_no_wrap(label.clone(), font.clone(), Color32::WHITE)
                .size()
                .x
                + pad.x * 2.0
        })
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + 4.0 * 2.0;
    let height = 32.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total, height), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(16), theme::FIELD_SOLID);
    let mut x = rect.left() + 4.0;
    for ((token, label), w) in options.iter().zip(widths) {
        let cell =
            egui::Rect::from_min_size(egui::pos2(x, rect.top() + 4.0), Vec2::new(w, height - 8.0));
        let response = ui.interact(cell, ui.scope_id().with(("seg", *token)), Sense::click());
        let selected = token.eq_ignore_ascii_case(picked);
        if selected {
            ui.painter()
                .rect_filled(cell, CornerRadius::same(12), theme::ACCENT);
        } else if response.hovered() {
            ui.painter()
                .rect_filled(cell, CornerRadius::same(12), Color32::from_white_alpha(14));
        }
        ui.painter().text(
            cell.center(),
            Align2::CENTER_CENTER,
            label,
            font.clone(),
            if selected {
                Color32::WHITE
            } else {
                theme::MUTED
            },
        );
        if response.clicked() && !selected {
            out = Some((*token).to_string());
        }
        x += w;
    }
    out
}

/// A slider over the indexes of `labels`, the current label shown in a
/// plate on its right. Returns the new index.
pub fn stepped(ui: &mut egui::Ui, id: egui::Id, labels: &[String], index: usize) -> Option<usize> {
    let n = labels.len();
    if n < 2 {
        return None;
    }
    let mut i = index.min(n - 1) as f32;
    // Rows lay their control out right to left: allocated first, the
    // value plate sits at the right of the slider.
    let plate = plate_rect(ui, labels.iter().map(String::len).max().unwrap_or(1));
    let width = 190.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click_and_drag());
    let track = egui::Rect::from_center_size(rect.center(), Vec2::new(width - 16.0, 6.0));
    let step_x = |k: f32| egui::lerp(track.left()..=track.right(), k / (n - 1) as f32);
    if (response.dragged() || response.clicked()) && response.interact_pointer_pos().is_some() {
        let px = response.interact_pointer_pos().map_or(0.0, |p| p.x);
        let k = ((px - track.left()) / track.width() * (n - 1) as f32)
            .round()
            .clamp(0.0, (n - 1) as f32);
        i = k;
    }
    let p = ui.painter();
    p.rect_filled(track, CornerRadius::same(3), theme::FIELD_SOLID);
    let filled = egui::Rect::from_min_max(track.min, egui::pos2(step_x(i), track.max.y));
    p.rect_filled(filled, CornerRadius::same(3), theme::ACCENT);
    for k in 0..n {
        let c = egui::pos2(step_x(k as f32), track.center().y);
        p.circle_filled(
            c,
            2.0,
            if (k as f32) <= i {
                Color32::WHITE
            } else {
                Color32::from_white_alpha(70)
            },
        );
    }
    let knob = egui::pos2(step_x(i), track.center().y);
    p.circle_filled(knob, 9.0, Color32::WHITE);
    if response.hovered() || response.dragged() {
        p.circle_stroke(knob, 11.0, Stroke::new(2.0, theme::ACCENT));
    }
    let _ = id;
    paint_plate(ui, plate, &labels[i as usize]);
    let new = i as usize;
    (new != index && (response.drag_stopped() || response.clicked() || response.dragged()))
        .then_some(new)
}

/// A slider over an integer range with a plate showing the value and unit;
/// `0 = auto` texts are the caller's. Returns the new value when the drag
/// ends or on a click.
pub fn range(
    ui: &mut egui::Ui,
    id: egui::Id,
    min: i64,
    max: i64,
    step: i64,
    unit: &str,
    value: i64,
) -> Option<i64> {
    let mut v = value.clamp(min, max);
    let before = v;
    let plate = plate_rect(ui, format!("{max} {unit}").len());
    ui.spacing_mut().slider_width = 190.0;
    let response = ui.add(
        egui::Slider::new(&mut v, min..=max)
            .step_by(step.max(1) as f64)
            .show_value(false)
            .trailing_fill(true),
    );
    let text = if unit.is_empty() {
        v.to_string()
    } else {
        format!("{v} {unit}")
    };
    paint_plate(ui, plate, &text);
    let _ = id;
    (v != before && (response.drag_stopped() || response.changed() && !response.dragged()))
        .then_some(v)
}

/// A number the user types, for ranges too wide for a slider.
pub fn number(ui: &mut egui::Ui, min: i64, max: i64, unit: &str, value: i64) -> Option<i64> {
    let mut v = value;
    let response = ui.add(
        egui::DragValue::new(&mut v)
            .range(min..=max)
            .speed(16.0)
            .suffix(if unit.is_empty() {
                String::new()
            } else {
                format!(" {unit}")
            }),
    );
    (v != value
        && (response.drag_stopped()
            || response.lost_focus()
            || response.changed() && !response.dragged()))
    .then_some(v)
}

/// A drop-down for long lists. `options` are (token, label).
pub fn menu(
    ui: &mut egui::Ui,
    id: egui::Id,
    options: &[(&str, String)],
    picked: &str,
) -> Option<String> {
    let shown = options
        .iter()
        .find(|(t, _)| t.eq_ignore_ascii_case(picked))
        .map_or_else(|| picked.to_string(), |(_, l)| l.clone());
    let mut out = None;
    egui::ComboBox::from_id_salt(id)
        .selected_text(egui::RichText::new(shown).family(theme::semibold()))
        .width(200.0)
        .show_ui(ui, |ui| {
            for (token, label) in options {
                let selected = token.eq_ignore_ascii_case(picked);
                if ui.selectable_label(selected, label).clicked() && !selected {
                    out = Some((*token).to_string());
                }
            }
        });
    out
}

/// The plate that shows a slider's current value: room for `chars`
/// characters, allocated now and painted once the value is known.
fn plate_rect(ui: &mut egui::Ui, chars: usize) -> egui::Rect {
    let w = (chars as f32 * 8.5 + 20.0).max(52.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::hover());
    rect
}

fn paint_plate(ui: &egui::Ui, rect: egui::Rect, text: &str) {
    let font = FontId::new(13.0, theme::semibold());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(8), theme::FIELD_SOLID);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font,
        Color32::WHITE,
    );
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}
