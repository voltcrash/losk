//! Lets later `losk` invocations control the one already running, through a
//! Unix socket in the session's runtime directory.
//!
//! Only one losk may run per Wayland session: a second one would add a
//! second hot corner and keyboard. Starting losk again, or running
//! `losk --toggle` from a compositor keybinding, instead sends the running
//! one a command.

use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What a later invocation asks the running losk to do.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Show,
    Hide,
    Toggle,
}

impl Command {
    fn as_str(self) -> &'static str {
        match self {
            Command::Show => "show",
            Command::Hide => "hide",
            Command::Toggle => "toggle",
        }
    }

    fn parse(line: &str) -> Option<Self> {
        match line.trim() {
            "show" => Some(Command::Show),
            "hide" => Some(Command::Hide),
            "toggle" => Some(Command::Toggle),
            _ => None,
        }
    }
}

/// Where the control socket lives: one per Wayland display, so separate
/// sessions of the same user each get their own losk.
pub fn socket_path() -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
    let display = std::env::var_os("WAYLAND_DISPLAY").unwrap_or_else(|| "wayland-0".into());
    // WAYLAND_DISPLAY may be an absolute path to the compositor socket.
    let display = Path::new(&display)
        .file_name()?
        .to_string_lossy()
        .into_owned();
    Some(Path::new(&runtime).join(format!("losk-{display}.sock")))
}

/// The outcome of trying to become the running losk.
pub enum Claim {
    /// Nobody else is running: listen here for commands.
    Owner(UnixListener),
    /// Another losk is running; this is a connection to it.
    Running(UnixStream),
}

/// Becomes the running losk at `path`, unless another one answers there.
pub fn claim(path: &Path) -> io::Result<Claim> {
    match UnixListener::bind(path) {
        Ok(listener) => return Ok(Claim::Owner(listener)),
        Err(err) if err.kind() != io::ErrorKind::AddrInUse => return Err(err),
        Err(_) => {}
    }
    match UnixStream::connect(path) {
        Ok(stream) => Ok(Claim::Running(stream)),
        // Left behind by a losk that was killed: take it over.
        Err(err) if err.kind() == io::ErrorKind::ConnectionRefused => {
            std::fs::remove_file(path)?;
            UnixListener::bind(path).map(Claim::Owner)
        }
        Err(err) => Err(err),
    }
}

/// Sends `command` to the running losk.
pub fn send(mut stream: UnixStream, command: Command) -> io::Result<()> {
    writeln!(stream, "{}", command.as_str())
}

/// Reads one command from a connection. A client may connect and close
/// without a command (`losk --hidden` while losk runs), which is `None`.
pub fn receive(stream: UnixStream) -> io::Result<Option<Command>> {
    // A client that connects and says nothing must not stall the listener.
    stream.set_read_timeout(Some(Duration::from_secs(1)))?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    if line.trim().is_empty() {
        return Ok(None);
    }
    Command::parse(&line).map(Some).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unknown command {:?}", line.trim()),
        )
    })
}

/// Accepts commands on `listener` for as long as the process runs, passing
/// each one to `handle`. Blocks, so run it on its own thread.
pub fn serve(listener: UnixListener, mut handle: impl FnMut(Command)) {
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(stream) => stream,
            Err(err) => {
                log::warn!("control socket: {err}");
                continue;
            }
        };
        match receive(stream) {
            Ok(Some(command)) => handle(command),
            Ok(None) => {}
            Err(err) => log::warn!("control socket: {err}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_round_trip() {
        for command in [Command::Show, Command::Hide, Command::Toggle] {
            assert_eq!(Command::parse(command.as_str()), Some(command));
        }
        assert_eq!(Command::parse("toggle\n"), Some(Command::Toggle));
        assert_eq!(Command::parse("explode"), None);
    }

    #[test]
    fn the_first_claim_owns_the_socket_and_later_ones_reach_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("losk.sock");

        let Claim::Owner(listener) = claim(&path).unwrap() else {
            panic!("the first claim should own the socket");
        };
        let Claim::Running(stream) = claim(&path).unwrap() else {
            panic!("a second claim should find the first");
        };
        send(stream, Command::Toggle).unwrap();
        let (incoming, _) = listener.accept().unwrap();
        assert_eq!(receive(incoming).unwrap(), Some(Command::Toggle));
    }

    #[test]
    fn a_stale_socket_is_taken_over() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("losk.sock");
        // Dropping the listener leaves the socket file behind, as a killed
        // losk would.
        drop(UnixListener::bind(&path).unwrap());
        assert!(path.exists());
        assert!(matches!(claim(&path).unwrap(), Claim::Owner(_)));
    }

    #[test]
    fn a_client_may_close_without_a_command() {
        let (client, server) = UnixStream::pair().unwrap();
        drop(client);
        assert_eq!(receive(server).unwrap(), None);
    }

    #[test]
    fn an_unknown_command_is_an_error() {
        let (mut client, server) = UnixStream::pair().unwrap();
        writeln!(client, "explode").unwrap();
        assert!(receive(server).is_err());
    }

    #[test]
    fn a_silent_client_times_out() {
        let (_client, server) = UnixStream::pair().unwrap();
        assert!(receive(server).is_err());
    }
}
