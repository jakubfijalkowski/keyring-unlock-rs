use std::env;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process;

const CONTROL_OP_UNLOCK: u32 = 1;

const CONTROL_RESULT_OK: u32 = 0;
const CONTROL_RESULT_DENIED: u32 = 1;
const CONTROL_RESULT_FAILED: u32 = 2;

fn get_control_socket() -> Result<PathBuf, String> {
    if let Ok(val) = env::var("GNOME_KEYRING_CONTROL") {
        let path = PathBuf::from(val).join("control");
        if path.exists() {
            return Ok(path);
        }
    }
    if let Ok(val) = env::var("XDG_RUNTIME_DIR") {
        let path = PathBuf::from(val).join("keyring/control");
        if path.exists() {
            return Ok(path);
        }
    }
    Err("Unable to find control socket".into())
}

fn unlock_keyring() -> Result<(), String> {
    let mut pw = String::new();
    io::stdin()
        .read_to_string(&mut pw)
        .map_err(|e| format!("Error reading password from stdin: {e}"))?;
    let pw = pw.trim();

    let control_socket = get_control_socket()?;
    let mut stream = UnixStream::connect(&control_socket)
        .map_err(|e| format!("Error connecting to control socket: {e}"))?;

    // Write credentials byte
    stream
        .write_all(&[0u8])
        .map_err(|_| "Error writing credentials byte")?;

    let pw_bytes = pw.as_bytes();
    // oplen = 8 (packet size + op code) + 4 (password length field) + password bytes
    let oplen: u32 = 8 + 4 + pw_bytes.len() as u32;

    // Write packet length
    stream
        .write_all(&oplen.to_be_bytes())
        .map_err(|_| "Error sending data to gnome-keyring control")?;

    // Write op = UNLOCK
    stream
        .write_all(&CONTROL_OP_UNLOCK.to_be_bytes())
        .map_err(|_| "Error sending unlock to gnome-keyring control")?;

    // Write password length + password
    stream
        .write_all(&(pw_bytes.len() as u32).to_be_bytes())
        .map_err(|_| "Error sending password length to gnome-keyring control")?;
    stream
        .write_all(pw_bytes)
        .map_err(|_| "Error writing password to gnome-keyring control")?;

    // Read response
    let mut buf = [0u8; 4];
    stream
        .read_exact(&mut buf)
        .map_err(|_| "Error reading response length")?;
    let response_len = u32::from_be_bytes(buf);
    if response_len != 8 {
        return Err("Invalid response length".into());
    }

    stream
        .read_exact(&mut buf)
        .map_err(|_| "Error reading response code")?;
    let result = u32::from_be_bytes(buf);

    match result {
        CONTROL_RESULT_OK => Ok(()),
        CONTROL_RESULT_DENIED => Err("Unlock denied".into()),
        CONTROL_RESULT_FAILED => Err("Unlock failed".into()),
        _ => Err(format!("Unknown response: {result}")),
    }
}

fn main() {
    if let Err(e) = unlock_keyring() {
        eprintln!("{e}");
        process::exit(1);
    }
}
