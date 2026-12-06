# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Overview

Rust rewrite of [gnome-keyring-unlock](https://codeberg.org/umglurf/gnome-keyring-unlock). Unlocks the GNOME keyring by reading a password from stdin and sending it to the gnome-keyring-daemon control socket via its binary protocol over a Unix domain socket.

## Build Commands

- `cargo build` — build debug binary
- `cargo build --release` — build release binary
- `cargo check` — type-check without producing a binary
- `cargo test` — run unit tests
- `cargo fmt` — format
- `cargo clippy --all-targets -- -D warnings` — lint (CI fails on any warning)

## Architecture

Single-file binary (`src/main.rs`) with zero external dependencies. Uses only `std` (Unix sockets, byte-level I/O). Errors are a single `Error` enum; `main` returns `ExitCode`. The protocol exchange (`unlock`) is generic over `Read + Write`, so tests drive it through `UnixStream::pair()` with a fake daemon thread.

The gnome-keyring control protocol is a big-endian binary format over a Unix socket:
1. Send a credentials byte (0x00)
2. Send packet: `[packet_length: u32][op_code: u32][password_length: u32][password_bytes]`
3. Read response: `[response_length: u32][result_code: u32]`

The control socket is the first of `$GNOME_KEYRING_CONTROL/control` and `$XDG_RUNTIME_DIR/keyring/control` that is a Unix socket.

## Notes

- Uses Rust edition 2024 and targets only the latest stable Rust: `rust-version` in `Cargo.toml` tracks current stable, so the newest language features and std APIs are fair game (bump `rust-version` when adopting one)
- Lints are configured in `Cargo.toml` (`[lints]`): `clippy::pedantic` is on and `unsafe_code` is forbidden
- CI: `.github/workflows/ci.yml` (fmt, clippy, tests on latest stable)
- Linux-only (`std::os::unix`)
