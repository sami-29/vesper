# Vesper

A **local-first, content-neutral, privacy-first multi-source media hub** built with Rust, Tauri v2, and Svelte 5.

Vesper ships completely empty of third-party site scrapers and requires zero cloud accounts. Operators install signed external **Source Packs** (via manifest URL or QR) or bridge local extractors (`yt-dlp`, `gallery-dl`) over a Stremio-style HTTP addon interface.

## Highlights

- **Encrypted Local Vault (`crates/vesper-storage`):** SQLite running in-memory and atomically flushed to disk inside an authenticated **AES-256-GCM** envelope (`VESPERV1`), keyed via the OS secure keychain with support for an isolated **Decoy Vault** and portable passphrase-encrypted `.vault` backup/restore.
- **Sandboxed External Plugins (`crates/vesper-plugin-runtime`):** Pure-Rust ECMAScript sandbox (`boa_engine`) with loop limits, zero filesystem/shell access, strict `allowed_domains` + private/loopback IP blocking, Ed25519 manifest signature verification, Rust `scraper`-backed HTML selectors, and a Stremio-style HTTP addon bridge.
- **Zero-GPU Local Taste Graph & Deduplication (`crates/vesper-core`):** Unified cross-source Creator following, Boolean namespaced tag filtering (`tag:a -tag:b creator:c`), exponential-decay local **For You** ranking, and cross-source duplicate collapsing (`dHash` + duration + title similarity) with a multi-source switcher.
- **Flagship Power Player (`apps/web`):** Direct MP4 + HLS (`hls.js`) with automatic local byte-carry fallback, WebVTT sprite-sheet timeline scrubbing, searchable timestamped **Markers** (`M`), saveable **A–B Loops** (`[`/`]`), `,`/`.` frame-step, **Persistent Mini-Player** across **Watch / Clips / Read** Modes, cross-source queues, `Ctrl+K` instant Vault search, and double-Esc Panic Cover.
- **Desktop + Opt-In LAN/PWA Companion (`apps/desktop`):** Tauri v2 single-click installers plus an opt-in 1-scan QR-paired mobile PWA Companion with revocable per-device tokens.

## Workspace Layout

```text
crates/
  vesper-core/            Domain models, Taste Graph, dHash dedup, HLS carry, Companion pairing
  vesper-storage/         AES-256-GCM encrypted SQLite Vault, OS keychain, Decoy Vault, FTS5
  vesper-plugin-runtime/  Sandboxed Boa JS host, Ed25519 verifier, HTTP addon bridge, Demo plugin
  vesper-server/          Axum local JSON + stream-carry API server
apps/
  web/                    Svelte 5 + TypeScript + Vite SPA (desktop & LAN/PWA Companion)
  desktop/                Tauri v2 native desktop shell
source-pack/              Reference external Source Pack template (content-neutral PeerTube demo)
docs/adr/                 Architectural Decision Records (ADRs 0001–0015)
```

## Quickstart

### Run locally (Web + Rust API)
```sh
cd apps/web && npm install && npm run build && cd ../..
cargo run -p vesper-server
# Open http://127.0.0.1:8420
```

### Run as a Tauri v2 Desktop App
```sh
cargo install tauri-cli --version "^2"
cd apps/desktop
cargo tauri dev     # or: cargo tauri build
```

### Test & Lint
```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cd apps/web && npm run check && npm run build
```
