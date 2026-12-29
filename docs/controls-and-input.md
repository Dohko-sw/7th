# Controls, Mouse & Keyboard, DualSense & Trainer Guide

---

## 1. Mouse & Keyboard (`LARP_CONTROLS=auto|mnk|pad`)

Auto mode accepts keyboard, mouse and controller input together by default (`mixed_input = on` in `options.ini`). Customize keyboard bindings in `bindings.ini`.

### Capturing & Releasing the Mouse

- With `mixed_input = off`, controller activity takes priority until the pad is idle for 300 ms or disconnects. `LARP_CONTROLS=mnk` keeps keyboard and mouse bindings available regardless of controller activity.
- While captured, a short button or trigger press remains available to the next pad reading for up to 100 ms.
- After startup shader compilation, click inside the window to capture the mouse. Press **F10** or **Alt+Tab** to release it.

### Default PC Keyboard & Mouse Bindings

| Action | Default Key / Mouse Button | Xbox Equivalent |
|---|---|---|
| **Move / Steer** | `W` `A` `S` `D` | Left Stick |
| **Camera Look / Aim** | **Mouse Movement** *(or `I` `J` `K` `L`)* | Right Stick |
| **Shoot / Accelerate (Gas)** | **Left Mouse Button** *(or `X`)* | Right Trigger (`RT`) |
| **Aim / Brake / Reverse** | **Right Mouse Button** *(or `Z`)* | Left Trigger (`LT`) |
| **Sprint** | `Left Shift` | `A` |
| **Confirm / Accept** | `Enter` | `A` |
| **Jump / Handbrake** | `Space` | `X` |
| **Reload / Cancel / Back** | `R` / `Backspace` | `B` |
| **Enter / Exit Vehicle** | `F` | `Y` |
| **Interact / Context** | `E` | D-Pad Right |
| **Weapon Wheel** | `Tab` / **Mouse Side Button 4** | Left Bumper (`LB`) |
| **Take Cover** | `Q` / **Mouse Side Button 5** | Right Bumper (`RB`) |
| **Cycle Weapons / D-Pad Left-Right** | **Mouse Scroll Wheel** | D-Pad Left / Right |
| **Crouch / Stealth** | `Left Ctrl` | Left Stick Click (`L3`) |
| **Look Behind** | `C` / **Middle Mouse Click** | Right Stick Click (`R3`) |
| **Focus / Special** | `CapsLock` *(default; configurable as `focus` in `bindings.ini`)* | Left + Right Stick Click (`LS+RS`) |
| **Phone / D-Pad** | `1` `2` `3` `4` *(or Arrow Keys)* | D-Pad Up / Down / Left / Right |
| **Camera Mode / View** | `V` | View / Select |
| **Pause / Map** | `Esc` / `P` / `M` | Menu / Start |
| **Quick Side Panel** | **`F10`** / **`Shift+F10`** | Start + Select |
| **Larp Performance Overlay** | **`F9`** | — |
| **Borderless Window Toggle** | **`Alt + Enter`** | — |
| **Lean forward / back (in vehicle)** | `Shift` / `Ctrl` | Left Stick up / down |
| **Force on-foot bindings** | `F5` | none |
| **Capture / release the mouse** | `F6` | none |
| **Vehicle camera auto-center** | `F8` | none |
| **Mouse sensitivity down / up** | `[` / `]` | none |

Every key in this table is a binding: the camera keys (`camera_up` / `camera_down` / `camera_left` / `camera_right`, `I` `K` `J` `L`), the number row of the D-pad (the second slot of `dpad_up` .. `dpad_right`), the lean keys (`lean_forward` / `lean_back`, at the wheel with keyboard driving), and the window keys `force_on_foot` (`F5`), `cursor_toggle` (`F6`), `auto_center_cycle` (`F8`), `sens_down` / `sens_up` (`[` / `]`, by 15 % a press while the mouse is captured) are rows of the key-binding panel below and are saved like the others. The window keys read the keyboard only. Online, `F5` opens the online menu, and for an administrator of the server `F6` opens the administrators' panel (`online_admin`, a binding too) instead of releasing the mouse; for everybody else `F6` stays the mouse's.

**F10** (or **Shift+F10**, which does the same) opens and closes the 7th panel, the only in-game menu. It holds the settings useful while playing, in six categories (`docs/ingame-ui-v3.md`, section 3); every other setting is in the launcher.

The wheel is a pair of keys in the bindings, `WheelUp` (a notch away from you) and `WheelDown` (towards you). While neither is bound to an action, the wheel keeps its built-in role above (D-pad Left / Right, or the partial trigger level while that key is held); bind either and the wheel is only those keys. `wheel_invert` turns the built-in cycling only, never which key a notch is.

