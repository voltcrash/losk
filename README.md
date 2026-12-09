# losk

**A clean, accessible on-screen keyboard for Wayland Linux, inspired by the macOS Accessibility Keyboard.**

[![CI](https://github.com/voltcrash/losk/actions/workflows/ci.yml/badge.svg)](https://github.com/voltcrash/losk/actions/workflows/ci.yml)

![The losk keyboard: a black panel titled "Keyboard" with typing suggestions above a full Mac-style keyboard](docs/screenshot.png)

`losk` gives you a full on-screen keyboard that floats at the bottom of your screen without ever stealing focus from the app you are typing into. Whether you use a touchscreen, a tablet, a pointer-only setup, or just need a quick keyboard within reach, push your pointer into the top-right corner of the screen to bring it up or tuck it away.

[Features](#features) · [Supported Environments](#supported-environments) · [Installation](#installation) · [Quick Start](#quick-start) · [Using losk](#using-losk) · [Configuration](#configuration) · [Troubleshooting](#troubleshooting) · [Development](#development)

## Features

- **Never steals focus** — floats at the bottom of your screen so every keystroke goes directly to your active app.
- **Hot corner toggle** — push your pointer into the top-right corner of the screen to show or hide the keyboard at any time.
- **Full keyboard with sticky modifiers** — includes a function row, `fn` layer, and tap-to-latch / double-tap-to-lock modifiers.
- **Typing suggestions** — displays up to six word completions in a row above the keys and prioritizes words you type during your session.
- **Dwell clicking** — type completely hands-free by resting the pointer on any key or button without clicking.
- **Auto-fade after inactivity** — dims automatically when idle so you can see windows behind it, then wakes as soon as you point at it.
- **Built-in power menu** — lock, sleep, restart, or shut down directly from the keyboard, with confirmation before destructive actions.
- **Works without a physical keyboard** — runs out of the box on tablets and touchscreens, and automatically matches your physical keyboard layout when one is plugged in.

## Supported Environments

`losk` works on Linux desktops running a **Wayland** compositor that supports overlay panels and virtual keyboards, including:

- **Sway**
- **Hyprland**
- **niri**
- **river**
- **labwc**
- Most other wlroots-based compositors

> **Note:** On compositors that do not support Wayland virtual keyboards, `losk` will still open so you can try the interface, but key presses will only be logged to the terminal instead of typing into apps.

No physical keyboard is required. On a tablet or touchscreen, `losk` uses US English by default (or the layout configured via `XKB_DEFAULT_LAYOUT`), and automatically switches to your physical keyboard's layout whenever one is connected.

<details>
<summary>Technical Wayland protocol requirements</summary>

`losk` requires a compositor implementing `zwlr_layer_shell_v1` (for the non-focusable overlay panel and hot corner) and `zwp_virtual_keyboard_manager_v1` (for sending keystrokes to the focused app).

</details>

## Installation

`losk` is currently installed by building from source. You will need the [Rust toolchain](https://rustup.rs) (stable), Git 2.30+ (this repository uses SHA-256 object IDs), and a few system libraries required for Wayland, fonts, and Vulkan rendering.

### 1. Install system dependencies

**Fedora:**

```sh
sudo dnf install libxkbcommon-devel libxkbcommon-x11-devel wayland-devel \
  fontconfig-devel freetype-devel vulkan-loader-devel
```

**Debian / Ubuntu:**

```sh
sudo apt install libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libfontconfig-dev libfreetype-dev libx11-xcb-dev libvulkan-dev
```

### 2. Build and install

Clone the repository and install the `losk` binary into `~/.cargo/bin`:

```sh
git clone https://github.com/voltcrash/losk.git
cd losk
cargo install --path crates/losk
```

To add `losk` to your app launcher, install its desktop entry too:

```sh
install -Dm644 data/losk.desktop ~/.local/share/applications/losk.desktop
```

> **Tip:** Make sure `~/.cargo/bin` is in your `$PATH` (the `rustup` installer adds this automatically). If you prefer to try `losk` without installing it, run `cargo run --release -p losk` from the cloned directory.

## Quick Start

Launch `losk` from a terminal or app launcher:

```sh
losk            # open the keyboard immediately
losk --hidden   # start hidden in the background (ideal for autostart)
losk --toggle   # show or hide the keyboard (ideal for a keybinding)
losk --help     # show available command-line options
```

### Showing and hiding the keyboard

- **Top-right hot corner:** Push your pointer into the very top-right corner of any screen to show or hide the keyboard. Move the pointer back out and into the corner again to toggle.
- **Close button:** Click the **×** in the top-left corner of the keyboard's title bar to hide it.
- **From the command line or a keybinding:** `losk --show`, `losk --hide`, and `losk --toggle` control the copy of `losk` that is already running.

The hot corner is part of the `losk` process, so `losk` has to be running for it to work — [autostart it](#autostart-with-your-compositor) to have the corner ready from login. Hiding the keyboard keeps `losk` running in the background so it reopens instantly.

Only one `losk` runs per session. Launching it again (from a terminal or an app launcher) shows the keyboard of the running copy instead of opening a second one.

### Autostart with your compositor

To have `losk` ready in the background whenever you log in, add `losk --hidden` to your compositor's configuration:

- **Sway** (`~/.config/sway/config`):
  ```conf
  exec losk --hidden
  ```
- **Hyprland** (`~/.config/hypr/hyprland.conf`):
  ```conf
  exec-once = losk --hidden
  ```
- **niri** (`~/.config/niri/config.kdl`):
  ```kdl
  spawn-at-startup "losk" "--hidden"
  ```
- **umbriel** (`~/.config/umbriel/config.toml`, under `[general]`):
  ```toml
  autostart = ["losk --hidden"]
  ```

### Toggle with a keybinding

Bind `losk --toggle` to a key to show and hide the keyboard without the hot corner:

- **Sway:** `bindsym $mod+k exec losk --toggle`
- **Hyprland:** `bind = SUPER, K, exec, losk --toggle`
- **niri:** `Mod+K { spawn "losk" "--toggle"; }` inside `binds { }`
- **umbriel:** `"Mod+K" = { action = "spawn losk --toggle", repeat = false }` under `[keybinds]`

## Using losk

### Modifiers and shortcuts

Modifier keys (`shift`, `control`, `option`, `command`, and `fn`) are sticky so you can press multi-key shortcuts one click at a time:

| Action | Behavior |
| --- | --- |
| Click a modifier once | **Latched** — applies to the next key you press, then turns off automatically. |
| Click it a second time | **Locked** — stays active for every key press until you click it a third time. |
| `fn` + function row | Sends **F1–F12** instead of brightness, media, and volume controls. |
| `fn` + arrow keys | Sends **Home**, **End**, **Page Up**, and **Page Down**. |
| `fn` + `delete` | Sends **Forward Delete**. |

The key labels follow the Mac layout and map to standard Linux modifiers: **`control`** → `Ctrl`, **`option`** → `Alt`, and **`command`** → `Super`.

### Typing suggestions

As you type a word, up to six completions appear in the suggestion row above the keys:

- Click any suggestion to insert the rest of the word followed by a space.
- Words you finish typing with `losk` are prioritized in suggestions for the rest of your session.
- Because `losk` only observes keys typed through the on-screen keyboard, it resets the current word when you hide the panel, press an arrow key, or trigger a shortcut.

### Dwell clicking (hands-free typing)

Click the **Dwell** button (the clock in the top-right corner of the title bar) to type without pressing a mouse button:

- Rest your pointer on any key for a moment (1 second by default) and `losk` clicks it automatically.
- A light fill rises across the key to show progress toward the click.
- Moving the pointer more than a few pixels restarts the timer; moving away and back re-arms the same key.
- Dwell clicking works across the entire panel, including typing suggestions, the **Panel Options** menu, the power menu, and the **Dwell** button itself.

### Auto-fade after inactivity

After 10 seconds without activity, the keyboard smoothly fades to 35% opacity so you can see content behind it. Move your pointer over the keyboard to bring it back to full opacity immediately. Both the idle delay and faded opacity (or disabling fade altogether) can be changed in **Panel Options**.

### Power menu

Click the **power key** in the top-right corner of the keyboard to open system power actions (powered by `systemd-logind`):

- **Lock** and **Sleep** run immediately.
- **Restart** and **Shut Down** ask for confirmation first so you don't accidentally close open apps.

To test the power menu without triggering real system actions, launch `losk` with `LOSK_POWER_DRY_RUN=1` to log the command instead.

## Configuration

### In-app Panel Options

Click the **Panel Options** button (**⋯**, top-right corner of the title bar) to adjust settings without editing any files. Every change takes effect immediately and is saved automatically:

- **Typing suggestions:** `On` (default) or `Off`
- **Fade after inactivity:** `Never`, `5 s`, `10 s` (default), or `30 s`
- **Faded opacity:** `20%`, `35%` (default), or `50%`
- **Dwell time:** `0.5 s`, `1 s` (default), `1.5 s`, or `2 s`

### Configuration file

Settings are stored at `~/.config/losk/config.toml` (or `$XDG_CONFIG_HOME/losk/config.toml`):

```toml
suggestions = true

[dwell]
delay_ms = 1000

[fade]
enabled = true
delay_secs = 10
opacity_percent = 35
```

You can also edit this file by hand for custom values beyond the menu presets, then restart `losk` for changes to take effect. Missing or partial files fill in defaults, and an unparseable file is ignored (and replaced the next time you change a setting in **Panel Options**) so a typo never prevents `losk` from starting.

| Key | Default | Valid range *(clamped)* | Description |
| --- | --- | --- | --- |
| `suggestions` | `true` | `true` / `false` | Show typing suggestions above the keys. |
| `dwell.delay_ms` | `1000` | `100`–`10000` | Milliseconds the pointer must rest before a dwell click. |
| `fade.enabled` | `true` | `true` / `false` | Enable fading after inactivity. |
| `fade.delay_secs` | `10` | `1`–`3600` | Seconds of inactivity before the panel starts fading. |
| `fade.opacity_percent` | `35` | `5`–`100` | Target opacity percentage when faded. |

Out-of-range numeric values are automatically clamped to the nearest limit.

### Environment variables

| Variable | Description |
| --- | --- |
| `XKB_DEFAULT_LAYOUT` *(and other `XKB_DEFAULT_*`)* | Keyboard layout used when no physical keyboard is connected (defaults to US English). |
| `LOSK_POWER_DRY_RUN` | Set to `1` or `true` to log power menu commands instead of executing them. |
| `RUST_LOG` | Controls log verbosity (defaults to `losk=info,warn`). |

## Troubleshooting

- **Pushing the pointer into the top-right corner does nothing:** Make sure `losk` is running (`pgrep -x losk`); the hot corner only exists while it does. Start it with `losk --hidden` and [add it to your compositor's autostart](#autostart-with-your-compositor). If it is running, check that nothing else, such as a bar or another hot corner, covers the very corner of the screen.
- **The keyboard opens, but clicks don't type into apps:** Your Wayland compositor may not support virtual keyboards. Run `losk` from a terminal and check for a `keys will only be logged` warning — the error message next to it explains why key injection could not start.
- **Wrong keyboard layout on a tablet or touchscreen:** Set `XKB_DEFAULT_LAYOUT` before launching (for example, `XKB_DEFAULT_LAYOUT=de losk`). When a physical keyboard is plugged in, `losk` automatically switches to its layout.
- **Power menu doesn't lock or suspend:** Power actions use `systemd-logind` (`loginctl` / `systemctl`). Run `LOSK_POWER_DRY_RUN=1 losk` to verify the commands without running them, or check terminal logs for command errors.
- **Resetting all settings:** Delete `$XDG_CONFIG_HOME/losk/config.toml` (usually `~/.config/losk/config.toml`) and restart `losk`.

## Development

After installing the [system dependencies](#1-install-system-dependencies), you can run, lint, and test from the workspace root:

```sh
cargo run -p losk                                         # run the app
cargo fmt --all --check                                   # check formatting
cargo clippy --workspace --all-targets -- -D warnings     # run lints
cargo test --workspace                                    # run all tests
```

### Project structure

`losk` is written in Rust using [gpui](https://gpui.rs) and organized into three workspace crates:

| Crate | Purpose |
| --- | --- |
| `crates/losk-core` | Platform-independent keyboard model: US Mac layout, key codes, sticky modifiers, caps lock, `fn` layer, typing suggestions, dwell clicking, auto-fade, and power menu state. |
| `crates/losk-inject` | Key event delivery via the Wayland `zwp_virtual_keyboard_v1` protocol using the seat's keymap (or `xkbcommon`'s default keymap when no physical keyboard is present). |
| `crates/losk` | The `gpui` desktop application: non-focusable `wlr-layer-shell` overlay panel, top-right hot corner, Panel Options UI, and TOML configuration persistence. |
