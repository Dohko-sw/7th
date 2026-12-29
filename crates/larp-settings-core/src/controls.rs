//! The keyboard and mouse actions, their keys and the rules of the key-binding
//! panel, shared by the engine (F10, `larp-hle` `gameinput/mouse.rs`) and the
//! launcher's Touches screen, so both read and write `[controls.bindings]`
//! of `lmb.toml` the same way.

use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct ControlMeta {
    pub key: &'static str,
    pub aliases: &'static [&'static str],
    pub label: &'static str,
    pub about: &'static str,
    pub default_text: &'static str,
}

/// Ordered list of controls editable live in `F10 -> Controls`.
pub const CONTROLS: &[ControlMeta] = &[
    ControlMeta {
        key: "move_up",
        aliases: &["moveup"],
        label: "Move forward / Gas",
        about: "Move forward on foot, or accelerate in a vehicle.",
        default_text: "W",
    },
    ControlMeta {
        key: "move_down",
        aliases: &["movedown"],
        label: "Move backward / Brake",
        about: "Move backward on foot, or brake/reverse in a vehicle.",
        default_text: "S",
    },
    ControlMeta {
        key: "move_left",
        aliases: &["moveleft"],
        label: "Move left / Steer left",
        about: "Strafe left on foot, or steer left in a vehicle.",
        default_text: "A",
    },
    ControlMeta {
        key: "move_right",
        aliases: &["moveright"],
        label: "Move right / Steer right",
        about: "Strafe right on foot, or steer right in a vehicle.",
        default_text: "D",
    },
    ControlMeta {
        key: "sprint",
        aliases: &["a"],
        label: "Sprint / Handbrake (A)",
        about: "Xbox A: sprint on foot, handbrake in vehicles, confirm in menus.",
        default_text: "Shift",
    },
    ControlMeta {
        key: "jump",
        aliases: &["x"],
        label: "Jump / Melee (X)",
        about: "Xbox X: jump/climb/melee on foot, switch weapon in vehicles.",
        default_text: "Space",
    },
    ControlMeta {
        key: "reload",
        aliases: &["b"],
        label: "Reload / Cancel (B)",
        about: "Xbox B: reload weapon, melee/cancel, back in menus.",
        default_text: "R",
    },
    ControlMeta {
        key: "enter_vehicle",
        aliases: &["y"],
        label: "Enter / Hijack (Y)",
        about: "Xbox Y: enter, hijack, or exit vehicles.",
        default_text: "F",
    },
    ControlMeta {
        key: "interact",
        aliases: &[],
        label: "Interact (D-pad Right)",
        about: "Context interact action (also drives D-pad Right).",
        default_text: "E",
    },
    ControlMeta {
        key: "weapon_wheel",
        aliases: &["lb"],
        label: "Weapon wheel (LB)",
        about: "Left bumper: hold to open the weapon/item wheel.",
        default_text: "Tab",
    },
    ControlMeta {
        key: "cover",
        aliases: &["rb"],
        label: "Cover / Car fire (RB)",
        about: "Right bumper: take cover on foot, fire weapon from vehicle.",
        default_text: "Q",
    },
    ControlMeta {
        key: "crouch",
        aliases: &["ls", "walkrunsprint", "walk_run_sprint"],
        label: "Crouch / Horn (LS)",
        about: "Left stick click: crouch/stealth on foot, horn in vehicles.",
        default_text: "Ctrl",
    },
    ControlMeta {
        key: "look_behind",
        aliases: &["rs"],
        label: "Look behind (RS)",
        about: "Right stick click: look behind you (MMB also triggers RS).",
        default_text: "C",
    },
    ControlMeta {
        key: "focus",
        aliases: &[],
        label: "Focus / Special (LS+RS)",
        about: "Presses LS + RS together in one button (CapsLock, Mouse4, Mouse5, or any key).",
        default_text: "CapsLock",
    },
    ControlMeta {
        key: "menu",
        aliases: &["start"],
        label: "Pause / Menu (Start)",
        about: "Open the pause menu.",
        default_text: "Esc",
    },
    ControlMeta {
        key: "view",
        aliases: &["back", "select"],
        label: "Camera / View (Back)",
        about: "Cycle camera distance or view mode.",
        default_text: "V",
    },
    ControlMeta {
        key: "dpad_up",
        aliases: &["dpadup"],
        label: "D-pad Up (Phone)",
        about: "D-pad Up: phone / menu up.",
        default_text: "Up, 1",
    },
    ControlMeta {
        key: "dpad_down",
        aliases: &["dpaddown"],
        label: "D-pad Down",
        about: "D-pad Down: character switch / menu down.",
        default_text: "Down, 2",
    },
    ControlMeta {
        key: "dpad_left",
        aliases: &["dpadleft"],
        label: "D-pad Left",
        about: "D-pad Left: context action / menu left.",
        default_text: "Left, 3",
    },
    ControlMeta {
        key: "dpad_right",
        aliases: &["dpadright"],
        label: "D-pad Right",
        about: "D-pad Right: interact / menu right.",
        default_text: "Right, 4",
    },
    ControlMeta {
        key: "shoot_key",
        aliases: &["rt"],
        label: "Shoot fallback (RT)",
        about: "Keyboard fallback for Right Trigger (LMB always fires/accelerates).",
        default_text: "X",
    },
    ControlMeta {
        key: "aim_key",
        aliases: &["lt"],
        label: "Aim fallback (LT)",
        about: "Keyboard fallback for Left Trigger (RMB always aims/brakes).",
        default_text: "Z",
    },
    ControlMeta {
        key: "partial_trigger",
        aliases: &["half_trigger", "halftrigger"],
        label: "Half / partial trigger",
        about: "Hold with aim or shoot for ~50% analog trigger pressure (gym/drill minigames). Use mouse wheel or D-pad Up/Down while held to adjust.",
        default_text: "N",
    },
    ControlMeta {
        key: "vehicle_throttle",
        aliases: &["input_veh_accelerate", "input_veh_car_accelerate"],
        label: "Throttle (in vehicle)",
        about: "Driver seat with keyboard driving enabled. Defaults to the Move Forward binding.",
        default_text: "W",
    },
    ControlMeta {
        key: "vehicle_brake",
        aliases: &["input_veh_brake", "input_veh_car_brake"],
        label: "Brake / reverse (in vehicle)",
        about: "Driver seat with keyboard driving enabled. Defaults to the Move Back binding.",
        default_text: "S",
    },
    ControlMeta {
        key: "handbrake",
        aliases: &[],
        label: "Driving handbrake (A)",
        about: "Vehicle handbrake when keyboard_driving=1 (yields to X in Cinematic Camera for Auto Drive).",
        default_text: "Space",
    },
    ControlMeta {
        key: "right_stick_mouse",
        aliases: &["rightstickmouse"],
        label: "Mouse -> Right stick",
        about: "Hold under LARP_MOUSE_CAMERA=direct to steer the 360-degree Right Stick with mouse (minigames).",
        default_text: "Alt",
    },
    ControlMeta {
        key: "walk",
        aliases: &[],
        label: "Walk (hold)",
        about: "Hold to walk slowly: the left stick is shortened to walk_scale (LARP_WALK_SCALE, 0.4). Unbound unless set here or by LARP_WALK_KEY.",
        default_text: "none",
    },
    ControlMeta {
        key: "horn",
        aliases: &[],
        label: "Horn (in vehicle)",
        about: "Hold to sound the horn while driving (presses LS; needs keyboard_driving). Replaces that key's on-foot action in a vehicle. Unbound by default.",
        default_text: "none",
    },
    ControlMeta {
        key: "radio_wheel",
        aliases: &[],
        label: "Radio / vehicle menu (in vehicle)",
        about: "While driving (keyboard_driving): D-pad Left, which is radio on foot and the indicator / vehicle menu at the wheel. Replaces that key's on-foot action in a vehicle. Unbound by default.",
        default_text: "none",
    },
    ControlMeta {
        key: "headlights",
        aliases: &[],
        label: "Headlights (in vehicle)",
        about: "While driving (keyboard_driving): toggles headlights (presses B; also duck if held). Replaces that key's on-foot action in a vehicle. Unbound by default.",
        default_text: "none",
    },
    ControlMeta {
        key: "left_stick_drag",
        aliases: &[],
        label: "Puzzle drag: left stick (hold)",
        about: "Hold and move the mouse: the left stick follows the mouse and stays where you leave it (slide / drag / turn puzzles). Released: centered. The camera pauses meanwhile. Unbound by default (Classic PC profile: Mouse4).",
        default_text: "none",
    },
    ControlMeta {
        key: "right_stick_drag",
        aliases: &[],
        label: "Puzzle drag: right stick (hold)",
        about: "Hold and move the mouse: the right stick follows the mouse and stays where you leave it (dials, lock picks, rotate puzzles). Released: centered. The camera pauses meanwhile. Unbound by default (Classic PC profile: Mouse5).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_throttle_up",
        aliases: &[],
        label: "Aircraft: throttle up / climb",
        about: "Pilot seat only: plane throttle, helicopter climb (Right Trigger). Replaces the key's normal action while flying. Unbound by default (Classic PC profile: Num+).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_throttle_down",
        aliases: &[],
        label: "Aircraft: throttle down / descend",
        about: "Pilot seat only: plane brake / reverse, helicopter descend (Left Trigger). Unbound by default (Classic PC profile: Num-).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_yaw_left",
        aliases: &[],
        label: "Aircraft: yaw left (X)",
        about: "Pilot seat only: yaw / rudder left (sends X, the game's aircraft scheme). Unbound by default (Classic PC profile: Q, Num7).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_yaw_right",
        aliases: &[],
        label: "Aircraft: yaw right (B)",
        about: "Pilot seat only: yaw / rudder right (sends B, the game's aircraft scheme). Unbound by default (Classic PC profile: E, Num9).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_pitch_down",
        aliases: &[],
        label: "Aircraft: pitch forward (nose down)",
        about: "Pilot seat only: left stick forward. Unbound by default (Classic PC profile: W, Num8).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_pitch_up",
        aliases: &[],
        label: "Aircraft: pitch back (nose up)",
        about: "Pilot seat only: left stick back (lift off / climb). Unbound by default (Classic PC profile: S, Num5).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_roll_left",
        aliases: &[],
        label: "Aircraft: roll left",
        about: "Pilot seat only: left stick left. Unbound by default (Classic PC profile: A, Num4).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_roll_right",
        aliases: &[],
        label: "Aircraft: roll right",
        about: "Pilot seat only: left stick right. Unbound by default (Classic PC profile: D, Num6).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_fire",
        aliases: &[],
        label: "Aircraft: fire (RB)",
        about: "Pilot seat only: fire the aircraft's weapons (sends RB, the game's aircraft scheme). Unbound by default (Classic PC profile: Space, Num0).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_gear",
        aliases: &[],
        label: "Aircraft: landing gear (L3)",
        about: "Pilot seat only: landing gear (sends Left Stick click). Unbound by default (Classic PC profile: G).",
        default_text: "none",
    },
    ControlMeta {
        key: "camera_up",
        aliases: &[],
        label: "Camera up (keyboard)",
        about: "Pushes the right stick up when the mouse is still: look up.",
        default_text: "I",
    },
    ControlMeta {
        key: "camera_down",
        aliases: &[],
        label: "Camera down (keyboard)",
        about: "Pushes the right stick down when the mouse is still: look down.",
        default_text: "K",
    },
    ControlMeta {
        key: "camera_left",
        aliases: &[],
        label: "Camera left (keyboard)",
        about: "Pushes the right stick left when the mouse is still: look left.",
        default_text: "J",
    },
    ControlMeta {
        key: "camera_right",
        aliases: &[],
        label: "Camera right (keyboard)",
        about: "Pushes the right stick right when the mouse is still: look right.",
        default_text: "L",
    },
    ControlMeta {
        key: "lean_forward",
        aliases: &[],
        label: "Lean forward (in vehicle)",
        about: "At the wheel with keyboard driving: lean forward (left stick up).",
        default_text: "Shift",
    },
    ControlMeta {
        key: "lean_back",
        aliases: &[],
        label: "Lean back (in vehicle)",
        about: "At the wheel with keyboard driving: lean back (left stick down).",
        default_text: "Ctrl",
    },
    ControlMeta {
        key: "force_on_foot",
        aliases: &[],
        label: "Force on-foot bindings",
        about: "Toggles the on-foot bindings while seated, for scripted seats that want the usual prompts.",
        default_text: "F5",
    },
    ControlMeta {
        key: "cursor_toggle",
        aliases: &[],
        label: "Capture / release the mouse",
        about: "Takes the mouse into the game or gives it back to Windows.",
        default_text: "F6",
    },
    ControlMeta {
        key: "auto_center_cycle",
        aliases: &[],
        label: "Vehicle camera auto-center",
        about: "Cycles the vehicle camera auto-center mode (on, auto, off) while driving.",
        default_text: "F8",
    },
    ControlMeta {
        key: "sens_down",
        aliases: &[],
        label: "Mouse sensitivity down",
        about: "Lowers the look sensitivity by 15 % and saves it.",
        default_text: "LBracket",
    },
    ControlMeta {
        key: "sens_up",
        aliases: &[],
        label: "Mouse sensitivity up",
        about: "Raises the look sensitivity by 15 % and saves it.",
        default_text: "RBracket",
    },
];

