# Vesper Glossary

Vesper is a local-first, content-neutral multi-source media application one person runs on their own hardware, loading media sources through external plugins and playing streams in Vesper's own power player.

## Language

**Operator**:
The one person who runs Vesper on their own machine (and optionally pairs their own Companion devices).
_Avoid_: User, account, visitor, member

**Vesper** (formerly **Frontend**):
The content-neutral local desktop application (Tauri v2 + Rust core + Svelte 5 SPA) that the Operator installs and runs.
_Avoid_: Instance, aggregator, tube

**Source**:
One upstream media site or service accessed through a plugin. A Source declares its capabilities (Watch, Clips, Read), allowed network domains, and methods to list, search, and resolve a Stream.
_Avoid_: Site, scraper, provider, tube, booru

**Source Pack**:
An external, versioned, signed manifest (`manifest.json` + JS/TS plugin scripts, or HTTP addon endpoint) installed by the Operator via URL or QR code. The core app ships with zero bundled third-party scrapers.
_Avoid_: Extension store, repo dump, hardcoded site

**Mode**:
One of Vesper's three distinct viewing surfaces: **Watch** (long-form video), **Clips** (short-form/vertical video feeds), and **Read** (galleries and image posts).
_Avoid_: Tab, category, mixed grid

**Browse**:
The unified discovery surface inside a Mode that mixes listings from enabled Sources, collapses cross-source duplicates, and surfaces local Taste Graph recommendations.
_Avoid_: Home, catalog

**Creator**:
A unified cross-source person, channel, or performer entity in the local Vault. A single Creator can link identities across multiple Sources so the Operator follows them once.
_Avoid_: Uploader, model, star, channel (as the unified concept)

**Tag**:
A namespaced metadata label (`creator:`, `tag:`, `source:`, `mood:`) normalized across Sources for Boolean filtering and local Taste Graph scoring.
_Avoid_: Keyword, category, genre

**Taste Graph**:
The 100% local, zero-GPU affinity graph computed inside the Vault from watch completion, replays, Markers, and Saved items to rank "For You" and "Up Next" without any telemetry or cloud backend.
_Avoid_: Algorithm, cloud recommendation, profile

**Vault**:
The local SQLite + SQLCipher (AES-256) database storing history, Saved items, Creators, Tags, Markers, playlists, and preferences. Keyed via the OS keychain by default, with optional PIN lock and **Decoy Vault** mode.
_Avoid_: State file, JSON dump, cloud library

**Companion**:
A phone or tablet browser running Vesper's SPA over the local network (or Tailscale) as a PWA after 1-click QR pairing with a revocable device token.
_Avoid_: Public instance, remote client, web host

**Marker**:
A timestamped bookmark inside a Video (optionally with an end timestamp forming a saveable **A–B Loop**), labeled with notes or Tags and searchable across the entire Vault.
_Avoid_: Clip, chapter (unless upstream-provided), timestamp

**Feed**:
A named community or channel listing on a Source (such as a Reddit community or PeerTube channel) added by the Operator.
_Avoid_: Subreddit, subscription

**Session**:
A credential the Operator already holds for a Source, stored encrypted inside the Vault and scoped strictly to that Source's allowlisted domains.
_Avoid_: Account, login, user

**Video**:
A playable work that belongs to one Source, keeping a Source-qualified identity (`source_id:item_id`). Duplicate Videos across Sources may be collapsed into a single cluster in Browse while retaining all Source links.
_Avoid_: Scene, clip (for long-form), content, porn

**Gallery**:
A published set of pages that belongs to one Source and is read in **Read** Mode.
_Avoid_: Album, book, comic

**Image post**:
A single picture published on its own by a Source and viewed in **Read** Mode. Not a Still.
_Avoid_: Still, booru post, artwork

**Still**:
A thumbnail or storyboard frame belonging to one Video.
_Avoid_: Booru, post, gallery

**Stream**:
The playable media (direct file or HLS playlist) of one Video resolved fresh at the moment it is watched. Never persisted as a media file.
_Avoid_: Embed, file, link

**History**:
The Operator's local record inside the Vault of Videos watched, including stopping position and completion signal for the Taste Graph.
_Avoid_: Account, profile

**Saved**:
The Operator's local collection of bookmarked items inside the Vault.
_Avoid_: Favorites (as a UI label), bookmarks
