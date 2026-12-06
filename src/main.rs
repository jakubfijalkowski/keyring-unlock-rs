//! Unlocks the GNOME keyring by sending a password read from stdin to the
//! `gnome-keyring-daemon` control socket.

use std::env;
use std::error;
use std::ffi::OsString;
use std::fmt;
use std::io::{self, Read, Write};
use std::os::unix::fs::FileTypeExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Control operation that unlocks the login keyring.
const CONTROL_OP_UNLOCK: u32 = 1;

const CONTROL_RESULT_OK: u32 = 0;
const CONTROL_RESULT_DENIED: u32 = 1;
const CONTROL_RESULT_FAILED: u32 = 2;
const CONTROL_RESULT_NO_DAEMON: u32 = 3;

/// Packet length field + op code field.
const PACKET_HEADER_LEN: u32 = 8;
/// Response length field + result code field.
const RESPONSE_LEN: u32 = 8;

#[derive(Debug)]
enum Error {
    ReadPassword(io::Error),
    PasswordTooLong,
    SocketNotFound,
    Connect(io::Error),
    Send(io::Error),
    Receive(io::Error),
    InvalidResponseLength(u32),
    Denied,
    Failed,
    NoDaemon,
    UnknownResult(u32),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadPassword(e) => write!(f, "Error reading password from stdin: {e}"),
            Self::PasswordTooLong => f.write_str("Password is too long"),
            Self::SocketNotFound => f.write_str("Unable to find control socket"),
            Self::Connect(e) => write!(f, "Error connecting to control socket: {e}"),
            Self::Send(e) => write!(f, "Error sending data to gnome-keyring control: {e}"),
            Self::Receive(e) => write!(f, "Error reading response from gnome-keyring control: {e}"),
            Self::InvalidResponseLength(len) => write!(f, "Invalid response length: {len}"),
            Self::Denied => f.write_str("Unlock denied"),
            Self::Failed => f.write_str("Unlock failed"),
            Self::NoDaemon => f.write_str("No gnome-keyring daemon"),
            Self::UnknownResult(code) => write!(f, "Unknown response: {code}"),
        }
    }
}

impl error::Error for Error {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::ReadPassword(e) | Self::Connect(e) | Self::Send(e) | Self::Receive(e) => Some(e),
            _ => None,
        }
    }
}

/// Lists the possible control socket paths, in order of preference.
fn control_socket_candidates(
    gnome_keyring_control: Option<OsString>,
    xdg_runtime_dir: Option<OsString>,
) -> impl Iterator<Item = PathBuf> {
    let from_control = gnome_keyring_control.map(|dir| PathBuf::from(dir).join("control"));
    let from_runtime_dir =
        xdg_runtime_dir.map(|dir| PathBuf::from(dir).join("keyring").join("control"));
    from_control.into_iter().chain(from_runtime_dir)
}

fn is_socket(path: &Path) -> bool {
    path.metadata().is_ok_and(|m| m.file_type().is_socket())
}

fn find_control_socket() -> Result<PathBuf, Error> {
    control_socket_candidates(
        env::var_os("GNOME_KEYRING_CONTROL"),
        env::var_os("XDG_RUNTIME_DIR"),
    )
    .find(|path| is_socket(path))
    .ok_or(Error::SocketNotFound)
}

/// Encodes an unlock packet:
/// `[packet_length: u32][op_code: u32][password_length: u32][password]`, all big-endian.
fn encode_unlock_packet(password: &[u8]) -> Result<Vec<u8>, Error> {
    let password_len = u32::try_from(password.len()).map_err(|_| Error::PasswordTooLong)?;
    let packet_len = (PACKET_HEADER_LEN + 4)
        .checked_add(password_len)
        .ok_or(Error::PasswordTooLong)?;

    let mut packet = Vec::with_capacity(12 + password.len());
    packet.extend_from_slice(&packet_len.to_be_bytes());
    packet.extend_from_slice(&CONTROL_OP_UNLOCK.to_be_bytes());
    packet.extend_from_slice(&password_len.to_be_bytes());
    packet.extend_from_slice(password);
    Ok(packet)
}

fn read_u32(reader: &mut impl Read) -> Result<u32, Error> {
    let mut buf = [0u8; 4];
    reader.read_exact(&mut buf).map_err(Error::Receive)?;
    Ok(u32::from_be_bytes(buf))
}

/// Runs the unlock exchange with the daemon over an already connected stream.
fn unlock(stream: &mut (impl Read + Write), password: &[u8]) -> Result<(), Error> {
    let packet = encode_unlock_packet(password)?;

    // The daemon expects a single NUL byte first, used to check peer credentials.
    stream.write_all(&[0]).map_err(Error::Send)?;
    stream.write_all(&packet).map_err(Error::Send)?;
    stream.flush().map_err(Error::Send)?;

    let response_len = read_u32(stream)?;
    if response_len != RESPONSE_LEN {
        return Err(Error::InvalidResponseLength(response_len));
    }

    match read_u32(stream)? {
        CONTROL_RESULT_OK => Ok(()),
        CONTROL_RESULT_DENIED => Err(Error::Denied),
        CONTROL_RESULT_FAILED => Err(Error::Failed),
        CONTROL_RESULT_NO_DAEMON => Err(Error::NoDaemon),
        code => Err(Error::UnknownResult(code)),
    }
}

