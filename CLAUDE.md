# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Overview

Rust rewrite of [gnome-keyring-unlock](https://codeberg.org/umglurf/gnome-keyring-unlock). Unlocks the GNOME keyring by reading a password from stdin and sending it to the gnome-keyring-daemon control socket via its binary protocol over a Unix domain socket.

## Build Commands

- `cargo build` — build debug binary
- `cargo build --release` — build release binary
- `cargo check` — type-check without producing a binary
- `cargo clippy` — lint

## Architecture

Single-file binary (`src/main.rs`) with zero external dependencies. Uses only `std` (Unix sockets, byte-level I/O).

The gnome-keyring control protocol is a big-endian binary format over a Unix socket:
1. Send a credentials byte (0x00)
2. Send packet: `[packet_length: u32][op_code: u32][password_length: u32][password_bytes]`
3. Read response: `[response_length: u32][result_code: u32]`

The control socket is located at `$GNOME_KEYRING_CONTROL/control` or `$XDG_RUNTIME_DIR/keyring/control`.

## Notes

- Uses Rust edition 2024
- Linux-only (`std::os::unix`)
