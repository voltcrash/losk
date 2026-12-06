# losk

Linux on-screen keyboard, written in Rust with [gpui](https://gpui.rs).

losk behaves like the macOS Accessibility Keyboard: a full keyboard with a
function row, sticky modifiers, typing suggestions, dwell clicking and
fade-out after inactivity. Push the pointer into the top-right corner of the
screen (the hot corner) to show or hide it.

## Status

Early work. The workspace currently contains:

- `crates/losk-core`: the platform-independent model: the Mac US layout,
  evdev key codes and the keyboard state machine (sticky modifiers, caps
  lock, the `fn` layer).
- `crates/losk`: the gpui app. It draws the keyboard in a wlr-layer-shell
  panel at the bottom of the screen that never takes keyboard focus.

## Keyboard behaviour

| Action | Result |
| --- | --- |
| Click a modifier once | Latched: applies to the next key, then turns off |
| Click it again | Locked: applies until clicked a third time |
| `fn` + function row | F1–F12 instead of brightness, media and volume |
| `fn` + arrows | home, end, page up, page down |
| `fn` + delete | forward delete |

On Linux, control is Ctrl, option is Alt and command is Super.

## Requirements

A Wayland compositor with `zwlr_layer_shell_v1` (Sway, Hyprland, niri,
KDE Plasma, river, labwc and most wlroots compositors).

## Development

gpui links against a few system libraries. On Fedora:

```sh
sudo dnf install libxkbcommon-devel libxkbcommon-x11-devel wayland-devel \
  fontconfig-devel freetype-devel vulkan-loader-devel
```

On Debian or Ubuntu:

```sh
sudo apt install libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libfontconfig-dev libfreetype-dev libx11-xcb-dev libvulkan-dev
```

Then:

```sh
cargo run -p losk
cargo test --workspace
```
