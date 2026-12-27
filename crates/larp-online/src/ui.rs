//! The overlay: a connection badge and the chat bottom left, name tags over the other players.
//! Painted through `larp_ui`'s [`Painter`] by the in-game overlay's pass (the engine registers
//! [`paint`] and [`active`] with `larp_ingame_ui::ext`); keys come through [`on_keys`] (the
//! GameInput poll: virtual keys held) and typed characters through [`on_char`] (`WM_CHAR`).
//!
//! Chat: `T` opens the line, Enter sends, Esc cancels, Backspace erases; while the line is open
//! every key is swallowed before the game sees it.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use larp_ui::primitives::Rect;
use larp_ui::theme::{Rgba, ty, vd};
use larp_ui::views::Painter;

use crate::net::{ChatLine, ConnState};

/// The title's camera, as the engine reads it: rows right, up, back and position (a point of the
/// camera's space times the matrix is the point in the world), vertical field of view in degrees
/// and the aspect of the output.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraPose {
    pub matrix: [[f32; 4]; 4],
    pub fov_degrees: f32,
    pub aspect: f32,
}

/// A chat line is shown this long after it arrived.
pub const CHAT_SHOWN_MS: u64 = 20_000;
pub const CHAT_LINES: usize = 8;
/// Name tags beyond this are not drawn.
pub const TAG_RANGE_M: f32 = 150.0;
/// The most characters in one chat line typed.
const INPUT_MAX: usize = 200;
/// The character of the key that opened the line, arriving right after, is not typed.
const OPEN_ECHO_MS: u64 = 250;

const VK_T: u8 = 0x54;
const VK_RETURN: u8 = 0x0D;
const VK_ESCAPE: u8 = 0x1B;
const VK_BACK: u8 = 0x08;

static CAMERA: OnceLock<fn() -> Option<CameraPose>> = OnceLock::new();

/// Sets what reads the title's camera (the engine's `latest_camera`).
pub fn set_camera_source(f: fn() -> Option<CameraPose>) {
    let _ = CAMERA.set(f);
}

#[derive(Debug, Default)]
pub struct Chat {
    pub open: bool,
    pub input: String,
    opened_at: u64,
    held: Vec<u8>,
}

/// What one key edge does.
#[derive(Debug, PartialEq)]
pub enum Act {
    None,
    Open,
    Send(String),
    Cancel,
}

impl Chat {
    /// The keys held now (virtual-key codes). Returns the action of the edges seen, and whether
    /// the keys are to be swallowed (the line is open).
    pub fn keys(&mut self, down: &[u8], now: u64) -> (Act, bool) {
        let mut act = Act::None;
        for &vk in down {
            if self.held.contains(&vk) {
                continue;
            }
            match (self.open, vk) {
                (false, VK_T) => {
                    self.open = true;
                    self.input.clear();
                    self.opened_at = now;
                    act = Act::Open;
                }
                (true, VK_RETURN) => {
                    let text = std::mem::take(&mut self.input);
                    self.open = false;
                    let text = text.trim().to_string();
                    act = if text.is_empty() { Act::Cancel } else { Act::Send(text) };
                }
                (true, VK_ESCAPE) => {
                    self.open = false;
                    self.input.clear();
                    act = Act::Cancel;
                }
                (true, VK_BACK) => {
                    self.input.pop();
                }
                _ => {}
            }
        }
        self.held = down.to_vec();
        (act, self.open)
    }

    /// A typed character (`WM_CHAR`). Returns whether it was taken.
    pub fn char(&mut self, c: u32, now: u64) -> bool {
        if !self.open {
            return false;
        }
        let Some(ch) = char::from_u32(c) else { return true };
        if ch.is_control() {
            return true;
        }
        if (ch == 't' || ch == 'T') && self.input.is_empty() && now.saturating_sub(self.opened_at) < OPEN_ECHO_MS {
            return true;
        }
        if self.input.len() + ch.len_utf8() <= INPUT_MAX {
            self.input.push(ch);
        }
        true
    }
}

static CHAT: Mutex<Chat> = Mutex::new(Chat { open: false, input: String::new(), opened_at: 0, held: Vec::new() });

fn chat() -> std::sync::MutexGuard<'static, Chat> {
    CHAT.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn reset() {
    *chat() = Chat::default();
}

