//! Delivers key events to the focused application through the Wayland
//! `zwp_virtual_keyboard_v1` protocol.
//!
//! The virtual keyboard needs a keymap before it can send keys. losk reuses
//! the keymap the compositor gives the seat's physical keyboard, so injected
//! evdev codes mean the same thing as the user's own keys, whatever layout
//! they use. A seat with no keyboard at all (a tablet, a touchscreen kiosk)
//! gets xkbcommon's default keymap instead, until a keyboard turns up.
//!
//! Not every compositor derives modifier state from a virtual keyboard's key
//! events, so losk runs the keymap through xkbcommon itself and sends the
//! resulting modifier masks alongside the keys.

use std::io::{Seek as _, Write as _};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::fs::FileExt as _;
use std::time::Instant;

use anyhow::{Context as _, bail};
use losk_core::KeyEvent;
use wayland_client::protocol::{wl_keyboard, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy as _, QueueHandle, WEnum};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};
use xkbcommon::xkb;

/// Something that can deliver key events to the system.
pub trait Injector {
    fn send(&mut self, event: KeyEvent) -> anyhow::Result<()>;
}

/// An injector that only logs, for compositors without a virtual keyboard.
pub struct LogInjector;

impl Injector for LogInjector {
    fn send(&mut self, event: KeyEvent) -> anyhow::Result<()> {
        log::info!(
            "key {} {}",
            event.code.0,
            if event.pressed { "down" } else { "up" }
        );
        Ok(())
    }
}

#[derive(Default)]
struct State {
    seat: Option<wl_seat::WlSeat>,
    /// The seat's keyboard, while it has one; it delivers the keymap.
    seat_keyboard: Option<wl_keyboard::WlKeyboard>,
    manager: Option<ZwpVirtualKeyboardManagerV1>,
    /// The text of the latest xkb keymap from the seat keyboard.
    keymap: Option<Vec<u8>>,
    keymap_changed: bool,
    /// Modifier state of the virtual keyboard, tracked with the keymap.
    xkb: Option<xkb::State>,
}

/// Reads the keymap text behind a `wl_keyboard.keymap` fd.
fn read_keymap(fd: &OwnedFd, size: u32) -> std::io::Result<Vec<u8>> {
    // Read at an explicit offset: compositors may hand every client the same
    // open file, and moving its shared offset would break the next reader.
    let mut text = vec![0; size as usize];
    std::fs::File::from(fd.try_clone()?).read_exact_at(&mut text, 0)?;
    // The keymap is a NUL-terminated C string.
    let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    text.truncate(end);
    Ok(text)
}

/// xkbcommon's default keymap: the `XKB_DEFAULT_*` environment variables
/// if set, otherwise US English.
fn default_keymap() -> anyhow::Result<Vec<u8>> {
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let keymap =
        xkb::Keymap::new_from_names(&context, "", "", "", "", None, xkb::KEYMAP_COMPILE_NO_FLAGS)
            .context("could not compile the default keymap")?;
    Ok(keymap
        .get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1)
        .into_bytes())
}

/// Compiles keymap text into a fresh xkb state.
fn xkb_state(text: &[u8]) -> anyhow::Result<xkb::State> {
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let keymap = xkb::Keymap::new_from_string(
        &context,
        String::from_utf8(text.to_vec())?,
        xkb::KEYMAP_FORMAT_TEXT_V1,
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )
    .context("could not compile the seat keymap")?;
    Ok(xkb::State::new(&keymap))
}

/// A virtual keyboard on the compositor's default seat.
pub struct VirtualKeyboard {
    connection: Connection,
    queue: EventQueue<State>,
    state: State,
    keyboard: ZwpVirtualKeyboardV1,
    /// The keymap the virtual keyboard has now.
    uploaded: Option<Vec<u8>>,
    epoch: Instant,
}

