# Vesper Desktop (Tauri v2)

Wraps `crates/vesper-server` (in-process on `127.0.0.1:8420`, backed by `OsKeychain` + AES-256-GCM encrypted `Vault`) and `apps/web` (Svelte 5 SPA) into single-click desktop installers for Windows, macOS, and Linux.

## Prerequisites
- Rust toolchain + platform WebView (WebView2 on Windows, WebKit on macOS/Linux)
- Node.js 20+
- Tauri CLI: `cargo install tauri-cli --version "^2"`

## Development
```sh
cd apps/desktop
cargo tauri dev
```

## Production Installers
```sh
cd apps/desktop
cargo tauri build
```
