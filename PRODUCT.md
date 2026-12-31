# Product: Vesper

<!-- impeccable:product-schema 1 -->

## Platform

Local-first desktop application (**Tauri v2** wrapping a Rust core + **Svelte 5** SPA) with an opt-in **LAN/PWA Companion** for phones and tablets on the operator's own network.

## Users

Privacy-conscious individuals who want one fast, calm, unified media application on their own hardware — without browser tab chaos, ad networks, algorithmic tracking, or cloud accounts.

## Product Purpose

Turn fragmented, ad-heavy upstream media sites into one private, compounding local media hub ("Grayjay meets Stash for streaming"). Vesper brings cross-source creator following, a 100% local taste engine, cross-source duplicate collapsing, and a power-user player into a single installable application that ships completely content-neutral and loads media sources through hot-updatable external plugins.

## Positioning

Vesper is an open-source, content-neutral, local-first multi-source media frontend. The core application bundles zero third-party site scrapers and requires zero cloud accounts. Operators install signed external **Source Packs** (via manifest URL or QR code) or bridge local extractors (`yt-dlp`, `gallery-dl`) over an HTTP addon protocol. Streams are resolved fresh on demand and carried through the local Rust core when direct browser playback is blocked — never storing upstream media files unless explicitly cached.

## Operating Context

- **Desktop-first, zero terminal:** Distributed as signed single-click desktop installers (Windows, macOS, Linux) via Tauri v2 with Ed25519-signed auto-updates.
- **Opt-in LAN/PWA Companion:** Disabled by default. Enabled via a 1-click QR code in Settings that mints a revocable per-device session token, serving the exact same Svelte 5 SPA to phones/tablets over the local network or Tailscale.
- **Content-neutral core & first-run onboarding:** Ships empty of adult/third-party scrapers. First-run onboarding offers theme + optional Vault PIN setup, an optional benign open-media demo source (e.g., PeerTube / Wikimedia Commons), and a 1-click "Add Source Pack" URL/QR import.
- **Distinct first-class Modes:** Separates incompatible media formats into dedicated modes — **Watch** (long-form video, flagship), **Clips** (short-form/vertical feeds, flagship), and **Read** (galleries & image posts, secondary) — instead of cramming them into one flat grid.
- **Visual Direction:** Retains the refined "after dark" aubergine/brass design language from `DESIGN.md` (Barlow Semi Condensed + Figtree bundled locally) as the default dark theme, alongside neutral/stealth theme options.

## Capabilities and Constraints

- **Decoupled Plugin Architecture:** Sources run inside a sandboxed embedded JS/TS runtime (**QuickJS** via `rquickjs`) with domain-allowlisted HTTP/DOM host APIs and zero filesystem/shell access, plus an optional **Stremio-style HTTP addon bridge** for power users.
- **Cross-Source Graph & Local Taste Engine (v1):** Unified Creator/Performer and namespaced Tag graph (`creator:`, `tag:`, `source:`) with zero-GPU local affinity scoring (watch completion, replays, markers, saves) powering a private "For You" and "Up Next" feed, plus cross-source duplicate collapsing (normalized title + duration + thumbnail `dHash`/`pHash`). Optional local ML plugins (CLIP/Whisper) are deferred to v2.
- **Power Player (v1):** Direct MP4 + HLS with automatic Rust stream-carry fallback, VTT sprite-sheet timeline scrubbing, searchable timestamped **Markers**, saveable **A–B Segment Loops**, persistent **Mini-Player** across navigation, cross-source playlists & queues, variable speed, frame-step, PiP, and double-Esc panic cover. (Hardware sync / Buttplug.io and multi-view deferred to v1.1+.)
- **Encrypted Local Vault:** All state, history, markers, creators, and taste signals live in **SQLite + SQLCipher (AES-256)** keyed via the OS keychain (zero-friction auto-unlock by default), with opt-in PIN/passphrase lock and a **Decoy Vault** trigger.
- **Sustainability Model:** Open-source core (builds trust for private local software) with an optional Supporter/Pro tier (e.g., encrypted cross-device sync or voluntary license key).

## Evidence on Hand

- Primary-source ecosystem & legal/distribution research: `docs/research/launch-and-innovation-landscape.md`.
- Architectural Decision Records: `docs/adr/` (ADRs 0001–0016).
- V2 rearchitecture specification & phased plan: `.scratch/vesper-v2/spec.md`.
- Design tokens & visual system: `DESIGN.md`.

## Product Principles

- **Content-neutral core, decoupled sources:** Keep the core app clean, auditable, and legally/platform resilient; isolate all site-specific logic in hot-updatable external Source Packs.
- **Zero-cloud, verifiable privacy:** No telemetry, no accounts, no remote user-data server; encrypt local state at rest with SQLCipher and keep LAN access opt-in and token-paired.
- **Compounding local value:** Every watch, save, follow, and marker enriches the operator's private Creator/Tag/Taste graph — something browser tabs and tube sites cannot match.
- **Fresh streams, zero upstream embeds:** Resolve streams on demand and play them in Vesper's own power player, carrying bytes locally only when CORS/headers require it.
- **First-class format respect:** Give long-form video, short-form clips, and galleries their own dedicated, purpose-built viewing modes.