fn run() -> Result<(), Error> {
    let mut password = String::new();
    io::stdin()
        .read_to_string(&mut password)
        .map_err(Error::ReadPassword)?;

    let socket = find_control_socket()?;
    let mut stream = UnixStream::connect(socket).map_err(Error::Connect)?;
    unlock(&mut stream, password.trim().as_bytes())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::net::UnixListener;
    use std::thread;

    /// Plays the daemon side: reads the full request, then replies with `response`.
    fn fake_daemon(response: Vec<u8>) -> (UnixStream, thread::JoinHandle<Vec<u8>>) {
        let (client, mut server) = UnixStream::pair().unwrap();
        let handle = thread::spawn(move || {
            let mut credentials = [0u8; 1];
            server.read_exact(&mut credentials).unwrap();
            let packet_len = read_u32(&mut server).unwrap();
            let mut rest = vec![0u8; packet_len as usize - 4];
            server.read_exact(&mut rest).unwrap();
            server.write_all(&response).unwrap();

            let mut request = credentials.to_vec();
            request.extend_from_slice(&packet_len.to_be_bytes());
            request.extend_from_slice(&rest);
            request
        });
        (client, handle)
    }

    fn response(len: u32, code: u32) -> Vec<u8> {
        [len.to_be_bytes(), code.to_be_bytes()].concat()
    }

    #[test]
    fn encodes_unlock_packet() {
        let packet = encode_unlock_packet(b"hunter2").unwrap();
        let expected: Vec<u8> = [
            &19u32.to_be_bytes()[..],
            &CONTROL_OP_UNLOCK.to_be_bytes(),
            &7u32.to_be_bytes(),
            b"hunter2",
        ]
        .concat();
        assert_eq!(packet, expected);
    }

    #[test]
    fn sends_credentials_byte_then_packet() {
        let (mut client, daemon) = fake_daemon(response(RESPONSE_LEN, CONTROL_RESULT_OK));
        unlock(&mut client, b"pw").unwrap();

        let request = daemon.join().unwrap();
        assert_eq!(request[0], 0);
        assert_eq!(request[1..], encode_unlock_packet(b"pw").unwrap());
    }

    fn unlock_with_response(response: Vec<u8>) -> Result<(), Error> {
        let (mut client, daemon) = fake_daemon(response);
        let result = unlock(&mut client, b"pw");
        daemon.join().unwrap();
        result
    }

    fn unlock_with_result(code: u32) -> Result<(), Error> {
        unlock_with_response(response(RESPONSE_LEN, code))
    }

    #[test]
    fn maps_result_codes() {
        assert!(unlock_with_result(CONTROL_RESULT_OK).is_ok());
        assert!(matches!(
            unlock_with_result(CONTROL_RESULT_DENIED),
            Err(Error::Denied)
        ));
        assert!(matches!(
            unlock_with_result(CONTROL_RESULT_FAILED),
            Err(Error::Failed)
        ));
        assert!(matches!(
            unlock_with_result(CONTROL_RESULT_NO_DAEMON),
            Err(Error::NoDaemon)
        ));
        assert!(matches!(
            unlock_with_result(42),
            Err(Error::UnknownResult(42))
        ));
    }

    #[test]
    fn rejects_unexpected_response_length() {
        let result = unlock_with_response(response(12, CONTROL_RESULT_OK));
        assert!(matches!(result, Err(Error::InvalidResponseLength(12))));
    }

    #[test]
    fn reports_truncated_response() {
        // The daemon closes its end after sending only the length field.
        let result = unlock_with_response(RESPONSE_LEN.to_be_bytes().to_vec());
        assert!(matches!(result, Err(Error::Receive(_))));
    }

    #[test]
    fn prefers_gnome_keyring_control_over_runtime_dir() {
        let candidates: Vec<_> =
            control_socket_candidates(Some("/a".into()), Some("/b".into())).collect();
        assert_eq!(
            candidates,
            [
                PathBuf::from("/a/control"),
                PathBuf::from("/b/keyring/control")
            ]
        );
        assert_eq!(control_socket_candidates(None, None).count(), 0);
    }

    #[test]
    fn only_accepts_sockets() {
        let dir = env::temp_dir().join(format!("keyring-unlock-rs-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let socket = dir.join("control");
        let file = dir.join("file");
        let _ = fs::remove_file(&socket);
        let _listener = UnixListener::bind(&socket).unwrap();
        fs::write(&file, b"").unwrap();

        assert!(is_socket(&socket));
        assert!(!is_socket(&file));
        assert!(!is_socket(&dir.join("missing")));

        fs::remove_dir_all(&dir).unwrap();
    }
}