A mouse button bound to an action does only that action: `Mouse1` bound to Jump jumps without also firing RT, as the middle and side buttons (`Mouse3` RS, `Mouse4` LB, `Mouse5` RB) already yielded to a binding. The move keys and, at the wheel, Shoot / Aim accept a mouse button or wheel key too.

### Controls profiles
The launcher's **Touches** page starts with the choice of a controls profile. **Modern PC (default)** is the built-in layout above (the ini names follow Xbox buttons: `sprint` is A, `jump` is X, `crouch` is L3). **Classic PC** maps traditional PC action-game keys onto the title's Default pad scheme so the in-game *effects* match: `Shift` runs (L3, not A), `Space` jumps (A, not X), `Ctrl` crouches (B, not L3), `F`/`E` interact or enter (Y), `Q` takes cover (RB), `Tab` is the loadout (LB), `C` looks behind (R3), `Caps Lock` is Focus, `Mouse3`/`B` melee (X), `V`/`M` the map (View), `T` the phone, and — in a vehicle — `G` horn (L3), `Q` radio / vehicle menu (D-pad Left), `H` headlights (B), `Space` handbrake (A); in an aircraft's pilot seat the flight keys (below); `Mouse4` / `Mouse5` held for the puzzle drag (below). A `profile = classic` file written before those keys existed stays Classic PC and takes them at the next start. Picking a preset replaces every binding (sensitivity and the other options stay); changing even one binding turns the profile into **Custom**. It is saved as `profile = modern|classic|custom` in `bindings.ini`; a file without that line is Modern PC when it binds nothing, Classic PC when it holds exactly that layout, and Custom otherwise, so existing files keep working unchanged. This Classic PC mapping is for the title's **Default** control scheme (not Classic).

### Optional Vehicle Controls (off by default)
- **Keyboard driving** (`keyboard_driving = 1` in `bindings.ini`, or `LARP_KEYBOARD_DRIVING=1`): in the driver's seat (not aircraft), `W` / `S` are gas / brake, `Shift` / `Ctrl` lean (`lean_forward` / `lean_back`, bindable), and the right / left mouse buttons are `LB` / `RB`. The handbrake key (`Space`) also presses its on-foot button (`X`) when you press it while an on-screen prompt asks for that button.
- **No vehicle camera auto-center** (`vehicle_auto_center = 0`, or `LARP_VEHICLE_AUTO_CENTER=0`): in a vehicle the camera stays where you left it.

- **Horn / radio / headlights** (`horn = G`, `radio_wheel = Q`, `headlights = H` in `bindings.ini`; unbound by default): while driving with `keyboard_driving` on, hold to sound the horn (`LS`), send D-pad Left (radio on foot, indicator / vehicle menu at the wheel), or toggle headlights (`B`). The key's on-foot action is replaced at the wheel.