pub const fn hidden_bind(
    key: &'static str,
    label: &'static str,
    about: &'static str,
    default_text: &'static str,
) -> ControlMeta {
    ControlMeta { key, aliases: &[], label, about, default_text }
}

/// Binds the classic F10 Controls tab does not list (the key-binding panel
/// does, under its "other" group): more keys for X, A, B and Menu.
pub const HIDDEN_BINDS: &[ControlMeta] = &[
    hidden_bind("melee", "Melee (X)", "More keys for Xbox X beside Jump: melee on foot.", "none"),
    hidden_bind("confirm", "Confirm (A)", "More keys for Xbox A beside Sprint: confirm in menus.", "Enter"),
    hidden_bind("cancel", "Cancel (B)", "More keys for Xbox B beside Reload: back in menus.", "Backspace"),
    hidden_bind("pause", "Pause (Menu)", "More keys for the Menu button beside Menu: pause.", "P"),
    hidden_bind("map", "Map (Menu)", "More keys for the Menu button beside Menu: the map.", "M"),
    hidden_bind("online_menu", "Online menu", "Online only: walking style, mood, group and invitations.", "F5"),
    hidden_bind("online_phone", "Phone", "Online only: the phone.", "F2"),
    hidden_bind("online_admin", "Administrators' panel", "Online only: the panel of the administrators.", "F6"),
];

