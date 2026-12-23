# Controls, Mouse & Keyboard, DualSense & Trainer Guide

---

## 1. Mouse & Keyboard (`SUSPECT_CONTROLS=auto|mnk|pad`)

Auto mode accepts keyboard, mouse and controller input together by default (`mixed_input = on` in `options.ini`). Customize keyboard bindings in `bindings.ini`.

### Capturing & Releasing the Mouse

- With `mixed_input = off`, controller activity takes priority until the pad is idle for 300 ms or disconnects. `SUSPECT_CONTROLS=mnk` keeps keyboard and mouse bindings available regardless of controller activity.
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
| **Settings menu** | **`F10`** (`menu_key` of `[suspect]`) | View + Menu |
| **Performance monitor** (compact, advanced, developer, off) | **`F9`** (`monitor_key` of `[suspect]`) | — |
| **Borderless Window Toggle** | **`Alt + Enter`** | — |

**F10** opens VIctory Suspect's settings menu; **Monitoring** in it has the keys of the menu and of the performance monitor. It is driven with the arrows, `Enter`, `Esc`, `Tab`, the page keys, `Space` (apply) and `Backspace` (discard), with a controller (d-pad or left stick, `A`, `B`, `X` apply, `Y` discard, `LB` / `RB`), or with the mouse. What you change is prepared and applied together; changes that wait for the next start say so, and a change of the screen goes back by itself unless you keep it within 15 seconds. **Mouse and keyboard**, **Achievements** and the first-person field of view are applied at once. While the menu is open the game gets no input.

With **Controller Menu Chord** off (**Controller** page), View and Menu go straight to the game and only the key opens the menu. With it on, View pressed alone waits 80 ms for Menu.

### Controls profiles
`F10` → **Mouse and keyboard** has a **Keyboard & Mouse Preset** row, and below it every action with its key: press `Enter` on one and then the new key or mouse button (`Delete` leaves it without a key, `Esc` cancels). **Modern PC (default)** is the built-in layout above (the ini names follow Xbox buttons: `sprint` is A, `jump` is X, `crouch` is L3). **Classic PC** maps traditional PC action-game keys onto the title's Default pad scheme so the in-game *effects* match: `Shift` runs (L3, not A), `Space` jumps (A, not X), `Ctrl` crouches (B, not L3), `F`/`E` interact or enter (Y), `Q` takes cover (RB), `Tab` is the loadout (LB), `C` looks behind (R3), `Caps Lock` is Focus, `Mouse3`/`B` melee (X), `V`/`M` the map (View), `T` the phone, and — in a vehicle — `G` horn (L3), `Q` radio / vehicle menu (D-pad Left), `H` headlights (B), `Space` handbrake (A); in an aircraft's pilot seat the flight keys (below); `Mouse4` / `Mouse5` held for the puzzle drag (below). A `profile = classic` file written before those keys existed stays Classic PC and takes them at the next start. Picking a preset replaces every binding (sensitivity and the other options stay); changing even one binding turns the profile into **Custom**. It is saved as `profile = modern|classic|custom` in `bindings.ini`; a file without that line is Modern PC when it binds nothing, Classic PC when it holds exactly that layout, and Custom otherwise, so existing files keep working unchanged. This Classic PC mapping is for the title's **Default** control scheme (not Classic).

### Recommendations, your own profiles and the last stable settings
**F10** → **Optimize for my PC** has five recommendations worked out from the NVIDIA card's memory and speed and the output size you chose (Competitive, Performance, Balanced, Quality, Ultra), and three profiles of your own. Each line says what an option is now and what it would be; **Prepare every change**, or `Enter` on one line, only prepares them, and you apply them as any other change. They are starting points, not measurements, and never change the resolution. **Keep my settings here** keeps the present graphics options in the profile shown, as `profiles\personal-1.toml` to `personal-3.toml` beside `suspect.toml`; the screen, the language, the keys, the controller and the monitor are not part of a profile.

After five minutes of play (menus and loading screens do not count) without changing anything, what the game really ran with is kept as `suspect.stable.toml` beside `suspect.toml`. **Last stable**, under the options, prepares those settings. Where the game does not start any more, `SUSPECT_SETTINGS_FROM=stable` starts it with them; the former ones stay in `suspect.before.toml`.

### Benchmark
**F10** → **Benchmark** measures 60 seconds of play after a countdown of five. The menu's key stops it. Menus, loads and the two seconds after them are left out and counted apart. Each result is a text and a JSON file in the `benchmarks` folder of the game's data (`data\<title id>\benchmarks`), with the options that ran and nothing of yours in it; the newest 60 are kept, and nothing is sent. Choose two results to see them side by side, with what was not the same in both.

