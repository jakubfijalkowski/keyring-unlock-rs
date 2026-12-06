# keyring-unlock-rs

Unlock the GNOME keyring daemon from the command line. Rust rewrite of [gnome-keyring-unlock](https://codeberg.org/umglurf/gnome-keyring-unlock).

## Building

Requires the latest stable Rust.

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

Leading and trailing whitespace (such as the trailing newline from a password file) is stripped from the password.

The program exits with code 0 on success and 1 on failure, with an error message printed to stderr.

## How it works

Connects to the gnome-keyring-daemon control socket (the first of `$GNOME_KEYRING_CONTROL/control` and `$XDG_RUNTIME_DIR/keyring/control` that is a Unix socket) and sends an unlock command with the provided password using the daemon's binary protocol.

## Requirements

- Linux
- Running gnome-keyring-daemon

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

CI runs these on every push and pull request.

## License

GPL-3.0-or-later, same as the original [gnome-keyring-unlock](https://codeberg.org/umglurf/gnome-keyring-unlock). See [LICENSE](LICENSE).
