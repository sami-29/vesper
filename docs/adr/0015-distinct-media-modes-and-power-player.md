# Distinct media Modes and v1 Power Player

## Decision

Instead of mixing incompatible media formats (40-minute videos, 15-second vertical clips, 200-page manga galleries, and single images) into one flat grid, Vesper separates browsing into three first-class **Modes**:

1. **Watch (Flagship v1):** Long-form video discovery, cross-source deduplication, Taste Graph ranking, and the Power Player.
2. **Clips (Flagship v1):** Short-form / vertical swipe & keyboard-driven feed (ideal for Reddit/short-form Sources and the mobile LAN/PWA Companion).
3. **Read (Secondary v1):** Dedicated page-turner / webtoon scroll reader for Galleries and Image posts.

**v1 Power Player contract:**
- Direct MP4 + HLS playback with automatic local Rust stream-carry fallback (ADR 0002).
- **VTT sprite-sheet / thumbnail timeline scrubbing** when provided by the Source plugin.
- **Timestamped Markers** (labeled/tagged bookmarks searchable across the entire Vault) and saveable **A–B Segment Loops**.
- **Persistent Mini-Player** that stays active while navigating Browse, Search, or Playlists.
- **Cross-Source Playlists & Smart Queues** mixing items from any installed Source.
- Variable playback speed, frame-step (`,` / `.`), Picture-in-Picture, Cinema mode, and double-Esc panic cover.

Hardware sync (Buttplug.io / funscript heatmaps) and multi-view split-screen are deferred to v1.1+.

## Considered options

- Video-only v1 (discards existing gallery/image reader value instead of cleanly isolating it in Read Mode).
- Single mixed grid for all formats (compromises card layout, sorting, and consumption flow across all media types).