### Saving your settings as a preset
**F10** → **Display** → **Save as a preset** writes the settings in `suspect.toml` to `presets\exported-<date>.toml` beside it. The first four files of that folder are the saved presets of the **Graphics Preset** row above it, after the five built in; a file copied there from another PC shows the same way. A preset holds the graphics options, not the keys, folders or memory budgets.

### Optional Vehicle Controls (off by default)
- **Keyboard driving** (`keyboard_driving = 1` in `bindings.ini`, or `SUSPECT_KEYBOARD_DRIVING=1`): in the driver's seat (not aircraft), `W` / `S` are gas / brake, `Shift` / `Ctrl` lean, and the right / left mouse buttons are `LB` / `RB`.
- **No vehicle camera auto-center** (`vehicle_auto_center = 0`, or `SUSPECT_VEHICLE_AUTO_CENTER=0`): in a vehicle the camera stays where you left it.

- **Horn / radio / headlights** (`horn = G`, `radio_wheel = Q`, `headlights = H` in `bindings.ini`; unbound by default): while driving with `keyboard_driving` on, hold to sound the horn (`LS`), send D-pad Left (radio on foot, indicator / vehicle menu at the wheel), or toggle headlights (`B`). The key's on-foot action is replaced at the wheel.

- **Pilot-seat flight keys** (`flight_throttle_up/down`, `flight_yaw_left/right`, `flight_pitch_down/up`, `flight_roll_left/right`, `flight_fire`, `flight_gear`; unbound by default, the **Classic PC** profile binds the keys below): in the pilot's seat of a plane or helicopter the keys send the pad inputs of the game's aircraft scheme: throttle / climb `RT`, brake / descend `LT`, yaw left / right `X` / `B`, pitch and roll on the left stick, fire `RB`, landing gear `L3`. Classic PC profile defaults (the keys of upstream PRs #482 / #794 plus the numpad as alternates): `W` or `Num8` nose down, `S` or `Num5` nose up, `A` or `Num4` roll left, `D` or `Num6` roll right, `Q` or `Num7` yaw left, `E` or `Num9` yaw right, `Num+` / `Num-` throttle up / down (`LMB` / `RMB` are `RT` / `LT` as always), `Space` or `Num0` fire, `G` landing gear. NumLock must be on for the numpad keys. A key bound to flying does only that while flying; `LMB` / `RMB` stay `RT` / `LT`. `flight_mouse = 1` (or `SUSPECT_FLIGHT_MOUSE=1`, off by default) flies pitch / roll with the mouse instead of turning the camera. Not yet verified in game: the aircraft pad mapping follows the scheme described in upstream PRs #482 and #794.

These need build 1.0.2.1 (checked at start) and change nothing when left off.

### Puzzle drag (swipe / drag / turn minigames)
Mouse movement normally feeds the right stick as a *speed* (it springs back to the center about 40 ms after the mouse stops) or, with `SUSPECT_MOUSE_CAMERA=direct`, the camera only; the move keys give the left stick eight full-length directions. Minigames that want a stick *held* at an angle, pushed part-way, or turned round smoothly are hard that way.

`left_stick_drag` / `right_stick_drag` (unbound by default; the **Classic PC** profile binds `Mouse4` / `Mouse5`, the side buttons): hold the key and move the mouse; that stick follows the mouse like a thumb on the stick, stays where you leave it while the key is held, and recenters on release. Circling the mouse turns the stick round its rim. The camera pauses while a drag key is held. `stick_drag_range` (mouse counts from center to a full stick, default 400; `SUSPECT_STICK_DRAG_RANGE`) sets how far to move. A side button bound to a drag no longer presses `LB` / `RB` (Tab / Q still do in the Classic PC profile).

### Native PC actions (off by default)

`native_actions = "on"` under `[suspect]` in `suspect.toml` (or `SUSPECT_NATIVE_ACTIONS=on` for one start) sends the game actions that have no gamepad button, beside the keys above. It needs a restart and build 1.0.2.1.

| Option under `[suspect]` | Default | What it does |
|---|---|---|
| `native_shoulder_key` | `5` | Switches the camera's shoulder while aiming on foot |
| `native_dive_key` | `Y` | Dives while swimming |
| `native_throw_key` | `6` | Throws without the weapon wheel, and sets off explosives |
| `native_vehicle_aim_key` | `Mouse2` | Aims from the driver's seat without braking (needs `keyboard_driving`) |
| `native_wheel` | `on` | The mouse wheel changes weapon on foot and in the weapon wheel, in place of D-Pad Left / Right. Where the game has no weapon change (swimming, on a ladder) it stays the D-Pad |

Your key bindings come first: a key they already use does nothing here, and the log names it.

### Customizing keybinds and sensitivity

Edit the bundled `bindings.ini` beside `options.ini` or change the keys in **F10 → Mouse and keyboard**. Set `SUSPECT_BINDINGS_INI` in `env.ini` to use another bindings file. Existing `controls.ini` files are also supported.

### Live button icons

With `SUSPECT_PROMPTS=auto`, the icons switch live between keyboard key caps, Xbox buttons and PlayStation symbols as you change input device (#66). Choose a fixed icon style in **F10 → Controller** or set `SUSPECT_PROMPTS=keys`, `xbox` or `playstation` in `env.ini`.

---

## 2. DualSense, DualSense Edge and DualShock 4

Connect the controller over USB or Bluetooth and start from `victory-suspect-launcher.exe` or `launcher.cmd`. If Windows sees a second virtual controller, close the remapper or turn off Steam Input.

- Native HID supports adaptive triggers, the R2 throttle notch, rumble and the dynamic light bar. Use a fixed color or `off` with `SUSPECT_DS_LIGHTBAR` in `env.ini`.
- On USB DualSense, the `PadHaptics` mix goes to the actuators and the `Pad` group goes to the controller speaker (#132). The `SUSPECT_HAPTICS_GAIN_DB` default is 8 dB. Use `SUSPECT_DS_HAPTICS=0` to disable DualSense audio output or `SUSPECT_DS_SPEAKER=0` to silence the speaker.
- `ds_strength_left` and `ds_strength_right` under `[suspect]` in `suspect.toml` (`strong`, `medium`, `weak`, `off`) give each trigger its own strength; `common`, the default, follows `ds_trigger_strength`. Both act at once.
- SDL handles general gamepad input when its bundled library loads. Title-driven adaptive triggers and light-bar effects use the native HID path. To select that path for PlayStation pads, point `SUSPECT_SDL_PATH` at an empty directory in `env.ini`. The active input path is logged in `logs\play.log`.

---

## 3. Other controllers via SDL3

The Windows package includes `bin\SDL3.dll` for devices such as Switch Pro, 8BitDo and generic Bluetooth gamepads. The log records the SDL version and each connected pad. Set `SUSPECT_SDL_PATH` in `env.ini` only if you need another SDL folder.

### Button remaps and stick response

Under `[suspect]` in `suspect.toml`, live, for every controller:

- `pad_a` to `pad_right`: the button the game gets when that one is pressed (`A`, `B`, `X`, `Y`, `LB`, `RB`, `LS`, `RS`, `View`, `Menu`, `Up`, `Down`, `Left`, `Right`). The menus of VIctory Suspect and its pad chords keep reading the buttons as they are.
- `left_stick_sensitivity`, `right_stick_sensitivity` (`25%` to `200%`) and `left_stick_curve`, `right_stick_curve` (`linear`, `quadratic`): in play only, on build 1.0.2.1; on another build they do nothing and the log says so. The percentage is of the push past the game's dead zone (about the first quarter of the stick's way), so `25%` still moves. The game's menus, the map and the weapon wheel get the stick as it is.

Keyboard and mouse are not changed by either.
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

Enhanced `victory-suspect.exe` loads `.dll` and `.asi` mods natively at startup — no `xinput1_4.dll` proxy needed:

1. Create a **`mods`** folder inside your `Suspect\` folder (`Suspect\mods\`).
2. Drop your trainer `.dll` or `.asi` (e.g., `plugin.dll`) into `Suspect\mods\`.
3. **Shared Trainer Controller Hold (`SUSPECT_TRAINER=1`):** When `SUSPECT_TRAINER=1` is set, `victory-suspect.exe` maps the shared trainer memory page (`0x5A52_4F58_0000`) so navigating the trainer menu on a gamepad pauses D-Pad / A / B / LB / RB inputs in-game automatically.
4. A `ViceHook.dll` in the folder loads the `.asi` plugins beside it (`SUSPECT_PLUGIN_HOST` names another host).
5. Set `SUSPECT_NO_MODS=1` in `env.ini` if you want to temporarily boot with all mods disabled.