/// Whether the overlay has something to draw: the client is installed.
pub fn active() -> bool {
    crate::active() || crate::shared().is_some()
}

pub fn chat_open() -> bool {
    chat().open
}

/// The keys held this poll (virtual-key codes). `true`: the chat line is open and the keys are
/// not the game's.
pub fn on_keys(down: &[u8]) -> bool {
    if !active() {
        return false;
    }
    let (act, open) = chat().keys(down, crate::now_ms());
    if let Act::Send(text) = act {
        crate::send(crate::net::Outgoing::Say(text));
    }
    open
}

/// A typed character (`WM_CHAR`'s `wParam`). `true`: taken by the chat line.
pub fn on_char(c: u32) -> bool {
    if !active() {
        return false;
    }
    chat().char(c, crate::now_ms())
}

/// World to screen: the normalised position (0..1 from the top left) of `world`, or `None` when it
/// is behind the camera.
pub fn world_to_screen(cam: &CameraPose, world: [f32; 3]) -> Option<(f32, f32)> {
    let m = &cam.matrix;
    let d = [world[0] - m[3][0], world[1] - m[3][1], world[2] - m[3][2]];
    let dot = |r: &[f32; 4]| d[0] * r[0] + d[1] * r[1] + d[2] * r[2];
    let x = dot(&m[0]);
    let y = dot(&m[1]);
    // The camera looks along minus its "back" row.
    let depth = -dot(&m[2]);
    if depth <= 0.05 || !depth.is_finite() {
        return None;
    }
    let f = 1.0 / (cam.fov_degrees.to_radians() * 0.5).tan();
    let aspect = if cam.aspect > 0.1 && cam.aspect.is_finite() { cam.aspect } else { 16.0 / 9.0 };
    let nx = x * f / aspect / depth;
    let ny = y * f / depth;
    if !nx.is_finite() || !ny.is_finite() {
        return None;
    }
    Some((nx * 0.5 + 0.5, 0.5 - ny * 0.5))
}

/// The connection badge's text and colour.
pub fn badge(state: &ConnState, rtt_ms: Option<u64>, players: usize, socket_error: Option<&str>) -> (String, Rgba) {
    match state {
        ConnState::Welcomed { .. } => {
            let ping = rtt_ms.map_or("- ms".to_string(), |r| format!("{r} ms"));
            let p = if players == 1 { "1 player".to_string() } else { format!("{players} players") };
            (format!("7th online · {ping} · {p} near"), vd::STATUS_SUCCESS)
        }
        ConnState::Connecting => match socket_error {
            Some(e) => (format!("7th online · no socket: {e}"), vd::STATUS_DANGER),
            None => ("7th online · connecting".to_string(), vd::STATUS_WARNING),
        },
        ConnState::Refused(why) => (format!("7th online · refused: {why}"), vd::STATUS_DANGER),
        ConnState::Lost => ("7th online · connection lost, retrying".to_string(), vd::STATUS_WARNING),
    }
}

