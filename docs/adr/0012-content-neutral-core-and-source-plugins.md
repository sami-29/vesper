# Content-neutral core and sandboxed external Source Plugins

> Supersedes [ADR 0010](0010-sources-ship-in-the-frontend.md).

## Decision

The Vesper core application and repository ship **100% content-neutral** with zero bundled third-party adult scrapers. All site-specific listing, search, and Stream resolution logic lives in external, versioned, hot-updatable **Source Packs** installed explicitly by the Operator via manifest URL or QR code.

Plugins execute in a hybrid runtime (`crates/plugin-runtime`):
1. **Primary — Embedded sandboxed JS/TS runtime (pure-Rust `boa_engine`):** Zero Node.js and zero native C/libclang build dependencies for end users or contributors across Windows, macOS, Linux, and mobile, hot-updatable without rebuilding Rust. Each plugin declares a manifest (`manifest.json`) listing its supported Modes (`watch`, `clips`, `read`), required network domains, and optional Session fields. Host APIs expose only domain-allowlisted HTTP fetch (blocking loopback/private IPs), Rust `scraper`-backed HTML/DOM selection, and scoped KV storage — never filesystem, shell, or arbitrary network access.
2. **Secondary — Stremio-style stateless HTTP addon bridge:** Power users can point Vesper at a local or self-hosted HTTP addon (`/manifest.json`, `/catalog`, `/meta`, `/stream`) to bridge `yt-dlp`, `gallery-dl`, or custom extractors.

**First-run onboarding** avoids an empty-screen dead end by offering an optional benign open-media demo Source (e.g., PeerTube / Wikimedia Commons) alongside a 1-click "Add Source Pack" URL/QR importer. The existing 8 Rust scrapers are extracted into a separate `source-pack/` plugin template ready to be hosted in its own repository.

## Considered options

- Keep all scrapers compiled into the Rust binary (every upstream DOM change breaks the app until a binary release; creates GitHub/payment/distribution risk).
- WebAssembly (WASM) plugins only (heavier authoring/debugging loop for rapid scraper hotfixes).
- HTTP addons only (breaks the single-click local desktop experience).
