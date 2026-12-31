use vesper_core::{Mode, SourceManifest};

/// Manifest for the benign open-media PeerTube demo Source used in first-run onboarding (ADR 0012).
pub fn peertube_demo_manifest() -> SourceManifest {
    SourceManifest {
        id: "demo-peertube".to_string(),
        name: "PeerTube Open Media (Demo)".to_string(),
        version: "1.0.0".to_string(),
        author: "Vesper".to_string(),
        modes: vec![Mode::Watch],
        allowed_domains: vec!["framatube.org".to_string()],
        entry: Some("plugins/peertube.js".to_string()),
        http_addon_url: None,
        signature: None,
    }
}

/// Pure-JS plugin script for the benign open-media PeerTube demo Source.
pub const PEERTUBE_DEMO_SCRIPT: &str = r#"
const BASE = "https://framatube.org";

function mapVideo(v) {
    const thumb = v.thumbnailPath ? (BASE + v.thumbnailPath) : null;
    const creator = v.channel && v.channel.displayName ? [v.channel.displayName] : [];
    const tags = Array.isArray(v.tags) ? v.tags.map(t => "tag:" + t) : [];
    return {
        id: v.uuid,
        title: v.name || "Untitled",
        durationSec: typeof v.duration === "number" ? v.duration : null,
        thumbnailUrl: thumb,
        creators: creator,
        tags: tags,
        metadata: { views: v.views || 0 }
    };
}

globalThis.plugin = {
    browse(req) {
        const start = req.cursor ? Number(req.cursor) : 0;
        const raw = JSON.parse(vesper.fetch(`${BASE}/api/v1/videos?count=20&start=${start}&sort=-trending`));
        const data = JSON.parse(raw.body);
        const list = Array.isArray(data.data) ? data.data : [];
        return {
            items: list.map(mapVideo),
            nextCursor: list.length === 20 ? String(start + 20) : null
        };
    },
    search(req) {
        const start = req.cursor ? Number(req.cursor) : 0;
        const q = encodeURIComponent(req.query || "");
        const raw = JSON.parse(vesper.fetch(`${BASE}/api/v1/search/videos?search=${q}&count=20&start=${start}`));
        const data = JSON.parse(raw.body);
        const list = Array.isArray(data.data) ? data.data : [];
        return {
            items: list.map(mapVideo),
            nextCursor: list.length === 20 ? String(start + 20) : null
        };
    },
    resolveStream(req) {
        const raw = JSON.parse(vesper.fetch(`${BASE}/api/v1/videos/${req.itemId}`));
        const v = JSON.parse(raw.body);
        const streams = [];
        if (Array.isArray(v.streamingPlaylists)) {
            for (const p of v.streamingPlaylists) {
                if (p.playlistUrl) {
                    streams.push({
                        url: p.playlistUrl,
                        kind: "hls",
                        quality: "auto",
                        carryRequired: false
                    });
                }
            }
        }
        if (Array.isArray(v.files)) {
            for (const f of v.files) {
                if (f.fileUrl) {
                    streams.push({
                        url: f.fileUrl,
                        kind: "direct",
                        quality: f.resolution ? f.resolution.label : null,
                        carryRequired: false
                    });
                }
            }
        }
        return { streams: streams, storyboardVtt: null };
    }
};
"#;