/// The lines of the chat panel, oldest first: `(name, text, age in ms)`.
pub fn chat_lines(chat: &VecDeque<ChatLine>, now: u64) -> Vec<(String, String)> {
    chat.iter()
        .rev()
        .filter(|l| now.saturating_sub(l.at) < CHAT_SHOWN_MS)
        .take(CHAT_LINES)
        .map(|l| (l.from.clone(), l.text.clone()))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

/// A snapshot of everything the overlay draws, for the log and the tests.
pub fn overlay_lines() -> Vec<(String, Rgba)> {
    let Some(shared) = crate::shared() else { return Vec::new() };
    let now = crate::now_ms();
    let sh = shared.lock().unwrap_or_else(|e| e.into_inner());
    let mut out = Vec::new();
    for (from, text) in chat_lines(&sh.chat, now) {
        out.push((format!("{from}: {text}"), vd::TEXT_PRIMARY));
    }
    let players = sh.players_near(None, TAG_RANGE_M, sh.server_now(now));
    let (text, color) = badge(&sh.state, sh.rtt_ms, players, sh.socket_error.as_deref());
    out.push((text, color));
    out
}

const PLATE: Rgba = Rgba::hex(0x101318).with_alpha(220);
const WHITE: Rgba = Rgba::hex(0xFFFFFF);
const MARGIN: f32 = 24.0;
const ROW_H: f32 = 20.0;

/// Paints the badge, the chat and the name tags. Called inside an open slot of the packet, with
/// the screen origin.
pub fn paint(p: &mut Painter) {
    let Some(shared) = crate::shared() else { return };
    let now = crate::now_ms();
    let (state, rtt, socket_error, chat_rows, tags, my_pos) = {
        let sh = shared.lock().unwrap_or_else(|e| e.into_inner());
        let server_now = sh.server_now(now);
        let my_pos = crate::my_position();
        let players = sh.players_near(my_pos, 300.0, server_now);
        let tags: Vec<(String, [f32; 3])> = sh
            .remotes
            .values()
            .filter_map(|r| {
                let t = server_now?;
                let pose = r.timeline.at(t.wrapping_sub(crate::tick::PLAYBACK_DELAY_MS))?;
                Some((r.name.clone(), pose.pos))
            })
            .collect();
        (sh.state.clone(), sh.rtt_ms, sh.socket_error.clone(), chat_lines(&sh.chat, now), tags, (players, my_pos))
    };
    let (players, my_pos) = my_pos;
    p.set_screen_origin();
    p.set_opacity(1.0);
    let (w, h) = (p.full_w(), p.full_h());

    // Name tags.
    if let Some(cam) = CAMERA.get().and_then(|f| f()) {
        for (name, pos) in &tags {
            let dist = my_pos.map(|m| ((pos[0] - m[0]).powi(2) + (pos[1] - m[1]).powi(2) + (pos[2] - m[2]).powi(2)).sqrt());
            if dist.is_some_and(|d| d > TAG_RANGE_M) {
                continue;
            }
            let head = [pos[0], pos[1], pos[2] + 1.1];
            let Some((nx, ny)) = world_to_screen(&cam, head) else { continue };
            if !(-0.1..=1.1).contains(&nx) || !(-0.1..=1.1).contains(&ny) {
                continue;
            }
            let (x, y) = (nx * w, ny * h);
            let label = match dist {
                Some(d) => format!("{name} · {d:.0} m"),
                None => name.clone(),
            };
            let tw = p.measure(&label, ty::CAPTION, false);
            p.rect(Rect::new(x - tw * 0.5 - 6.0, y - 15.0, tw + 12.0, ROW_H), PLATE, 4.0);
            p.text_center(&label, x, y, ty::CAPTION, WHITE);
        }
    }

    // Chat (above the badge) and its input line.
    let (chat_open, input) = {
        let c = chat();
        (c.open, c.input.clone())
    };
    let badge_y = h - MARGIN;
    let mut y = badge_y - ROW_H - 8.0;
    if chat_open {
        let line = format!("> {input}_");
        let tw = p.measure(&line, ty::BODY, false).max(240.0);
        p.rect(Rect::new(MARGIN - 8.0, y - 16.0, tw + 16.0, ROW_H + 2.0), PLATE, 4.0);
        p.text(&line, MARGIN, y, ty::BODY, WHITE, false);
        y -= ROW_H + 4.0;
    }
    for (from, text) in chat_rows.iter().rev() {
        let line = format!("{from}: {text}");
        let tw = p.measure(&line, ty::CAPTION, false);
        p.rect(Rect::new(MARGIN - 6.0, y - 14.0, tw + 12.0, ROW_H - 1.0), PLATE, 3.0);
        p.text(&line, MARGIN, y, ty::CAPTION, vd::TEXT_PRIMARY, false);
        y -= ROW_H;
    }

    // The badge, bottom left.
    let (text, color) = badge(&state, rtt, players, socket_error.as_deref());
    let tw = p.measure(&text, ty::CAPTION, true);
    let r = Rect::new(MARGIN - 8.0, badge_y - 15.0, tw + 16.0 + 14.0, ROW_H + 2.0);
    p.rect(r, PLATE, 4.0);
    p.rect(Rect::new(r.x + 6.0, r.y + 7.0, 8.0, 8.0), color, 4.0);
    p.text(&text, MARGIN + 14.0, badge_y, ty::CAPTION, vd::TEXT_PRIMARY, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_keys_open_type_send_cancel() {
        let mut c = Chat::default();
        assert_eq!(c.keys(&[0x57], 0), (Act::None, false), "W is the game's");
        assert_eq!(c.keys(&[VK_T], 10), (Act::Open, true));
        assert_eq!(c.keys(&[VK_T], 20), (Act::None, true), "held, not a new edge");
        assert!(c.char('t' as u32, 30), "the echo of the opening key is taken");
        assert_eq!(c.input, "");
        assert!(c.char('h' as u32, 40) && c.char('i' as u32, 50) && c.char('!' as u32, 60));
        assert!(c.char(0x08, 61), "control characters are taken, not typed");
        assert_eq!(c.input, "hi!");
        assert_eq!(c.keys(&[VK_BACK], 70), (Act::None, true));
        assert_eq!(c.input, "hi");
        assert_eq!(c.keys(&[], 80), (Act::None, true));
        assert!(c.char('t' as u32, 1000), "a t later is typed");
        assert_eq!(c.input, "hit");
        assert_eq!(c.keys(&[VK_RETURN], 90), (Act::Send("hit".into()), false));
        assert!(!c.char('x' as u32, 100), "closed: not taken");
        assert_eq!(c.keys(&[], 95), (Act::None, false));
        assert_eq!(c.keys(&[VK_T], 100), (Act::Open, true));
        assert_eq!(c.keys(&[VK_ESCAPE], 110), (Act::Cancel, false));
        assert_eq!(c.keys(&[], 115), (Act::None, false));
        assert_eq!(c.keys(&[VK_T], 120), (Act::Open, true));
        assert_eq!(c.keys(&[], 125), (Act::None, true));
        assert_eq!(c.keys(&[VK_RETURN], 130), (Act::Cancel, false), "nothing typed: nothing sent");
    }

    #[test]
    fn world_to_screen_with_a_camera_looking_north() {
        // Camera at the origin, right = +x, up = +z, back = -y (looking along +y).
        let cam = CameraPose {
            matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, -1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
            fov_degrees: 90.0,
            aspect: 2.0,
        };
        let (x, y) = world_to_screen(&cam, [0.0, 10.0, 0.0]).unwrap();
        assert!((x - 0.5).abs() < 1e-5 && (y - 0.5).abs() < 1e-5, "straight ahead is the centre");
        // 10 m ahead and 10 m up fills the vertical half-angle (45 deg): the top edge.
        let (_, y) = world_to_screen(&cam, [0.0, 10.0, 10.0]).unwrap();
        assert!(y.abs() < 1e-5, "{y}");
        // 10 m to the right: half the horizontal half-width (aspect 2): x = 0.75.
        let (x, _) = world_to_screen(&cam, [10.0, 10.0, 0.0]).unwrap();
        assert!((x - 0.75).abs() < 1e-5, "{x}");
        assert!(world_to_screen(&cam, [0.0, -10.0, 0.0]).is_none(), "behind the camera");
    }

    #[test]
    fn badge_and_chat_lines() {
        let (t, c) = badge(&ConnState::Welcomed { id: 1 }, Some(42), 1, None);
        assert_eq!(t, "7th online · 42 ms · 1 player near");
        assert_eq!(c, vd::STATUS_SUCCESS);
        let (t, _) = badge(&ConnState::Welcomed { id: 1 }, None, 3, None);
        assert_eq!(t, "7th online · - ms · 3 players near");
        assert_eq!(badge(&ConnState::Refused("bad token".into()), None, 0, None).0, "7th online · refused: bad token");
        assert_eq!(badge(&ConnState::Connecting, None, 0, Some("x: no address")).1, vd::STATUS_DANGER);
        let mut chat = VecDeque::new();
        for i in 0..12u64 {
            chat.push_back(ChatLine { from: format!("p{i}"), text: "x".into(), at: 1000 + i });
        }
        let lines = chat_lines(&chat, 1100);
        assert_eq!(lines.len(), CHAT_LINES);
        assert_eq!(lines[0].0, "p4");
        assert_eq!(lines[7].0, "p11");
        assert!(chat_lines(&chat, 1000 + CHAT_SHOWN_MS + 20).is_empty(), "old lines fade");
    }
}
