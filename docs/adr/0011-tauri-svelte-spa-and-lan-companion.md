# Tauri v2 desktop app, Svelte 5 SPA, and opt-in LAN/PWA Companion

> Supersedes [ADR 0003](0003-rust-server-browser-player.md), [ADR 0005](0005-html-pages.md), and [ADR 0009](0009-this-computer-only.md).

## Decision

Vesper ships as a single-click installable desktop application built with **Tauri v2** wrapping a refactored Rust workspace (`crates/core`, `crates/storage`, `crates/plugin-runtime`), paired with a **Svelte 5 + TypeScript + Vite** SPA (`apps/web`).

The Rust core exposes a local HTTP JSON + media-carry API (preserving ADR 0002's fresh-stream resolution and local byte-carry proxy). Both the Tauri desktop WebView and the opt-in **LAN/PWA Companion** render the exact same Svelte 5 SPA against this API.

- **Default binding:** Loopback (`127.0.0.1`) only.
- **Opt-in Companion:** Disabled by default. When enabled, Settings generates a 1-click **Pair Device** QR code containing a short-lived pairing token. Scanning it mints a revocable per-device HTTP-only session cookie so the Operator can use Vesper from a phone or tablet on the same LAN or Tailscale network without exposing an open port.
- **Public multi-user instances:** Remain strictly out of scope.
- **Distribution:** Direct Ed25519-signed desktop installers (Windows, macOS, Linux) outside mainstream app stores, with a clear path to sideloaded Android APKs via Tauri v2 Mobile later.

## Considered options

- Keep terminal-launched `cargo run` + server-rendered HTML (blocks non-technical adoption, persistent mini-player, and smooth Clips/player UX).
- React 19 + Vite SPA (viable, but heavier runtime and bundle than Svelte 5 for a local media/timeline-heavy app).
- Open LAN port protected only by a shared PIN (weaker security on shared Wi-Fi and worse onboarding than QR pairing).
