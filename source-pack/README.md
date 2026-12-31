# Vesper Open Media Starter Source Pack

A clean, content-neutral reference **Source Pack** for Vesper using official public JSON APIs:

- **PeerTube Open Media** (`watch`) — Trending & searchable videos from `framatube.org` (HLS + MP4).
- **Internet Archive Movies** (`watch`) — Public-domain movies and documentaries from `archive.org` (direct MP4).
- **Wikimedia Commons Featured** (`read`) — Featured public-domain photography and art from `commons.wikimedia.org`.

External Source Packs keep Vesper's core application 100% content-neutral and let broken upstream parsers be hot-fixed without releasing a new desktop binary (see [ADR 0012](../docs/adr/0012-content-neutral-core-and-source-plugins.md)).

## Structure

```text
source-pack/
├── manifest.json                 # Pack index + allowed_domains + optional Ed25519 signature
└── plugins/
    ├── peertube.js               # PeerTube (framatube.org)
    ├── internet-archive.js       # Internet Archive (archive.org)
    └── wikimedia-commons.js      # Wikimedia Commons (commons.wikimedia.org)
```

## Plugin Host API (`globalThis.vesper`)

Plugins run inside Vesper's pure-Rust sandbox (`boa_engine`) with **zero filesystem, shell, or arbitrary network access**:

- `vesper.fetch(url, headersJson?)` — Performs an HTTP GET only if `url` matches `allowed_domains` in `manifest.json` (private/loopback IPs are always blocked). Returns JSON `{ status, body }`.
- `vesper.select(html, cssSelector)` — Parses HTML using Rust `scraper` and returns JSON `[{ text, attrs }]`.
- `vesper.kvGet(key)` / `vesper.kvSet(key, value)` — Plugin-scoped key-value store.

## Plugin Entrypoints (`globalThis.plugin`)

```js
globalThis.plugin = {
  browse({ mode, feed, cursor }) {
    return { items: [/* { id, title, durationSec, thumbnailUrl, creators, tags } */], nextCursor: null };
  },
  search({ mode, query, cursor }) {
    return { items: [], nextCursor: null };
  },
  resolveStream({ itemId }) {
    return { streams: [{ url, kind: "hls" | "direct", quality, carryRequired: false }], storyboardVtt: null };
  }
};
```

## Publishing a Source Pack

Host `manifest.json` and `plugins/*.js` on any static HTTPS host (GitHub Pages, Cloudflare Pages, Forgejo, etc.) and share the manifest URL or QR code. Operators install it in Vesper via **Settings -> Source Packs -> Add URL / Scan QR**.