/// Every bindable action: the F10 Controls rows, then the hidden binds.
pub fn all_controls() -> impl Iterator<Item = &'static ControlMeta> {
    CONTROLS.iter().chain(HIDDEN_BINDS)
}

pub fn find_control(control_key: &str) -> Option<&'static ControlMeta> {
    all_controls().find(|m| m.key == control_key)
}

/// Virtual key of a wheel notch away from the player (`WheelUp` in the
/// bindings). Windows leaves 0x0E and 0x0F unassigned; `larp_ingame_ui`
/// defines the same values for its capture events.
pub const WHEEL_UP_VK: u8 = 0x0E;

/// Virtual key of a wheel notch towards the player (`WheelDown`).
pub const WHEEL_DOWN_VK: u8 = 0x0F;

pub fn parse_vk(name: &str) -> Option<u8> {
    let s = name.trim().to_ascii_uppercase();
    if s.len() == 1 {
        let b = s.as_bytes()[0];
        if b.is_ascii_alphanumeric() {
            return Some(b);
        }
    }
    if let Some(hex) = s.strip_prefix("0X") {
        if let Ok(v) = u8::from_str_radix(hex, 16) {
            return Some(v);
        }
    }
    match s.as_str() {
        "MOUSE1" | "LMB" | "LEFTMOUSE" => Some(0x01),
        "MOUSE2" | "RMB" | "RIGHTMOUSE" => Some(0x02),
        "MOUSE3" | "MMB" => Some(0x04),
        "MOUSE4" | "XBUTTON1" => Some(0x05),
        "MOUSE5" | "XBUTTON2" => Some(0x06),
        "WHEELUP" | "WHEEL_UP" | "MOUSEWHEELUP" => Some(WHEEL_UP_VK),
        "WHEELDOWN" | "WHEEL_DOWN" | "MOUSEWHEELDOWN" => Some(WHEEL_DOWN_VK),
        "SPACE" | "SPACEBAR" => Some(0x20),
        "SHIFT" => Some(0x10),
        "LSHIFT" | "LEFT_SHIFT" | "LEFTSHIFT" => Some(0xA0),
        "RSHIFT" | "RIGHT_SHIFT" | "RIGHTSHIFT" => Some(0xA1),
        "CTRL" | "CONTROL" => Some(0x11),
        "LCTRL" | "LCONTROL" | "LEFT_CTRL" | "LEFTCTRL" => Some(0xA2),
        "RCTRL" | "RCONTROL" | "RIGHT_CTRL" | "RIGHTCTRL" => Some(0xA3),
        "ALT" | "MENU" => Some(0x12),
        "LALT" | "LMENU" | "LEFT_ALT" | "LEFTALT" => Some(0xA4),
        "RALT" | "RMENU" | "RIGHT_ALT" | "RIGHTALT" => Some(0xA5),
        "TAB" => Some(0x09),
        "ENTER" | "RETURN" => Some(0x0D),
        "ESC" | "ESCAPE" => Some(0x1B),
        "BACKSPACE" | "BACK" => Some(0x08),
        "UP" | "ARROW_UP" => Some(0x26),
        "DOWN" | "ARROW_DOWN" => Some(0x28),
        "LEFT" | "ARROW_LEFT" => Some(0x25),
        "RIGHT" | "ARROW_RIGHT" => Some(0x27),
        "CAPSLOCK" | "CAPS" => Some(0x14),
        "INSERT" | "INS" => Some(0x2D),
        "DELETE" | "DEL" => Some(0x2E),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" | "PGUP" => Some(0x21),
        "PAGEDOWN" | "PGDN" => Some(0x22),
        "F1" => Some(0x70),
        "F2" => Some(0x71),
        "F3" => Some(0x72),
        "F4" => Some(0x73),
        "F5" => Some(0x74),
        "F6" => Some(0x75),
        "F7" => Some(0x76),
        "F8" => Some(0x77),
        "F9" => Some(0x78),
        "F10" => Some(0x79),
        "F11" => Some(0x7A),
        "F12" => Some(0x7B),
        "NUM0" | "NUMPAD0" => Some(0x60),
        "NUM1" | "NUMPAD1" => Some(0x61),
        "NUM2" | "NUMPAD2" => Some(0x62),
        "NUM3" | "NUMPAD3" => Some(0x63),
        "NUM4" | "NUMPAD4" => Some(0x64),
        "NUM5" | "NUMPAD5" => Some(0x65),
        "NUM6" | "NUMPAD6" => Some(0x66),
        "NUM7" | "NUMPAD7" => Some(0x67),
        "NUM8" | "NUMPAD8" => Some(0x68),
        "NUM9" | "NUMPAD9" => Some(0x69),
        "NUMMULTIPLY" | "NUMPADMULTIPLY" | "NUM*" => Some(0x6A),
        "NUMADD" | "NUMPADADD" | "NUMPLUS" | "NUM+" => Some(0x6B),
        "NUMSUBTRACT" | "NUMPADSUBTRACT" | "NUMMINUS" | "NUM-" => Some(0x6D),
        "NUMDECIMAL" | "NUMPADDECIMAL" | "NUM." => Some(0x6E),
        "NUMDIVIDE" | "NUMPADDIVIDE" | "NUM/" => Some(0x6F),
        "MINUS" | "-" => Some(0xBD),
        "EQUALS" | "PLUS" | "=" => Some(0xBB),
        "COMMA" | "," => Some(0xBC),
        "PERIOD" | "DOT" | "." => Some(0xBE),
        "SLASH" | "/" => Some(0xBF),
        "SEMICOLON" | ";" => Some(0xBA),
        "LBRACKET" | "[" => Some(0xDB),
        "RBRACKET" | "]" => Some(0xDD),
        "BACKSLASH" | "\\" => Some(0xDC),
        "GRAVE" | "TILDE" | "`" => Some(0xC0),
        "QUOTE" | "'" => Some(0xDE),
        _ => None,
    }
}

