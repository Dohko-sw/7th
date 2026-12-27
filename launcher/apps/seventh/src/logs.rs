//! The Logs screen: a tail of `logs/play.log.err`, and the engine's minute
//! lines (`vram_minute_summary`, `cpu_minute_summary`) parsed into two
//! sparklines and a last-minute detail.
use crate::theme;
use egui_phosphor::regular as ph;
use eframe::egui::{self, Color32, Stroke};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::Path,
    time::{Duration, Instant},
};

const TAIL_BYTES: u64 = 3 << 20;
const SHOWN_LINES: usize = 400;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VramMinute {
    pub when: String,
    pub used_mib: f32,
    pub budget_mib: f32,
    pub layer_free_card_mib: f32,
    pub spare_released_tex_mib: f32,
    pub spare_released_heaps_mib: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CpuMinute {
    pub when: String,
    pub cores: f32,
    pub threads: u32,
    pub top: Vec<(String, u64)>,
}

/// `key=value` pairs after the summary token; a value in double quotes may
/// hold spaces.
pub fn fields(line: &str, marker: &str) -> Vec<(String, String)> {
    let Some(at) = line.find(marker) else {
        return vec![];
    };
    let rest = &line[at + marker.len()..];
    let mut out = vec![];
    let mut chars = rest.chars().peekable();
    loop {
        while matches!(chars.peek(), Some(c) if c.is_whitespace()) {
            chars.next();
        }
        let mut key = String::new();
        while let Some(&c) = chars.peek() {
            if c == '=' || c.is_whitespace() {
                break;
            }
            key.push(c);
            chars.next();
        }
        if key.is_empty() {
            break;
        }
        if chars.next() != Some('=') {
            break;
        }
        let mut value = String::new();
        if chars.peek() == Some(&'"') {
            chars.next();
            for c in chars.by_ref() {
                if c == '"' {
                    break;
                }
                value.push(c);
            }
        } else {
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() {
                    break;
                }
                value.push(c);
                chars.next();
            }
        }
        out.push((key, value));
    }
    out
}

fn num(fields: &[(String, String)], key: &str) -> f32 {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .and_then(|(_, v)| v.split('/').next())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0)
}

fn text<'a>(fields: &'a [(String, String)], key: &str) -> &'a str {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .map_or("", |(_, v)| v.as_str())
}

/// `HH:MM:SS` of a tracing line's leading RFC 3339 timestamp.
fn clock(line: &str) -> String {
    line.split_whitespace()
        .next()
        .and_then(|t| t.split('T').nth(1))
        .map(|t| t.chars().take(8).collect())
        .unwrap_or_default()
}

pub fn parse_vram(line: &str) -> Option<VramMinute> {
    if !line.contains("vram_minute_summary") {
        return None;
    }
    let f = fields(line, "vram_minute_summary");
    Some(VramMinute {
        when: clock(line),
        used_mib: num(&f, "local_usage_mib"),
        budget_mib: num(&f, "local_budget_mib"),
        layer_free_card_mib: num(&f, "layer_free_card_mib"),
        spare_released_tex_mib: num(&f, "spare_released_tex_mib"),
        spare_released_heaps_mib: num(&f, "spare_released_heaps_mib"),
    })
}

