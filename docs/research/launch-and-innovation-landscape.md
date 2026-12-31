# Launchability, Adoption & Innovation Landscape for Local-First Multi-Source Media Frontends

> Primary-source synthesis across **Grayjay (FUTO)**, **FreeTube**, **Stash**, **Mihon**, **Stremio**, **Jellyfin**, **CloudStream**, **yt-dlp / gallery-dl**, **Hydrus Network**, **Immich**, and **Buttplug.io / Intiface**, plus platform policy specs (Apple, Google, Stripe, GitHub).

---

## 1. Distribution & Packaging for Real Users

Non-technical adoption requires zero-terminal installation, predictable auto-updates, and a distribution strategy that survives store and payment bans.

### How Leading Projects Ship

| Project | Primary Runtime | Non-Technical Packaging | Mobile / TV Reach | Update Mechanism |
| :--- | :--- | :--- | :--- | :--- |
| **Grayjay** ([grayjay.app](https://grayjay.app/), [desktop](https://grayjay.app/desktop/)) | Native Android + cross-platform Desktop ([Grayjay.Desktop](https://github.com/futo-org/Grayjay.Desktop)) | Direct `.apk` / F-Droid on Android; native `.exe`, `.app`, AppImage/`.deb` on Desktop | Android + Desktop sharing identical JS plugins | In-app plugin auto-updates (RSA-signed); direct binary updates |
| **FreeTube** ([GitHub](https://github.com/FreeTubeApp/FreeTube), [Docs](https://docs.freetubeapp.io/)) | Electron (Chromium + Node.js) | Single-click installers via `electron-builder` (`.exe`, `.dmg`, AppImage, `.deb`, `.rpm`, Flatpak) | Desktop only (Win/macOS/Linux) | GitHub Releases / package managers |
| **Stash** ([GitHub](https://github.com/stashapp/stash), [Docs](https://docs.stashapp.cc/)) | Single Go binary + embedded web UI | Standalone Windows/macOS/Linux binaries + Docker images + Unraid/TrueNAS templates | Any browser on LAN/mobile via web UI | Built-in self-updater or container pull |
| **Mihon** ([mihon.app](https://mihon.app/), [GitHub](https://github.com/mihonapp/mihon)) | Native Android (Kotlin) | Direct `.apk` via GitHub Releases / Obtainium (deliberately off Google Play) | Android | In-app update check pointing to GitHub Releases |
| **Stremio** ([stremio-core](https://github.com/Stremio/stremio-core), [stremio-web](https://github.com/Stremio/stremio-web)) | Rust core + Web/Desktop/Mobile shells | One-click installers (Win/macOS/Linux), Android/Android TV, PWA (`stremio-web`) | Desktop, Mobile, TV, Web | Core installers + zero-update remote HTTP addons |
| **Jellyfin** ([Install Docs](https://jellyfin.org/docs/general/installation/), [Clients](https://jellyfin.org/docs/general/clients/)) | .NET server + web/native clients | Native Windows `.exe`/service, macOS `.zip`, Linux APT/RPM, Docker (Linux-recommended for HW transcoding) | Android/iOS, Android TV, Apple TV, Roku, Kodi, Web | OS package managers, Docker, store-hosted thin clients |

### Packaging Trade-Offs: Tauri v2 vs. Electron vs. Web/PWA
- **Tauri v2** ([v2.tauri.app](https://v2.tauri.app/)): Uses a Rust backend and OS-native WebViews, yielding **5–15 MB** installers across Windows, macOS, Linux, Android, and iOS from one codebase, with built-in Ed25519-signed desktop auto-updates (`tauri-plugin-updater`, [docs](https://v2.tauri.app/plugin/updater/)). Caveat: mobile stores block silent self-updaters, so Android sideload builds rely on manifest checks + APK download redirects.
- **Electron**: Heavier (**80–150 MB+** bundled Chromium/Node), desktop-only, but avoids WebView rendering differences and provides turnkey Node.js native modules and delta auto-updates.
- **Web / PWA + Local Companion Binary** (Stash / Jellyfin pattern): Bypasses iOS/Android app stores completely—users run a local binary/Docker container or open a PWA—at the cost of needing a background server for CORS-free scraping, local transcoding, or filesystem access.

### App Store, Hosting, Payment & Legal Constraints
- **Apple App Store** ([App Review Guidelines](https://developer.apple.com/app-store/review/guidelines/)):
  - **Guideline 1.1.4** strictly bans *"overtly sexual or pornographic material... intended to stimulate erotic rather than aesthetic or emotional feelings."*
  - **Guideline 4.7** holds the host app legally and policy-wise responsible for all dynamically loaded HTML5/JS mini-apps or plugins, requiring age gating (4.7.5) and full compliance with Guideline 1.1.4. You cannot sneak adult scrapers past Apple via a plugin system.
- **Google Play** ([Developer Content Policy](https://play.google/developer-content-policy/)):
  - Prohibits apps containing or promoting pornography or sexually gratifying services (narrow exceptions exist only for EDSA or minor fractions inside general catalog apps with strict age gates).
  - Holds host apps accountable for user-generated or third-party content unless robust reporting/moderation exists.
- **Payment Processors — Stripe** ([Restricted Businesses](https://stripe.com/legal/restricted-businesses)):
  - Explicitly prohibits adult content, pornography, and sexually explicit services (including AI-generated explicit media). Monetizing an adult-branded frontend requires either keeping the product strictly content-neutral (a general local media player/organizer with zero bundled adult sources) or using specialized high-risk processors / crypto / direct donations (e.g., FUTO's non-DRM license model for Grayjay).
- **GitHub Hosting & DMCA** ([Sexually Obscene Content](https://docs.github.com/en/site-policy/acceptable-use-policies/github-sexually-obscene-content), [DMCA Policy](https://docs.github.com/en/site-policy/content-removal-policies/dmca-takedown-policy)):
  - GitHub bans hosting pornographic media/assets in repos, READMEs, or profiles, though open-source media-organizer code (like `stashapp/stash`) is permitted when repos contain no explicit imagery.
  - Scrapers targeting paywalled or copyrighted content face DMCA takedown notices. Hosting the core app cleanly with **zero bundled scrapers** insulates the core repo from site-specific DMCA strikes.

---

## 2. Plugin / Source Architecture & Survival

The single biggest failure mode of multi-source frontends is **coupling upstream scrapers to core releases**: sites change DOM/APIs weekly, and legal pressure targets whichever repo ships the scrapers. Five proven decoupling patterns solve this:

1. **Sandboxed JS Plugins + Cryptographic Signing — Grayjay** ([futo-org/grayjay-android](https://github.com/futo-org/grayjay-android), [Grayjay.Desktop](https://github.com/futo-org/Grayjay.Desktop))
   - Each source is a pair of files: `Config.json` (UUID, version, script URL, optional webview login config) and a compiled `Script.js` bundle.
   - The host runtime exposes standardized HTTP/HTML/GraphQL helpers (`fetch`, `fetchHtml`, `fetchGraphQL`) and handles authenticated webview sessions on the host side so tokens stay isolated.
   - Scripts are RSA-2048/SHA-512 signed and installed via URL or QR code; the exact same JS bundle runs on Android and Desktop without recompiling the app.
   - Built-in **DevServer** lets plugin authors test live against `localhost` without rebuilding binaries.
2. **Stateless HTTP Addons — Stremio** ([stremio-addon-sdk](https://github.com/Stremio/stremio-addon-sdk), [Protocol Spec](https://github.com/Stremio/stremio-addon-sdk/blob/master/docs/protocol.md))
   - Addons are stateless HTTP/HTTPS services exposing `/manifest.json` and standardized JSON routes: `/catalog/{type}/{id}.json`, `/meta/{type}/{id}.json`, `/stream/{type}/{id}.json`, and `/subtitles/{type}/{id}.json`.
   - User-specific tokens/settings are encoded in the manifest URL path (`https://addon.example/{config}/manifest.json`).
   - Because addons are remote HTTP endpoints (or local companion servers), scraper fixes deploy instantly with zero client updates, and addons can be written in any language.
3. **Zero-Built-In-Sources + External Extension Stores — Mihon** ([mihonapp/mihon](https://github.com/mihonapp/mihon), [Keiyoushi Extensions](https://github.com/keiyoushi/extensions))
   - Following Tachiyomi's takedown, Mihon ships **completely blank** (zero scrapers, zero default repos).
   - Users paste a third-party **Extension Store** URL pointing to a static `index.min.json` or Protocol Buffers `index.pb` manifest hosted on GitHub Pages/Releases (built via GitHub Actions).
   - Enforces minimum app versions, marks unmaintained plugins as *Orphaned*, and requires explicit user trust prompts before installing external extension packages.
4. **GitHub-Actions-Compiled Plugin Repos + Shortcodes — CloudStream** ([csdocs](https://recloudstream.github.io/csdocs/), [GitHub](https://github.com/recloudstream/cloudstream))
   - Core app ships empty; community repos use a standard template (`plugins/<Provider>/plugin.json` + Kotlin source) compiled by GitHub Actions into a master `repo.json`.
   - Users add repos via URL or short alphanumeric **shortcodes**, dramatically lowering mobile onboarding friction.
5. **Runtime Plugin Discovery + Nightly Extractor Channels — yt-dlp & gallery-dl** ([yt-dlp](https://github.com/yt-dlp/yt-dlp), [sample plugins](https://github.com/yt-dlp/yt-dlp-sample-plugins), [nightly builds](https://github.com/yt-dlp/yt-dlp-nightly-builds), [gallery-dl](https://github.com/mikf/gallery-dl))
   - `yt-dlp` dynamically loads external extractor, post-processor, and challenge-provider plugins from `yt_dlp_plugins` namespace directories even inside standalone binaries.
   - Automated **nightly/master** release channels ship extractor fixes within hours of upstream site breakage.
   - `gallery-dl` mirrors this with 200+ isolated per-site Python extractors and cookie-based auth for private feeds.

**Architectural Takeaway:** For a cross-platform frontend, the highest-leverage design is **Grayjay's signed JS/TS plugin runtime** (zero server cost, runs locally on user's IP, cross-platform) paired with **Mihon/CloudStream's zero-bundled-sources external manifest store** (URL/shortcode import + explicit trust prompt) and an optional **Stremio-style HTTP addon bridge** for heavy/Python extractors (`yt-dlp`, `gallery-dl`, Stash scrapers).

---

## 3. Genuine UX & Product Innovations

Users only leave browser tabs and tube sites when a dedicated app delivers capabilities a website structurally cannot:

1. **Scene-Level Structure, Community Metadata & Interactive Hardware — Stash & Buttplug.io** ([Stash Docs](https://docs.stashapp.cc/), [Stash GitHub](https://github.com/stashapp/stash), [Buttplug.io Docs](https://docs.buttplug.io/), [Intiface Central](https://intiface.com/central/))
   - **Timestamped Scene Markers:** Bookmark and tag specific actions/performers at exact timestamps with looping preview clips, turning long videos into jumpable, searchable moments.
   - **Canonical Metadata Graph (StashDB + YAML/Python Scrapers):** Maps messy filenames and multi-site uploads to canonical performers, studios, and normalized tags via perceptual hash (`phash`) matching and community scrapers.
   - **Interactive `.funscript` + Heatmaps + Buttplug.io:** Parses `.funscript` telemetry files to render **activity intensity heatmaps** directly on the video scrubber and streams synchronized motion commands (~50 Hz) over local WebSockets (`ws://127.0.0.1:12345`) to **Intiface Central** for Bluetooth/USB hardware.
2. **Instant Visual Scrubbing — VTT Sprites & Storyboards** ([Stash](https://github.com/stashapp/stash))
   - Pre-generated WebVTT (`.vtt`) + tiled JPEG **sprite sheets** enable instant, zero-lag thumbnail scrubbing previews across the entire timeline without hammering remote servers or local disk.
3. **Creator-Centric Cross-Platform Following — Grayjay** ([grayjay.app](https://grayjay.app/))
   - Pivots the UX from *platform silos* to *creators*: follow a performer/creator once across multiple sources, get a unified chronological feed, and layer decentralized comments/ratings via **Polycentric** ([futo-org/grayjay-android](https://github.com/futo-org/grayjay-android)) without platform lock-in.
4. **Anti-Friction & Anti-Clickbait Layers — FreeTube** ([GitHub](https://github.com/FreeTubeApp/FreeTube), [Docs](https://docs.freetubeapp.io/))
   - Account-free local subscriptions segmented into **Profiles** (mood/context feeds), plus community-crowdsourced **SponsorBlock** (auto-skipping intros/promos via partial video-ID hash lookup) and **DeArrow** (replacing clickbait titles/thumbnails).
5. **Booru-Grade Tag Discovery & Perceptual Deduplication — Hydrus Network** ([GitHub](https://github.com/hydrusnetwork/hydrus), [Docs](https://hydrusnetwork.github.io/hydrus/))
   - Replaces rigid folders with **namespaced tags** (`performer:`, `studio:`, `action:`, `meta:`) and fast **Boolean queries** (AND/OR/NOT) over local SQLite.
   - Two-tier deduplication: **SHA-256** for exact duplicates and **perceptual hashing (`phash`)** to surface resized, re-encoded, or cross-site re-uploads in a side-by-side merge UI (marking files as *Duplicates* to merge tags or *Alternatives* to link variants).
6. **On-Device Semantic Search & Local ML Auto-Tagging — Immich & Stash ML Plugins** ([Immich](https://immich.app/), [Stash](https://docs.stashapp.cc/))
   - Running **CLIP** embeddings locally (with vector search like `pgvecto.rs`/`VectorChord` or `sqlite-vec`) enables natural-language visual search and automated face/performer clustering and auto-tagging without ever uploading private frames to a cloud API.

---

## 4. Local-First Persistence & Privacy UX

Privacy is not a checkbox for adult/sensitive media apps—it is the primary trust barrier to installation.

### Encrypted Local Vaults
- **SQLCipher** ([zetetic.net/sqlcipher](https://www.zetetic.net/sqlcipher/), [GitHub](https://github.com/sqlcipher/sqlcipher)): Transparent 256-bit AES encryption for local SQLite databases (available for Rust `rusqlite`, Node/Electron, and Android `net.zetetic:sqlcipher-android`).
- **Hardware-Backed Key Management:** Never store DB passphrases in plaintext config. Wrap the randomized SQLCipher key inside **Android Keystore (TEE + BiometricPrompt)**, **Windows DPAPI**, **macOS Keychain**, or **Linux Secret Service (`libsecret`)**.
- **Hygiene:** Encrypt or purge SQLite WAL/SHM journals, disable sensitive stdout/Logcat logging, and scrub thumbnail caches on vault lock.

### App Lock, Screen Security, Incognito & Duress UX
- **Biometric / PIN Lock + Secure Screen — Mihon** ([mihon.app](https://mihon.app/), [GitHub](https://github.com/mihonapp/mihon)):
  - **App Lock** gates entry behind OS biometrics/PIN (must cover the UI immediately before rendering the last screen to prevent snapshot leaks).
  - **Secure Screen** (`FLAG_SECURE` on Android) blocks screenshots, screen recordings, and OS recent-apps task-switcher thumbnails.
  - **Global & Per-Source Incognito Mode** pauses watch/read history globally or for specific extensions.
- **Decoy Vault & Panic Mode:**
  - **Decoy Vault:** Maintain two structurally identical encrypted DB files (`vault_primary.db` and `vault_decoy.db`) unlocked by distinct PINs/passphrases so coercion reveals a benign library.
  - **Panic Trigger:** A dedicated gesture/hotkey/PIN immediately zeroes keys in RAM, invalidates the OS keychain entry (rendering the encrypted DB unrecoverable noise), and transitions the UI to a benign state.

### Cross-Device Local Sync (Zero-Cloud / Zero-Knowledge)
- **Direct LAN Pairing — Grayjay** ([Grayjay.Desktop](https://github.com/futo-org/Grayjay.Desktop)): Links Desktop and Mobile over the local network via QR-code pairing to sync subscriptions, settings, and state peer-to-peer without a central server (requires documenting local subnet/firewall port traversal when VPNs are active).
- **Portable Encrypted Snapshots / Bring-Your-Own-Sync:** Export/import encrypted backup blobs (Mihon/FreeTube pattern) or sync encrypted CRDT/SQLite snapshots over user-chosen transport (Syncthing, WebDAV, or WebRTC P2P) so the developer never operates a user-data server.

### Zero-Telemetry Local Recommendations
- Compute "For You" ranking, tag affinity, performer co-occurrence, and "continue watching / revisit markers" **100% locally** from the encrypted SQLite watch history, marker density, and local tag graph (or local CLIP vector similarity)—delivering personalized discovery with zero outbound analytics or account tracking.