pub fn vk_name(vk: u8) -> String {
    if vk.is_ascii_uppercase() || vk.is_ascii_digit() {
        return (vk as char).to_string();
    }
    match vk {
        0x01 => "Mouse1".to_owned(),
        0x02 => "Mouse2".to_owned(),
        0x04 => "Mouse3".to_owned(),
        0x05 => "Mouse4".to_owned(),
        0x06 => "Mouse5".to_owned(),
        WHEEL_UP_VK => "WheelUp".to_owned(),
        WHEEL_DOWN_VK => "WheelDown".to_owned(),
        0x20 => "Space".to_owned(),
        0x10 => "Shift".to_owned(),
        0xA0 => "LShift".to_owned(),
        0xA1 => "RShift".to_owned(),
        0x11 => "Ctrl".to_owned(),
        0xA2 => "LCtrl".to_owned(),
        0xA3 => "RCtrl".to_owned(),
        0x12 => "Alt".to_owned(),
        0xA4 => "LAlt".to_owned(),
        0xA5 => "RAlt".to_owned(),
        0x09 => "Tab".to_owned(),
        0x0D => "Enter".to_owned(),
        0x1B => "Esc".to_owned(),
        0x08 => "Backspace".to_owned(),
        0x26 => "Up".to_owned(),
        0x28 => "Down".to_owned(),
        0x25 => "Left".to_owned(),
        0x27 => "Right".to_owned(),
        0x14 => "CapsLock".to_owned(),
        0x2D => "Insert".to_owned(),
        0x2E => "Delete".to_owned(),
        0x24 => "Home".to_owned(),
        0x23 => "End".to_owned(),
        0x21 => "PageUp".to_owned(),
        0x22 => "PageDown".to_owned(),
        0x70..=0x7B => format!("F{}", vk - 0x70 + 1),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x6A => "NumMultiply".to_owned(),
        0x6B => "NumAdd".to_owned(),
        0x6D => "NumSubtract".to_owned(),
        0x6E => "NumDecimal".to_owned(),
        0x6F => "NumDivide".to_owned(),
        0xBD => "Minus".to_owned(),
        0xBB => "Equals".to_owned(),
        0xBC => "Comma".to_owned(),
        0xBE => "Period".to_owned(),
        0xBF => "Slash".to_owned(),
        0xBA => "Semicolon".to_owned(),
        0xDB => "LBracket".to_owned(),
        0xDD => "RBracket".to_owned(),
        0xDC => "Backslash".to_owned(),
        0xC0 => "Grave".to_owned(),
        0xDE => "Quote".to_owned(),
        other => format!("0x{other:02X}"),
    }
}