pub fn parse_cpu(line: &str) -> Option<CpuMinute> {
    if !line.contains("cpu_minute_summary") {
        return None;
    }
    let f = fields(line, "cpu_minute_summary");
    let top = text(&f, "top")
        .split_whitespace()
        .filter_map(|pair| {
            let (name, ms) = pair.rsplit_once('=')?;
            Some((name.to_string(), ms.parse().ok()?))
        })
        .collect();
    Some(CpuMinute {
        when: clock(line),
        cores: num(&f, "process_cores"),
        threads: num(&f, "threads") as u32,
        top,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Problems,
    Telemetry,
}

impl Filter {
    fn keeps(self, line: &str) -> bool {
        match self {
            Self::All => true,
            Self::Problems => line.contains(" WARN ") || line.contains(" ERROR "),
            Self::Telemetry => line.contains("_minute_summary") || line.contains("frame_time"),
        }
    }
}

pub struct View {
    pub filter: Filter,
    lines: Vec<String>,
    pub vram: Vec<VramMinute>,
    pub cpu: Vec<CpuMinute>,
    seen_len: u64,
    next_read: Instant,
    pub source: String,
}

impl Default for View {
    fn default() -> Self {
        Self {
            filter: Filter::All,
            lines: vec![],
            vram: vec![],
            cpu: vec![],
            seen_len: u64::MAX,
            next_read: Instant::now(),
            source: "logs/play.log.err".into(),
        }
    }
}

impl View {
    /// Re-read the tail when the file grew or shrank, at most once a second.
    pub fn refresh(&mut self, root: &Path, force: bool) {
        let now = Instant::now();
        if !force && now < self.next_read {
            return;
        }
        self.next_read = now + Duration::from_secs(1);
        let path = root.join(&self.source);
        let len = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if len == self.seen_len && !force {
            return;
        }
        self.seen_len = len;
        let text = read_tail(&path, TAIL_BYTES).unwrap_or_default();
        self.lines = text.lines().map(str::to_owned).collect();
        self.vram = self.lines.iter().filter_map(|l| parse_vram(l)).collect();
        self.cpu = self.lines.iter().filter_map(|l| parse_cpu(l)).collect();
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, root: &Path) {
        self.refresh(root, false);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(ph::FILE_TEXT).size(26.0).color(theme::ACCENT));
            ui.label(egui::RichText::new("Logs").size(26.0).family(theme::bold()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(format!("{} Rafraîchir", ph::ARROWS_CLOCKWISE)).clicked() {
                    self.refresh(root, true);
                }
                ui.selectable_value(&mut self.filter, Filter::Telemetry, "Télémétrie");
                ui.selectable_value(&mut self.filter, Filter::Problems, "Problèmes");
                ui.selectable_value(&mut self.filter, Filter::All, "Tout");
                egui::ComboBox::from_id_salt("log-source")
                    .selected_text(self.source.as_str())
                    .show_ui(ui, |ui| {
                        for s in ["logs/play.log.err", "logs/play.log", "logs/launcher.log"] {
                            if ui.selectable_value(&mut self.source, s.into(), s).clicked() {
                                self.seen_len = u64::MAX;
                            }
                        }
                    });
            });
        });
        ui.add_space(6.0);
        ui.columns(2, |cols| {
            theme::card().show(&mut cols[0], |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::icon(ph::GRAPHICS_CARD, 20.0, theme::VRAM));
                    ui.label(egui::RichText::new("VRAM de la carte, par minute").family(theme::semibold()));
                });
                let last = self.vram.last().cloned();
                match &last {
                    Some(v) => theme::muted(
                        ui,
                        &format!(
                            "{} · {:.0} / {:.0} Mio en usage · {:.0} Mio libres dans les tas · rendus: textures {:.0} Mio, tas {:.0} Mio",
                            v.when,
                            v.used_mib,
                            v.budget_mib,
                            v.layer_free_card_mib,
                            v.spare_released_tex_mib,
                            v.spare_released_heaps_mib
                        ),
                    ),
                    None => theme::muted(ui, "Aucune ligne vram_minute_summary dans ce fichier."),
                }
                let max = last.as_ref().map_or(0.0, |v| v.budget_mib).max(1.0);
                let used: Vec<f32> = self.vram.iter().map(|v| v.used_mib).collect();
                let free: Vec<f32> = self.vram.iter().map(|v| v.layer_free_card_mib).collect();
                sparkline(ui, &[(&used, theme::VRAM), (&free, theme::WARN)], max, 90.0);
                theme::muted(ui, "bleu: en usage · jaune: espace libre retenu dans les tas");
            });
            theme::card().show(&mut cols[1], |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::icon(ph::CPU, 20.0, theme::ACCENT));
                    ui.label(egui::RichText::new("CPU du processus, par minute").family(theme::semibold()));
                });
                match self.cpu.last() {
                    Some(c) => {
                        theme::muted(
                            ui,
                            &format!("{} · {:.2} cœurs occupés · {} threads", c.when, c.cores, c.threads),
                        );
                    }
                    None => theme::muted(ui, "Aucune ligne cpu_minute_summary dans ce fichier."),
                }
                let cores: Vec<f32> = self.cpu.iter().map(|c| c.cores).collect();
                let top = cores.iter().cloned().fold(1.0f32, f32::max).ceil();
                sparkline(ui, &[(&cores, theme::ACCENT)], top, 90.0);
                if let Some(c) = self.cpu.last() {
                    let line = c
                        .top
                        .iter()
                        .take(6)
                        .map(|(n, ms)| format!("{n} {:.1}s", *ms as f32 / 1000.0))
                        .collect::<Vec<_>>()
                        .join(" · ");
                    theme::muted(ui, &format!("Threads les plus actifs: {line}"));
                }
            });
        });
        ui.add_space(6.0);
        let shown: Vec<&String> = self
            .lines
            .iter()
            .filter(|l| self.filter.keeps(l))
            .rev()
            .take(SHOWN_LINES)
            .collect();
        theme::muted(
            ui,
            &format!("{} lignes affichées sur {} lues (fin du fichier).", shown.len(), self.lines.len()),
        );
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for line in shown.into_iter().rev() {
                    let color = if line.contains(" ERROR ") {
                        theme::BAD
                    } else if line.contains(" WARN ") {
                        theme::WARN
                    } else if line.contains("_minute_summary") {
                        theme::VRAM
                    } else {
                        theme::MUTED
                    };
                    ui.label(egui::RichText::new(line).monospace().size(12.0).color(color));
                }
            });
    }
}