impl VirtualKeyboard {
    /// Connects to the compositor named by `WAYLAND_DISPLAY`.
    pub fn connect() -> anyhow::Result<Self> {
        let connection =
            Connection::connect_to_env().context("could not connect to the Wayland compositor")?;
        let mut queue = connection.new_event_queue();
        let qh = queue.handle();
        connection.display().get_registry(&qh, ());
        let mut state = State::default();
        queue.roundtrip(&mut state)?;
        // The seat announces its capabilities once bound; a keyboard among
        // them gets a wl_keyboard (see the wl_seat handler below).
        queue.roundtrip(&mut state)?;

        let Some(manager) = state.manager.clone() else {
            bail!("the compositor does not support zwp_virtual_keyboard_manager_v1");
        };
        let Some(seat) = state.seat.clone() else {
            bail!("the compositor has no seat");
        };

        // The compositor sends the seat keyboard's keymap as soon as the
        // wl_keyboard is created. Fetch it before creating the virtual
        // keyboard: some compositors add that to the seat at once, and its
        // capability must not pass for a physical keyboard.
        if state.seat_keyboard.is_some() {
            queue.roundtrip(&mut state)?;
        }
        let keyboard = manager.create_virtual_keyboard(&seat, &qh, ());
        if state.keymap.is_none() {
            log::info!("no keymap from the seat; using the default keymap");
            state.keymap = Some(default_keymap()?);
        }

        let mut this = Self {
            connection,
            queue,
            state,
            keyboard,
            uploaded: None,
            epoch: Instant::now(),
        };
        this.upload_keymap()?;
        if this.state.seat_keyboard.is_none() {
            // Announce the (empty) modifier state now. Compositors make a
            // keyboard the seat's active one when it reports modifiers, so
            // focused apps get its keymap before the first key rather than
            // with it; on a seat with no other keyboard, that first key was
            // lost otherwise. Not on a seat that has a keyboard: there it
            // would clear the user's Caps Lock and layout group.
            this.keyboard.modifiers(0, 0, 0, 0);
        }
        this.connection.flush()?;
        Ok(this)
    }

    /// Hands the latest seat keymap to the virtual keyboard, unless it
    /// already has it.
    fn upload_keymap(&mut self) -> anyhow::Result<()> {
        self.state.keymap_changed = false;
        let Some(text) = &self.state.keymap else {
            return Ok(());
        };
        // Once the virtual keyboard is the seat's active keyboard, wlroots
        // sends its keymap back to every client, this one included.
        // Uploading it again would bounce it back once more, and resets the
        // compositor's modifier state each time.
        if self.uploaded.as_ref() == Some(text) {
            log::debug!("keymap unchanged ({} bytes)", text.len());
            return Ok(());
        }
        log::debug!("uploading keymap ({} bytes)", text.len());
        // Send a file of our own: the protocol hands the fd to the compositor,
        // and the seat's fd may be shared with or sealed by other clients.
        let mut file = tempfile::tempfile().context("could not create a keymap file")?;
        file.write_all(text)?;
        file.write_all(&[0])?;
        // Compositors mmap the keymap, but one that read() it would start at
        // the offset we leave.
        file.rewind()?;
        let size = u32::try_from(text.len() + 1).context("keymap too large")?;
        self.keyboard
            .keymap(wl_keyboard::KeymapFormat::XkbV1.into(), file.as_fd(), size);
        self.state.xkb = match xkb_state(text) {
            Ok(state) => Some(state),
            Err(err) => {
                log::warn!("modifiers will not be sent: {err:#}");
                None
            }
        };
        self.uploaded = Some(text.clone());
        Ok(())
    }

    /// Reads events that arrived since the last call without blocking, so a
    /// layout switch reaches the virtual keyboard.
    fn poll(&mut self) -> anyhow::Result<()> {
        self.connection.flush()?;
        if let Some(guard) = self.connection.prepare_read() {
            // Nothing to read is the common case, not an error.
            if let Err(err) = guard.read()
                && !matches!(err, wayland_client::backend::WaylandError::Io(ref io)
                    if io.kind() == std::io::ErrorKind::WouldBlock)
            {
                return Err(err.into());
            }
        }
        let before = self.state.seat_keyboard.as_ref().map(|k| k.id());
        self.queue.dispatch_pending(&mut self.state)?;
        let after = self.state.seat_keyboard.as_ref().map(|k| k.id());
        // Compare objects, not presence: while idle, one keyboard may have
        // been unplugged and another plugged in.
        if after.is_some() && after != before {
            // A keyboard just appeared and we asked for it: wait for its
            // keymap, so the key about to be sent uses it. Otherwise the key
            // would make the virtual keyboard active again, and its keymap
            // echo would arrive after the new one and replace it.
            self.queue.roundtrip(&mut self.state)?;
        }
        // The virtual keyboard still has a working keymap; dropping the key
        // instead could leave a key or modifier stuck down.
        if self.state.keymap_changed
            && let Err(err) = self.upload_keymap()
        {
            log::warn!("could not update the keymap: {err:#}");
        }
        Ok(())
    }