pub fn normalize_rebind_vk(vk: u8) -> u8 {
    match vk {
        0xA0 | 0xA1 => 0x10, // LShift / RShift -> Shift
        0xA2 | 0xA3 => 0x11, // LCtrl / RCtrl -> Ctrl
        0xA4 | 0xA5 => 0x12, // LAlt / RAlt -> Alt
        other => other,
    }
}

/// Where a binding acts, so a key may serve one action per context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindContext {
    General,
    Driving,
    Flight,
}

pub fn bind_context(control_key: &str) -> BindContext {
    match control_key {
        "handbrake" | "horn" | "radio_wheel" | "headlights" | "vehicle_throttle" | "vehicle_brake"
        | "lean_forward" | "lean_back" | "auto_center_cycle" => BindContext::Driving,
        key if key.starts_with("flight_") => BindContext::Flight,
        _ => BindContext::General,
    }
}

pub fn is_dual_use_wheel_control(key: &str) -> bool {
    matches!(
        key,
        "interact"
            | "enter_vehicle"
            | "look_behind"
            | "weapon_wheel"
            | "cover"
            | "reload"
            | "crouch"
            | "view"
            | "dpad_up"
            | "dpad_down"
            | "dpad_left"
            | "dpad_right"
    )
}

pub const SINGLE_KEY_CONTROLS: &[&str] = &[
    "move_up",
    "move_down",
    "move_left",
    "move_right",
    "shoot_key",
    "aim_key",
    "handbrake",
    "right_stick_mouse",
];