- **Pilot-seat flight keys** (`flight_throttle_up/down`, `flight_yaw_left/right`, `flight_pitch_down/up`, `flight_roll_left/right`, `flight_fire`, `flight_gear`; unbound by default, the **Classic PC** profile binds the keys below): in the pilot's seat of a plane or helicopter the keys send the pad inputs of the game's aircraft scheme: throttle / climb `RT`, brake / descend `LT`, yaw left / right `X` / `B`, pitch and roll on the left stick, fire `RB`, landing gear `L3`. Classic PC profile defaults (the keys of upstream PRs #482 / #794 plus the numpad as alternates): `W` or `Num8` nose down, `S` or `Num5` nose up, `A` or `Num4` roll left, `D` or `Num6` roll right, `Q` or `Num7` yaw left, `E` or `Num9` yaw right, `Num+` / `Num-` throttle up / down (`LMB` / `RMB` are `RT` / `LT` as always), `Space` or `Num0` fire, `G` landing gear. NumLock must be on for the numpad keys. A key bound to flying does only that while flying; `LMB` / `RMB` stay `RT` / `LT`. `flight_mouse = 1` (or `LARP_FLIGHT_MOUSE=1`, off by default) flies pitch / roll with the mouse instead of turning the camera. Not yet verified in game: the aircraft pad mapping follows the scheme described in upstream PRs #482 and #794.

These need build 1.0.2.1 (checked at start) and change nothing when left off.

### Right stick prompts (lock picking, stealing a car, other minigames)
While an on-screen prompt asks for the right stick, the mouse is that stick with no key to hold, and the camera pauses. A quarter of a second after the prompt is gone the mouse turns the camera again.

- **Puzzles** (lock picking, turning, fishing and the axes read by scripts): the mouse *places* the stick. It stays where you leave it, so an angle can be held, a small move is a small push, and circling the mouse turns the stick round its rim. `stick_drag_range` sets how far to move for a full stick, and `invert_y` does not apply: push the mouse the way the arrow shows. To repeat a swipe, bring the mouse back first or tap a key.
- **Any other right stick prompt** (looking around, for instance): the stick follows the *speed* of the mouse and springs back when it stops, as with `right_stick_mouse` (`Alt`) held.
- **Keys**: the arrow keys are the right stick during these prompts, and press the D-pad the rest of the time. They stay the D-pad if a prompt asks for it at the same moment, and an arrow bound to something other than the D-pad keeps that action. The number row stays the D-pad throughout. The camera keys (`I` `J` `K` `L`) work as always.

Menus and the map are unchanged. `Alt` and the drag keys below still work and come first. This needs build 1.0.2.1. Lock picking, turning and fishing are recognised by their controls too, so the mouse has the stick even when the prompt is drawn inside a help text. Other prompts in a help text are not followed: hold `Alt` or a drag key, or use `I` `J` `K` `L`. The log line `a prompt asks for the right stick` names each prompt recognised. Not yet verified in game.

### Puzzle drag (swipe / drag / turn minigames)
Mouse movement normally feeds the right stick as a *speed* (it springs back to the center about 40 ms after the mouse stops) or, with `LARP_MOUSE_CAMERA=direct`, the camera only; the move keys give the left stick eight full-length directions. Minigames that want a stick *held* at an angle, pushed part-way, or turned round smoothly are hard that way.

`left_stick_drag` / `right_stick_drag` (unbound by default; the **Classic PC** profile binds `Mouse4` / `Mouse5`, the side buttons): hold the key and move the mouse; that stick follows the mouse like a thumb on the stick, stays where you leave it while the key is held, and recenters on release. Circling the mouse turns the stick round its rim. The camera pauses while a drag key is held. `stick_drag_range` (mouse counts from center to a full stick, default 400; `LARP_STICK_DRAG_RANGE`) sets how far to move. A side button bound to a drag no longer presses `LB` / `RB` (Tab / Q still do in the Classic PC profile).

### Customizing keybinds and sensitivity

Edit the bundled `bindings.ini` beside `options.ini` or change the controls in F10. Set `LARP_BINDINGS_INI` in `env.ini` to use another bindings file. Existing `controls.ini` files are also supported.

### Key-binding panel (`F10` → Commandes → **Touches clavier et souris**)

The first row of Commandes opens the key-binding panel. It starts with two sliders, **Sensibilité souris** (the look sensitivity, 0,10 to 5,00 by steps of 0,05; `sensitivity` in the file) and **Sensibilité en visée** (the multiplier while aiming a weapon on foot, 0,10 to 3,00; `ads_sensitivity`, 1,00 leaves the look sensitivity alone). Left / Right or the wheel over the row move them; each step is applied at once and saved. Under them the panel lists every bindable action in four groups: **À pied** (on foot, the keyboard camera keys included), **Conduite** (driving: the pedals, the handbrake, horn, radio, headlights, the lean keys and the camera auto-center key), **Vol** (flight) and **Autres** (melee, confirm, cancel, pause, map, and the window keys: force on-foot bindings, capture / release the mouse, sensitivity down / up). Each row has two key slots, a primary and a secondary; Move, Shoot, Aim, Handbrake and the right-stick mouse key read one key only and show one slot.

- **Up / Down** move between rows, **Left / Right** between the two slots, **Enter** (or **A**) starts capturing for the focused slot, **Delete** (or **X**) empties it, **Esc** (or **B**) goes back or cancels a capture, **Réinitialiser** (**R** or **Y**) puts every binding back to the current preset (Modern PC for a Custom profile; the mouse options stay). With the mouse, click a key cap to capture it.
- A capture takes the next key, any of the five mouse buttons (the left and right ones included) or a wheel notch (`WheelUp` / `WheelDown`). A modifier alone (Shift, Ctrl, Alt) is taken when released without another key; Esc cancels, Delete empties the slot and F10 still closes the panel.
- A key may serve one action per context (on foot, driving, flight): binding a key that another action of the same context holds takes it away from that action, and a toast names the actions that lost it. Setting one slot keeps the other; the same key is never in both slots of a row.
- Every change is saved at once (`[controls.bindings]` in `lmb.toml`, or `controls.ini`), and the profile becomes **Custom**. The desktop launcher reads the file again when the game exits, keeps a copy of the keys outside the install, and has the same panel in its **Touches** page (`docs/7th-launcher.md`).

### Live button icons

With `LARP_PROMPTS=auto`, the icons switch live between keyboard key caps, Xbox buttons and PlayStation symbols as you change input device (#66). Choose a fixed icon style in the launcher or set `LARP_PROMPTS=keys`, `xbox` or `playstation` in `env.ini`.

With key caps, the right stick's directions show a mouse with an arrow for each way to push it, since the mouse is that stick. Its click shows its key. The Xbox and PlayStation icons keep the stick.

---

## 2. DualSense, DualSense Edge and DualShock 4

Connect the controller over USB or Bluetooth and start from `larp-launcher.exe` or `launcher.cmd`. If Windows sees a second virtual controller, close the remapper or turn off Steam Input.

- Native HID supports adaptive triggers, the R2 throttle notch, rumble and the dynamic light bar. Use a fixed color or `off` with `LARP_DS_LIGHTBAR` in `env.ini`.
- On USB DualSense, the `PadHaptics` mix goes to the actuators and the `Pad` group goes to the controller speaker (#132). The `LARP_HAPTICS_GAIN_DB` default is 8 dB. Use `LARP_DS_HAPTICS=0` to disable DualSense audio output or `LARP_DS_SPEAKER=0` to silence the speaker.
- SDL handles general gamepad input when its bundled library loads. Title-driven adaptive triggers and light-bar effects use the native HID path. To select that path for PlayStation pads, point `LARP_SDL_PATH` at an empty directory in `env.ini`. The active input path is logged in `logs\play.log`.

---

## 3. Other controllers via SDL3

The Windows package includes `bin\SDL3.dll` for devices such as Switch Pro, 8BitDo and generic Bluetooth gamepads. The log records the SDL version and each connected pad. Set `LARP_SDL_PATH` in `env.ini` only if you need another SDL folder.

### Nintendo Layout: Buttons by Printed Letter Instead of Position

SDL reports face buttons **by position**: the bottom button is Xbox **A**, which on a Nintendo pad is printed **B**. So when the game shows "A", you press the button labelled B (and X/Y are swapped the same way). The shoulders, triggers, `+`/`−` and stick clicks already line up (L/R = LB/RB, ZL/ZR = LT/RT, `+` = Menu, `−` = View).

To have the printed letters match the on-screen Xbox letters instead, give SDL a mapping with A↔B and X↔Y swapped. SDL reads `SDL_GAMECONTROLLERCONFIG` at startup. Set it in a PowerShell window and start `.\launcher.cmd` from that same window. The following mapping covers the **Nintendo Switch Pro Controller** over Bluetooth (`0500…`) and USB (`0300…`):

```powershell
$env:SDL_GAMECONTROLLERCONFIG = "0500b7e67e0500000920000000006803,Nintendo Switch Pro Controller,a:b1,b:b0,back:b4,dpdown:h0.4,dpleft:h0.8,dpright:h0.2,dpup:h0.1,guide:b5,leftshoulder:b9,leftstick:b7,lefttrigger:a4,leftx:a0,lefty:a1,rightshoulder:b10,rightstick:b8,righttrigger:a5,rightx:a2,righty:a3,start:b6,x:b3,y:b2,misc1:b11,`n0300b7e67e0500000920000000006803,Nintendo Switch Pro Controller,a:b1,b:b0,back:b4,dpdown:h0.4,dpleft:h0.8,dpright:h0.2,dpup:h0.1,guide:b5,leftshoulder:b9,leftstick:b7,lefttrigger:a4,leftx:a0,lefty:a1,rightshoulder:b10,rightstick:b8,righttrigger:a5,rightx:a2,righty:a3,start:b6,x:b3,y:b2,misc1:b11,"
```

- The mapping is SDL's own default for this pad with only `a`/`b` and `x`/`y` exchanged; `` `n `` separates the two lines.
- Other pads have their own GUID (the first field). Take that pad's default SDL mapping and swap the same four entries.
- Remove the line to go back to positional buttons. It is read only at startup.

---

## 4. Native `mods\` Plugin Loader (DLL / ASI)

Enhanced `larp.exe` loads `.dll` and `.asi` mods natively at startup — no `xinput1_4.dll` proxy needed:

1. Create a **`mods`** folder inside your `Larp\` folder (`Larp\mods\`).
2. Drop your trainer `.dll` or `.asi` (e.g., `plugin.dll`) into `Larp\mods\`.
3. **Shared Trainer Controller Hold (`LARP_TRAINER=1`):** When `LARP_TRAINER=1` is set, `larp.exe` maps the shared trainer memory page (`0x5A52_4F58_0000`) so navigating the trainer menu on a gamepad pauses D-Pad / A / B / LB / RB inputs in-game automatically.
4. Set `LARP_NO_MODS=1` in `env.ini` if you want to temporarily boot with all mods disabled.