    fn time(&self) -> u32 {
        // Wrapping is fine: clients only compare nearby timestamps.
        self.epoch.elapsed().as_millis() as u32
    }
}

impl Injector for VirtualKeyboard {
    fn send(&mut self, event: KeyEvent) -> anyhow::Result<()> {
        self.poll()?;
        let state = if event.pressed {
            wl_keyboard::KeyState::Pressed
        } else {
            wl_keyboard::KeyState::Released
        };
        log::debug!(
            "key {} {}",
            event.code.0,
            if event.pressed { "down" } else { "up" }
        );
        self.keyboard
            .key(self.time(), u32::from(event.code.0), state.into());
        if let Some(xkb) = &mut self.state.xkb {
            let direction = if event.pressed {
                xkb::KeyDirection::Down
            } else {
                xkb::KeyDirection::Up
            };
            // xkb keycodes are evdev codes offset by 8.
            let changed = xkb.update_key((u32::from(event.code.0) + 8).into(), direction);
            if changed != 0 {
                self.keyboard.modifiers(
                    xkb.serialize_mods(xkb::STATE_MODS_DEPRESSED),
                    xkb.serialize_mods(xkb::STATE_MODS_LATCHED),
                    xkb.serialize_mods(xkb::STATE_MODS_LOCKED),
                    xkb.serialize_layout(xkb::STATE_LAYOUT_EFFECTIVE),
                );
            }
        }
        self.connection.flush()?;
        Ok(())
    }
}

impl Drop for VirtualKeyboard {
    fn drop(&mut self) {
        self.keyboard.destroy();
        let _ = self.connection.flush();
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_seat" if state.seat.is_none() => {
                    state.seat = Some(registry.bind(name, version.min(7), qh, ()));
                }
                "zwp_virtual_keyboard_manager_v1" => {
                    state.manager = Some(registry.bind(name, 1, qh, ()));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Keymap {
            format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1),
            fd,
            size,
        } = event
        {
            match read_keymap(&fd, size) {
                Ok(text) => {
                    log::debug!("seat keymap ({} bytes)", text.len());
                    state.keymap = Some(text);
                    state.keymap_changed = true;
                }
                Err(err) => log::warn!("could not read the seat keymap: {err:#}"),
            }
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        else {
            return;
        };
        let has_keyboard = capabilities.contains(wl_seat::Capability::Keyboard);
        log::debug!("seat capabilities: {capabilities:?}");
        if has_keyboard && state.seat_keyboard.is_none() {
            // A keyboard was there at startup or was just plugged in: follow
            // its keymap from now on.
            state.seat_keyboard = Some(seat.get_keyboard(qh, ()));
        } else if !has_keyboard && let Some(keyboard) = state.seat_keyboard.take() {
            // Keep typing with the keymap we have.
            if keyboard.version() >= 3 {
                keyboard.release();
            }
        }
    }
}

impl Dispatch<ZwpVirtualKeyboardManagerV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ZwpVirtualKeyboardManagerV1,
        _: <ZwpVirtualKeyboardManagerV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpVirtualKeyboardV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ZwpVirtualKeyboardV1,
        _: <ZwpVirtualKeyboardV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_keymap_compiles() {
        let text = default_keymap().unwrap();
        assert!(text.starts_with(b"xkb_keymap"));
        let mut state = xkb_state(&text).unwrap();
        // Shift (evdev 42) is a modifier in any sensible default.
        state.update_key(xkb::Keycode::new(42 + 8), xkb::KeyDirection::Down);
        assert_ne!(state.serialize_mods(xkb::STATE_MODS_DEPRESSED), 0);
    }

    #[test]
    fn reads_keymap_text_without_moving_the_offset() {
        use std::io::{Read as _, Seek as _};
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(b"xkb_keymap {};\0junk").unwrap();
        file.rewind().unwrap();
        let fd = OwnedFd::from(file.try_clone().unwrap());
        let text = read_keymap(&fd, 19).unwrap();
        assert_eq!(text, b"xkb_keymap {};");
        // Another reader of the same open file still starts at the top.
        let mut first = [0; 3];
        file.read_exact(&mut first).unwrap();
        assert_eq!(&first, b"xkb");
    }
}
