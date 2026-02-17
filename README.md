# keyring-unlock-rs

Unlock the GNOME keyring daemon from the command line. Rust rewrite of [gnome-keyring-unlock](https://codeberg.org/umglurf/gnome-keyring-unlock).

## Building

```sh
cargo build --release
```

The binary will be at `target/release/keyring-unlock-rs`.

## Usage

The binary reads the keyring password from stdin:

```sh
echo -n "your-password" | keyring-unlock-rs
```

Or from a file:

```sh
keyring-unlock-rs < /path/to/password-file
```

Or interactively (type password, then Ctrl+D):

```sh
keyring-unlock-rs
```

The program exits with code 0 on success and 1 on failure, with an error message printed to stderr.

## How it works

Connects to the gnome-keyring-daemon control socket (found via `$GNOME_KEYRING_CONTROL/control` or `$XDG_RUNTIME_DIR/keyring/control`) and sends an unlock command with the provided password using the daemon's binary protocol.

## Requirements

- Linux
- Running gnome-keyring-daemon
