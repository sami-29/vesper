pub mod demo;
pub mod http_addon;
pub mod manifest;
pub mod sandbox;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use vesper_core::MediaItem;

pub use http_addon::HttpAddonClient;
pub use manifest::{SourcePackIndex, check_url_allowed};
pub use sandbox::{HttpClient, HttpResponse, JsPluginHost, MockHttpClient, UreqHttpClient};

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("disallowed URL: {0}")]
    DisallowedUrl(String),
    #[error("HTTP error: {0}")]
    Http(String),
    #[error("plugin script error: {0}")]
    Script(String),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid manifest signature: {0}")]
    InvalidSignature(String),
}

/// One page of results returned by a Source Plugin (`browse` or `search`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrowsePage {
    pub items: Vec<MediaItem>,
    pub next_cursor: Option<String>,
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ed25519_dalek::{Signer, SigningKey};
    use vesper_core::{Mode, SourceManifest, StreamKind, Tag};

    use super::*;
    use crate::demo::{PEERTUBE_DEMO_SCRIPT, peertube_demo_manifest};
    use crate::manifest::encode_hex;

    #[test]
    fn sandbox_blocks_disallowed_domains_and_loopback() {
        let manifest = peertube_demo_manifest();
        let mock = Arc::new(MockHttpClient::default());
        let script = r#"
            globalThis.plugin = {
                browse() {
                    vesper.fetch("https://evil.example.com/exfil");
                    return { items: [] };
                },
                search() {
                    vesper.fetch("http://127.0.0.1:8080/api/v1/vault");
                    return { items: [] };
                },
                resolveStream() { return { streams: [] }; }
            };
        "#;
        let host = JsPluginHost::new(manifest, script, mock);

        let err_domain = host.browse(Mode::Watch, None, None).unwrap_err();
        assert!(err_domain.to_string().contains("allowed_domains"));

        let err_loopback = host.search(Mode::Watch, "test", None).unwrap_err();
        assert!(err_loopback.to_string().contains("loopback"));
    }

    #[test]
    fn sandbox_has_no_node_or_os_globals_and_exposes_html_selector() {
        let manifest = peertube_demo_manifest();
        let mock = Arc::new(MockHttpClient::default());
        let host = JsPluginHost::new(manifest, "", mock);

        let globals = host
            .eval_json("({ req: typeof require, proc: typeof process, fs: typeof fs })")
            .unwrap();
        assert_eq!(globals["req"], "undefined");
        assert_eq!(globals["proc"], "undefined");
        assert_eq!(globals["fs"], "undefined");

        let selected = host
            .eval_json(
                r#"JSON.parse(vesper.select('<div class="card"><a href="/v/42">Night Drive</a></div>', 'a'))"#,
            )
            .unwrap();
        assert_eq!(selected[0]["text"], "Night Drive");
        assert_eq!(selected[0]["attrs"]["href"], "/v/42");
    }

    #[test]
    fn peertube_demo_plugin_browses_and_resolves_streams() {
        let mock = Arc::new(MockHttpClient::default());
        mock.register(
            "https://framatube.org/api/v1/videos?count=20&start=0&sort=-trending",
            200,
            r#"{
                "data": [{
                    "uuid": "abc-123",
                    "name": "Open Source Cinema",
                    "duration": 420,
                    "thumbnailPath": "/static/thumbs/abc.jpg",
                    "channel": { "displayName": "Blender Studio" },
                    "tags": ["animation", "cc-by"],
                    "views": 1200
                }]
            }"#,
        );
        mock.register(
            "https://framatube.org/api/v1/videos/abc-123",
            200,
            r#"{
                "streamingPlaylists": [{
                    "playlistUrl": "https://framatube.org/hls/abc-123/master.m3u8"
                }],
                "files": [{
                    "fileUrl": "https://framatube.org/static/webseed/abc-123-1080.mp4",
                    "resolution": { "label": "1080p" }
                }]
            }"#,
        );

        let host = JsPluginHost::new(peertube_demo_manifest(), PEERTUBE_DEMO_SCRIPT, mock);
        let page = host.browse(Mode::Watch, None, None).unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].title, "Open Source Cinema");
        assert_eq!(page.items[0].creators, vec!["Blender Studio"]);
        assert!(page.items[0].tags.contains(&Tag::new("tag", "animation")));
        assert!(page.items[0].tags.contains(&Tag::new("source", "demo-peertube")));

        let resolved = host.resolve_stream("abc-123").unwrap();
        assert_eq!(resolved.streams.len(), 2);
        assert_eq!(resolved.streams[0].kind, StreamKind::Hls);
        assert_eq!(resolved.streams[1].kind, StreamKind::Direct);
        assert_eq!(resolved.streams[1].quality.as_deref(), Some("1080p"));
    }

    #[test]
    fn ed25519_manifest_signature_verifies_and_detects_tampering() {
        let signing_key = SigningKey::from_bytes(&[7u8; 32]);
        let verifying_key = signing_key.verifying_key();

        let mut pack = SourcePackIndex {
            pack_id: "open-media-pack".into(),
            name: "Open Media Pack".into(),
            version: "1.0.0".into(),
            author: "Vesper".into(),
            public_key_hex: Some(encode_hex(verifying_key.as_bytes())),
            signature_hex: None,
            sources: vec![peertube_demo_manifest()],
        };

        let payload = pack.canonical_signing_payload().unwrap();
        let sig = signing_key.sign(&payload);
        pack.signature_hex = Some(encode_hex(&sig.to_bytes()));

        assert!(pack.verify_signature().unwrap());

        // Tampering with allowed_domains must invalidate the signature.
        pack.sources[0].allowed_domains.push("evil.example".into());
        assert!(matches!(
            pack.verify_signature(),
            Err(RuntimeError::InvalidSignature(_))
        ));
    }

    #[test]
    fn stremio_http_addon_bridge_lists_and_resolves_streams() {
        let mock = MockHttpClient::default();
        mock.register(
            "http://127.0.0.1:7000/manifest.json",
            200,
            r#"{"id":"local.ytdlp","name":"Local yt-dlp","version":"0.1.0","catalogs":[{"type":"movie","id":"recent"}]}"#,
        );
        mock.register(
            "http://127.0.0.1:7000/catalog/movie/recent.json",
            200,
            r#"{"metas":[{"id":"yt-99","name":"Live Concert","poster":"https://img.example/1.jpg","genres":["music"],"runtime":"45 min"}]}"#,
        );
        mock.register(
            "http://127.0.0.1:7000/stream/movie/yt-99.json",
            200,
            r#"{"streams":[{"name":"1080p","url":"https://cdn.example/concert.m3u8"}]}"#,
        );

        let addon = HttpAddonClient::new("local-ytdlp", "http://127.0.0.1:7000", &mock);
        let manifest = addon.fetch_manifest().unwrap();
        assert_eq!(manifest.id, "local.ytdlp");

        let page = addon.browse_catalog(Mode::Watch, "recent", None).unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].duration_sec, Some(2700));

        let resolved = addon.resolve_stream(Mode::Watch, "yt-99").unwrap();
        assert_eq!(resolved.streams.len(), 1);
        assert_eq!(resolved.streams[0].kind, StreamKind::Hls);
        assert!(resolved.streams[0].carry_required);
    }

    #[test]
    fn source_manifest_roundtrip_keeps_modes() {
        let m = SourceManifest {
            id: "test".into(),
            name: "Test".into(),
            version: "1.0.0".into(),
            author: "Dev".into(),
            modes: vec![Mode::Watch, Mode::Clips],
            allowed_domains: vec!["example.com".into()],
            entry: Some("index.js".into()),
            http_addon_url: None,
            signature: None,
        };
        let encoded = serde_json::to_string(&m).unwrap();
        let decoded: SourceManifest = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, m);
    }

    #[test]
    fn starter_source_pack_plugins_execute_in_sandbox() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../source-pack");
        let manifest_str = std::fs::read_to_string(root.join("manifest.json")).unwrap();
        let pack: SourcePackIndex = serde_json::from_str(&manifest_str).unwrap();
        assert_eq!(pack.sources.len(), 3);

        // Internet Archive
        let ia_manifest = pack
            .sources
            .iter()
            .find(|s| s.id == "internet-archive")
            .unwrap()
            .clone();
        let ia_script = std::fs::read_to_string(root.join(ia_manifest.entry.as_deref().unwrap())).unwrap();
        let ia_mock = Arc::new(MockHttpClient::default());
        ia_mock.register(
            "https://archive.org/advancedsearch.php?q=mediatype%3Amovies%20AND%20subject%3A(%22public%20domain%22)&fl[]=identifier&fl[]=title&fl[]=creator&fl[]=subject&fl[]=downloads&sort[]=downloads+desc&rows=20&page=1&output=json",
            200,
            r#"{"response":{"docs":[{"identifier":"night-living","title":"Night Film","creator":"Public Studio","subject":["classic","horror"],"downloads":9001}]}}"#,
        );
        ia_mock.register(
            "https://archive.org/metadata/night-living",
            200,
            r#"{"server":"dn.archive.org","dir":"/0/items/night-living","files":[{"name":"film.mp4","format":"h.264","height":"720"},{"name":"film_512kb.mp4","format":"512Kb MPEG4","height":"240"}]}"#,
        );
        let ia_host = JsPluginHost::new(ia_manifest, &ia_script, ia_mock);
        let ia_page = ia_host.browse(Mode::Watch, None, None).unwrap();
        assert_eq!(ia_page.items.len(), 1);
        assert_eq!(ia_page.items[0].title, "Night Film");
        assert_eq!(ia_page.items[0].creators, vec!["Public Studio"]);
        let ia_resolved = ia_host.resolve_stream("night-living").unwrap();
        assert_eq!(ia_resolved.streams.len(), 2);
        assert_eq!(ia_resolved.streams[0].quality.as_deref(), Some("720p"));
        assert_eq!(
            ia_resolved.streams[0].url,
            "https://dn.archive.org/0/items/night-living/film.mp4"
        );

        // Wikimedia Commons
        let wm_manifest = pack
            .sources
            .iter()
            .find(|s| s.id == "wikimedia-commons")
            .unwrap()
            .clone();
        let wm_script = std::fs::read_to_string(root.join(wm_manifest.entry.as_deref().unwrap())).unwrap();
        let wm_mock = Arc::new(MockHttpClient::default());
        wm_mock.register(
            "https://commons.wikimedia.org/w/api.php?action=query&generator=categorymembers&gcmtitle=Category:Featured_pictures_on_Wikimedia_Commons&gcmtype=file&gcmlimit=20&prop=imageinfo&iiprop=url|size|mime&iiurlwidth=640&format=json",
            200,
            r#"{"query":{"pages":{"42":{"pageid":42,"title":"File:Alpine_Lake.jpg","imageinfo":[{"mime":"image/jpeg","width":4000,"height":3000,"thumburl":"https://thumb.wikimedia.org/thumb.jpg","url":"https://upload.wikimedia.org/full.jpg","descriptionurl":"https://commons.wikimedia.org/wiki/File:Alpine_Lake.jpg"}]}}}}"#,
        );
        wm_mock.register(
            "https://commons.wikimedia.org/w/api.php?action=query&pageids=42&prop=imageinfo&iiprop=url|size|mime&iiurlwidth=1600&format=json",
            200,
            r#"{"query":{"pages":{"42":{"pageid":42,"title":"File:Alpine_Lake.jpg","imageinfo":[{"mime":"image/jpeg","width":4000,"height":3000,"thumburl":"https://thumb.wikimedia.org/1600.jpg","url":"https://upload.wikimedia.org/full.jpg"}]}}}}"#,
        );
        let wm_host = JsPluginHost::new(wm_manifest, &wm_script, wm_mock);
        let wm_page = wm_host.browse(Mode::Read, None, None).unwrap();
        assert_eq!(wm_page.items.len(), 1);
        assert_eq!(wm_page.items[0].title, "Alpine Lake");
        let wm_resolved = wm_host.resolve_stream("42").unwrap();
        assert_eq!(wm_resolved.streams.len(), 2);
        assert_eq!(wm_resolved.streams[0].quality.as_deref(), Some("preview"));
        assert_eq!(wm_resolved.streams[1].quality.as_deref(), Some("original"));
    }
}