pub fn parse_rebind_vks(text: &str) -> Vec<u8> {
    let mut vks = Vec::new();
    for vk in text
        .split(',')
        .filter_map(|part| parse_vk(part.trim()))
        .map(normalize_rebind_vk)
    {
        if !vks.contains(&vk) {
            vks.push(vk);
        }
    }
    vks
}

pub fn lookup_order(meta: &ControlMeta) -> Vec<&'static str> {
    let key = std::iter::once(meta.key);
    if matches!(meta.key, "menu" | "view" | "partial_trigger") {
        key.chain(meta.aliases.iter().copied()).collect()
    } else {
        meta.aliases.iter().copied().chain(key).collect()
    }
}

pub fn effective_vks(entries: &HashMap<String, String>, meta: &ControlMeta) -> Vec<u8> {
    let inherited = |move_key| {
        let movement = CONTROLS.iter().find(|m| m.key == move_key).expect("movement binding");
        effective_vks(entries, movement)
    };
    let unbound =
        |text: &str| text.eq_ignore_ascii_case("none") || text.eq_ignore_ascii_case("unbound");
    let mut vks = lookup_order(meta)
        .into_iter()
        .filter_map(|name| entries.get(name).map(|raw| raw.trim()))
        .find_map(|text| {
            if unbound(text) {
                Some(Vec::new())
            } else {
                Some(parse_rebind_vks(text)).filter(|vks| !vks.is_empty())
            }
        })
        .unwrap_or_else(|| match meta.key {
            "vehicle_throttle" => inherited("move_up"),
            "vehicle_brake" => inherited("move_down"),
            _ => parse_rebind_vks(meta.default_text),
        });
    if SINGLE_KEY_CONTROLS.contains(&meta.key) {
        vks.truncate(1);
    }
    vks
}

pub fn writes_vk(entries: &HashMap<String, String>, meta: &ControlMeta, vk: u8) -> bool {
    lookup_order(meta)
        .into_iter()
        .filter_map(|name| entries.get(name))
        .any(|raw| parse_rebind_vks(raw).contains(&vk))
}

pub fn duplicate_binds(
    entries: &HashMap<String, String>,
    control_key: &str,
    vk: u8,
) -> Vec<(&'static ControlMeta, String)> {
    let context = bind_context(control_key);
    let shares_the_wheel = |key: &str| {
        vk == 0x20
            && ((control_key == "handbrake" && is_dual_use_wheel_control(key))
                || (key == "handbrake" && is_dual_use_wheel_control(control_key)))
    };
    CONTROLS
        .iter()
        .chain(HIDDEN_BINDS)
        .filter(|m| {
            m.key != control_key && (bind_context(m.key) == context || shares_the_wheel(m.key))
        })
        .filter_map(|m| {
            let vks = effective_vks(entries, m);
            if !vks.contains(&vk) && !writes_vk(entries, m, vk) {
                return None;
            }
            let rest: Vec<String> = vks.into_iter().filter(|&k| k != vk).map(vk_name).collect();
            Some((m, if rest.is_empty() { "none".to_owned() } else { rest.join(", ") }))
        })
        .collect()
}