fn read_tail(path: &Path, most: u64) -> Option<String> {
    let mut f = fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    if len > most {
        f.seek(SeekFrom::Start(len - most)).ok()?;
    }
    let mut buf = Vec::with_capacity(len.min(most) as usize);
    f.read_to_end(&mut buf).ok()?;
    let mut text = String::from_utf8_lossy(&buf).into_owned();
    if len > most && let Some(nl) = text.find('\n') {
        text.drain(..=nl);
    }
    Some(text)
}

/// Several series on one strip, each scaled to `max`.
fn sparkline(ui: &mut egui::Ui, series: &[(&[f32], Color32)], max: f32, height: f32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, egui::CornerRadius::same(6), theme::BG);
    for frac in [0.25, 0.5, 0.75] {
        let y = rect.bottom() - rect.height() * frac;
        p.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(1.0, theme::CARD_EDGE),
        );
    }
    for (values, color) in series {
        if values.len() < 2 {
            if let Some(v) = values.first() {
                let y = rect.bottom() - (v / max).clamp(0.0, 1.0) * (rect.height() - 4.0) - 2.0;
                p.circle_filled(egui::pos2(rect.left() + 4.0, y), 3.0, *color);
            }
            continue;
        }
        let step = (rect.width() - 8.0) / (values.len() - 1) as f32;
        let points: Vec<egui::Pos2> = values
            .iter()
            .enumerate()
            .map(|(i, v)| {
                egui::pos2(
                    rect.left() + 4.0 + step * i as f32,
                    rect.bottom() - (v / max).clamp(0.0, 1.0) * (rect.height() - 4.0) - 2.0,
                )
            })
            .collect();
        p.add(egui::Shape::line(points, Stroke::new(2.0, *color)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VRAM: &str = "2026-12-26T05:55:23.797081Z  INFO vram_telemetry: vram_minute_summary elapsed_ms=60159 uma=false local_accounted_mib=854.000 local_usage_mib=1819.438 local_budget_mib=15227.000 copies_used_mib=146.875/56.750 layer_free_card_mib=12.500 spare_released_tex_mib=0.000 spare_released_heaps_mib=128.000";
    const CPU: &str = "2026-12-26T06:10:00.000000Z  INFO cpu_telemetry: cpu_minute_summary elapsed_ms=60002 process_cores=3.41 user_ms=180000 kernel_ms=24600 threads=112 named_ms=150000 unnamed_ms=54600 top=\"larp-present=42000 tid1234=30100 larp-sub-0=12000\"";

    #[test]
    fn minute_lines_parse_into_samples() {
        let v = parse_vram(VRAM).unwrap();
        assert_eq!(v.when, "05:55:23");
        assert_eq!(v.used_mib, 1819.438);
        assert_eq!(v.budget_mib, 15227.0);
        assert_eq!(v.layer_free_card_mib, 12.5);
        assert_eq!(v.spare_released_heaps_mib, 128.0);
        let c = parse_cpu(CPU).unwrap();
        assert_eq!(c.when, "06:10:00");
        assert_eq!(c.cores, 3.41);
        assert_eq!(c.threads, 112);
        assert_eq!(c.top[0], ("larp-present".into(), 42000));
        assert_eq!(c.top.len(), 3);
        assert!(parse_vram(CPU).is_none());
        assert!(parse_cpu("plain line").is_none());
    }

    #[test]
    fn the_slash_pairs_keep_their_first_number() {
        let f = fields(VRAM, "vram_minute_summary");
        assert_eq!(num(&f, "copies_used_mib"), 146.875);
        assert_eq!(num(&f, "missing"), 0.0);
    }
}
