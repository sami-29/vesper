use chrono::Utc;
use serde::Deserialize;
use vesper_core::{
    ItemKey, MediaItem, Mode, ResolvedStream, StreamCandidate, StreamKind, Tag,
};

use crate::sandbox::HttpClient;
use crate::{BrowsePage, RuntimeError};

/// Stremio-style stateless HTTP addon client (ADR 0012).
///
/// Allows power users to bridge local or self-hosted extractors (`yt-dlp`, `gallery-dl`, Stash)
/// using the standard `/manifest.json`, `/catalog/{type}/{id}.json`, and `/stream/{type}/{id}.json`
/// HTTP contract.
pub struct HttpAddonClient<'a> {
    source_id: String,
    base_url: String,
    http: &'a dyn HttpClient,
}

#[derive(Debug, Deserialize)]
pub struct AddonManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub catalogs: Vec<AddonCatalogRef>,
}

#[derive(Debug, Deserialize)]
pub struct AddonCatalogRef {
    #[serde(rename = "type")]
    pub media_type: String,
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AddonCatalogResponse {
    #[serde(default)]
    metas: Vec<AddonMeta>,
}

#[derive(Debug, Deserialize)]
struct AddonMeta {
    id: String,
    name: String,
    #[serde(default)]
    poster: Option<String>,
    #[serde(default)]
    genres: Vec<String>,
    #[serde(default)]
    runtime: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AddonStreamResponse {
    #[serde(default)]
    streams: Vec<AddonStreamEntry>,
}

#[derive(Debug, Deserialize)]
struct AddonStreamEntry {
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    name: Option<String>,
}

impl<'a> HttpAddonClient<'a> {
    pub fn new(
        source_id: impl Into<String>,
        base_url: impl Into<String>,
        http: &'a dyn HttpClient,
    ) -> Self {
        let trimmed = base_url.into().trim_end_matches('/').to_string();
        Self {
            source_id: source_id.into(),
            base_url: trimmed,
            http,
        }
    }

    pub fn fetch_manifest(&self) -> Result<AddonManifest, RuntimeError> {
        let url = format!("{}/manifest.json", self.base_url);
        let resp = self.http.get(&url, &[])?;
        Ok(serde_json::from_str(&resp.body)?)
    }

    pub fn browse_catalog(
        &self,
        mode: Mode,
        catalog_id: &str,
        search_query: Option<&str>,
    ) -> Result<BrowsePage, RuntimeError> {
        let media_type = match mode {
            Mode::Watch => "movie",
            Mode::Clips => "clip",
            Mode::Read => "gallery",
        };
        let url = match search_query {
            Some(q) if !q.trim().is_empty() => {
                format!(
                    "{}/catalog/{}/{}/search={}.json",
                    self.base_url,
                    media_type,
                    catalog_id,
                    vesper_core::carry::url_encode(q.trim())
                )
            }
            _ => format!("{}/catalog/{}/{}.json", self.base_url, media_type, catalog_id),
        };
        let resp = self.http.get(&url, &[])?;
        let parsed: AddonCatalogResponse = serde_json::from_str(&resp.body)?;
        let now = Utc::now();

        let items = parsed
            .metas
            .into_iter()
            .map(|meta| {
                let mut tags: Vec<Tag> = meta
                    .genres
                    .into_iter()
                    .filter_map(|g| Tag::parse(&g))
                    .collect();
                tags.push(Tag::new("source", &self.source_id));
                MediaItem {
                    key: ItemKey::new(&self.source_id, meta.id),
                    mode,
                    title: meta.name,
                    duration_sec: meta.runtime.as_deref().and_then(parse_runtime_seconds),
                    thumbnail_url: meta.poster,
                    dhash: None,
                    creators: Vec::new(),
                    tags,
                    metadata: serde_json::json!({ "addon": self.base_url }),
                    indexed_at: now,
                }
            })
            .collect();

        Ok(BrowsePage {
            items,
            next_cursor: None,
        })
    }

    pub fn resolve_stream(
        &self,
        mode: Mode,
        item_id: &str,
    ) -> Result<ResolvedStream, RuntimeError> {
        let media_type = match mode {
            Mode::Watch => "movie",
            Mode::Clips => "clip",
            Mode::Read => "gallery",
        };
        let url = format!("{}/stream/{}/{}.json", self.base_url, media_type, item_id);
        let resp = self.http.get(&url, &[])?;
        let parsed: AddonStreamResponse = serde_json::from_str(&resp.body)?;

        let streams = parsed
            .streams
            .into_iter()
            .filter_map(|entry| {
                let stream_url = entry.url?;
                let is_hls = stream_url
                    .split('?')
                    .next()
                    .unwrap_or(&stream_url)
                    .to_ascii_lowercase()
                    .ends_with(".m3u8");
                Some(StreamCandidate {
                    url: stream_url,
                    kind: if is_hls {
                        StreamKind::Hls
                    } else {
                        StreamKind::Direct
                    },
                    quality: entry.name.or(entry.title),
                    carry_required: is_hls,
                    headers: Vec::new(),
                })
            })
            .collect();

        Ok(ResolvedStream {
            item_key: ItemKey::new(&self.source_id, item_id),
            streams,
            storyboard_vtt: None,
        })
    }
}

fn parse_runtime_seconds(raw: &str) -> Option<u32> {
    let digits: String = raw.chars().take_while(|c| c.is_ascii_digit()).collect();
    let minutes: u32 = digits.parse().ok()?;
    Some(minutes.saturating_mul(60))
}