/// The key-binding panel's view of a control: two key slots (primary,
/// secondary) over the comma list the file keeps. `SINGLE_KEY_CONTROLS` rows
/// have one slot.
pub const BINDING_SLOTS: usize = 2;

/// Whether `control_key` reads one key only (slot 1 is refused).
pub fn single_slot(control_key: &str) -> bool {
    SINGLE_KEY_CONTROLS.contains(&control_key)
}

pub fn slots_of(entries: &HashMap<String, String>, meta: &ControlMeta) -> [u8; BINDING_SLOTS] {
    let vks = effective_vks(entries, meta);
    let mut slots = [0; BINDING_SLOTS];
    for (slot, vk) in slots.iter_mut().zip(vks) {
        *slot = vk;
    }
    slots
}

/// The slots as the file's key text: names joined by `, `, `none` when empty.
pub fn slot_text(slots: [u8; BINDING_SLOTS]) -> String {
    let names: Vec<String> = slots.iter().filter(|&&vk| vk != 0).map(|&vk| vk_name(vk)).collect();
    if names.is_empty() { "none".to_owned() } else { names.join(", ") }
}

pub const MIN_SENS: f32 = 0.05;

pub const MAX_SENS: f32 = 10.0;

/// `ads_sensitivity`: the look sensitivity multiplier while aiming a weapon.
pub const MIN_ADS_SENS: f32 = 0.1;

pub const MAX_ADS_SENS: f32 = 3.0;

/// French labels of the bindable actions, by `ControlMeta.key`; an action
/// not listed keeps its English label.
pub const FRENCH_CONTROL_LABELS: &[(&str, &str)] = &[
    ("move_up", "Avancer"),
    ("move_down", "Reculer"),
    ("move_left", "Gauche"),
    ("move_right", "Droite"),
    ("sprint", "Sprint"),
    ("jump", "Sauter"),
    ("reload", "Recharger"),
    ("enter_vehicle", "Entrer / sortir du véhicule"),
    ("interact", "Interagir"),
    ("weapon_wheel", "Roue des armes"),
    ("cover", "Se mettre à couvert"),
    ("crouch", "S'accroupir"),
    ("look_behind", "Regarder derrière"),
    ("focus", "Focus"),
    ("menu", "Menu"),
    ("view", "Vue / caméra"),
    ("dpad_up", "Croix haut"),
    ("dpad_down", "Croix bas"),
    ("dpad_left", "Croix gauche"),
    ("dpad_right", "Croix droite"),
    ("shoot_key", "Tirer"),
    ("aim_key", "Viser"),
    ("partial_trigger", "Gâchette partielle"),
    ("vehicle_throttle", "Accélérer"),
    ("vehicle_brake", "Freiner / reculer"),
    ("handbrake", "Frein à main"),
    ("horn", "Klaxon"),
    ("radio_wheel", "Radio"),
    ("headlights", "Phares"),
    ("right_stick_mouse", "Souris sur le stick droit"),
    ("walk", "Marcher"),
    ("left_stick_drag", "Souris tient le stick gauche"),
    ("right_stick_drag", "Souris tient le stick droit"),
    ("flight_throttle_up", "Vol : gaz +"),
    ("flight_throttle_down", "Vol : gaz -"),
    ("flight_yaw_left", "Vol : lacet gauche"),
    ("flight_yaw_right", "Vol : lacet droite"),
    ("flight_pitch_down", "Vol : piquer"),
    ("flight_pitch_up", "Vol : cabrer"),
    ("flight_roll_left", "Vol : roulis gauche"),
    ("flight_roll_right", "Vol : roulis droite"),
    ("flight_fire", "Vol : tirer"),
    ("flight_gear", "Vol : train d'atterrissage"),
    ("melee", "Coup au corps à corps"),
    ("confirm", "Confirmer"),
    ("cancel", "Annuler"),
    ("pause", "Pause"),
    ("map", "Carte"),
    ("online_menu", "Menu en ligne"),
    ("online_phone", "Téléphone en ligne"),
    ("online_admin", "Panneau des administrateurs"),
    ("camera_up", "Caméra vers le haut (clavier)"),
    ("camera_down", "Caméra vers le bas (clavier)"),
    ("camera_left", "Caméra à gauche (clavier)"),
    ("camera_right", "Caméra à droite (clavier)"),
    ("lean_forward", "Se pencher en avant"),
    ("lean_back", "Se pencher en arrière"),
    ("force_on_foot", "Forcer les touches à pied"),
    ("cursor_toggle", "Capturer / libérer la souris"),
    ("auto_center_cycle", "Recentrage caméra véhicule"),
    ("sens_down", "Sensibilité souris -"),
    ("sens_up", "Sensibilité souris +"),
];

/// The label of a bindable action for the panel: French where known.
pub fn french_label(meta: &ControlMeta) -> &'static str {
    FRENCH_CONTROL_LABELS
        .iter()
        .find(|(key, _)| *key == meta.key)
        .map_or(meta.label, |(_, french)| french)
}

/// Where the key-binding panels list an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlGroup {
    OnFoot,
    Driving,
    Flight,
    Other,
}

impl ControlGroup {
    pub const ALL: [Self; 4] = [Self::OnFoot, Self::Driving, Self::Flight, Self::Other];

    pub fn label_fr(self) -> &'static str {
        match self {
            Self::OnFoot => "À pied",
            Self::Driving => "Conduite",
            Self::Flight => "Vol",
            Self::Other => "Autres",
        }
    }
}

/// The group of an action: by where it acts; the window keys, which act
/// everywhere, sit with the hidden binds under "other".
pub fn control_group(meta: &ControlMeta) -> ControlGroup {
    if matches!(meta.key, "force_on_foot" | "cursor_toggle" | "sens_down" | "sens_up")
        || HIDDEN_BINDS.iter().any(|m| m.key == meta.key)
    {
        return ControlGroup::Other;
    }
    match bind_context(meta.key) {
        BindContext::General => ControlGroup::OnFoot,
        BindContext::Driving => ControlGroup::Driving,
        BindContext::Flight => ControlGroup::Flight,
    }
}

/// What binding `vk` to slot `slot` of `meta` writes: the actions of the same
/// context that lose the key, then the action itself, each with its new key
/// text. The other slot is kept, and a key is never in both slots of a row.
pub fn rebind_plan(
    entries: &HashMap<String, String>,
    meta: &'static ControlMeta,
    slot: usize,
    vk: u8,
) -> Vec<(&'static ControlMeta, String)> {
    let mut slots = slots_of(entries, meta);
    let mut writes = duplicate_binds(entries, meta.key, vk);
    for other in slots.iter_mut().filter(|other| **other == vk) {
        *other = 0;
    }
    slots[slot] = vk;
    writes.push((meta, slot_text(slots)));
    writes
}

/// The key text of `meta` once slot `slot` is emptied.
pub fn cleared_slot(entries: &HashMap<String, String>, meta: &ControlMeta, slot: usize) -> String {
    let mut slots = slots_of(entries, meta);
    slots[slot] = 0;
    slot_text(slots)
}

/// The name of a key for the player: "—" for an empty slot, French for the
/// mouse, the wheel and the common keys, the file's name otherwise.
pub fn key_label_fr(vk: u8) -> std::borrow::Cow<'static, str> {
    let french = match vk {
        0 => "—",
        0x01 => "Souris 1",
        0x02 => "Souris 2",
        0x04 => "Souris 3",
        0x05 => "Souris 4",
        0x06 => "Souris 5",
        WHEEL_UP_VK => "Molette haut",
        WHEEL_DOWN_VK => "Molette bas",
        0x20 => "Espace",
        0x0D => "Entrée",
        0x1B => "Échap",
        0x10 => "Maj",
        0xA0 => "Maj gauche",
        0xA1 => "Maj droite",
        0x11 => "Ctrl",
        0xA2 => "Ctrl gauche",
        0xA3 => "Ctrl droite",
        0x12 => "Alt",
        0xA4 => "Alt gauche",
        0xA5 => "Alt droite",
        0x09 => "Tab",
        0x08 => "Retour arrière",
        0x2E => "Suppr",
        0x2D => "Inser",
        0x24 => "Début",
        0x23 => "Fin",
        0x21 => "Page haut",
        0x22 => "Page bas",
        0x26 => "Haut",
        0x28 => "Bas",
        0x25 => "Gauche",
        0x27 => "Droite",
        0x14 => "Verr. maj",
        0x60..=0x69 => return format!("Pavé {}", vk - 0x60).into(),
        0x6A => "Pavé *",
        0x6B => "Pavé +",
        0x6D => "Pavé -",
        0x6E => "Pavé .",
        0x6F => "Pavé /",
        other => return vk_name(other).into(),
    };
    french.into()
}
