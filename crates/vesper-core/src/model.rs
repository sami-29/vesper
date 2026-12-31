use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;

/// One of Vesper's three distinct viewing surfaces (ADR 0015).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Watch,
    Clips,
    Read,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Watch => "watch",
            Self::Clips => "clips",
            Self::Read => "read",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "watch" => Some(Self::Watch),
            "clips" => Some(Self::Clips),
            "read" => Some(Self::Read),
            _ => None,
        }
    }
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Source-qualified identity (`source_id:item_id`) so two Sources can never collide.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ItemKey {
    pub source_id: String,
    pub item_id: String,
}

impl ItemKey {
    pub fn new(source_id: impl Into<String>, item_id: impl Into<String>) -> Self {
        Self {
            source_id: source_id.into(),
            item_id: item_id.into(),
        }
    }

    pub fn canonical(&self) -> String {
        format!("{}:{}", self.source_id, self.item_id)
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let (source_id, item_id) = raw.split_once(':')?;
        if source_id.is_empty() || item_id.is_empty() {
            return None;
        }
        Some(Self::new(source_id, item_id))
    }
}

impl fmt::Display for ItemKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.source_id, self.item_id)
    }
}

/// Namespaced tag (`namespace:value`, e.g. `creator:jane`, `tag:synthwave`, `source:peertube`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Tag {
    pub namespace: String,
    pub value: String,
}

impl Tag {
    pub fn new(namespace: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            namespace: normalize_segment(&namespace.into()),
            value: normalize_segment(&value.into()),
        }
    }

    /// Parses `namespace:value`, defaulting to `tag:` when no namespace is given.
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let (ns, val) = match trimmed.split_once(':') {
            Some((ns, val)) if !ns.trim().is_empty() => (ns, val),
            _ => ("tag", trimmed),
        };
        let tag = Self::new(ns, val);
        if tag.namespace.is_empty() || tag.value.is_empty() {
            return None;
        }
        Some(tag)
    }

    pub fn canonical(&self) -> String {
        format!("{}:{}", self.namespace, self.value)
    }
}

impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.namespace, self.value)
    }
}

fn normalize_segment(raw: &str) -> String {
    raw.trim()
        .to_ascii_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("_")
}

/// Boolean tag query (`tag:a -tag:b creator:c` + free text terms).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagQuery {
    pub include: Vec<Tag>,
    pub exclude: Vec<Tag>,
    pub text_terms: Vec<String>,
}

impl TagQuery {
    pub fn parse(input: &str) -> Self {
        let mut query = Self::default();
        for token in input.split_whitespace() {
            if let Some(negated) = token.strip_prefix('-') {
                if negated.contains(':')
                    && let Some(tag) = Tag::parse(negated)
                {
                    query.exclude.push(tag);
                    continue;
                }
            } else if token.contains(':')
                && let Some(tag) = Tag::parse(token)
            {
                query.include.push(tag);
                continue;
            }
            let cleaned = token.trim().to_ascii_lowercase();
            if !cleaned.is_empty() {
                query.text_terms.push(cleaned);
            }
        }
        query
    }

    pub fn matches(&self, item_tags: &[Tag], title: &str) -> bool {
        let title_lower = title.to_ascii_lowercase();
        let all_included = self.include.iter().all(|wanted| item_tags.contains(wanted));
        let none_excluded = self
            .exclude
            .iter()
            .all(|blocked| !item_tags.contains(blocked));
        let all_text = self
            .text_terms
            .iter()
            .all(|term| title_lower.contains(term.as_str()));
        all_included && none_excluded && all_text
    }
}

/// One playable Video, Clip, Gallery, or Image post indexed in the local Vault.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaItem {
    pub key: ItemKey,
    pub mode: Mode,
    pub title: String,
    pub duration_sec: Option<u32>,
    pub thumbnail_url: Option<String>,
    /// 64-bit perceptual difference hash (`dHash`) of the Still for cross-source deduplication.
    pub dhash: Option<u64>,
    pub creators: Vec<String>,
    pub tags: Vec<Tag>,
    pub metadata: serde_json::Value,
    pub indexed_at: DateTime<Utc>,
}

/// Unified cross-source Creator / Performer entity stored in the Vault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Creator {
    pub id: String,
    pub display_name: String,
    pub followed: bool,
    pub aliases: Vec<CreatorAlias>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatorAlias {
    pub source_id: String,
    pub remote_id: String,
    pub handle: String,
}

/// Timestamped scene bookmark inside a Video, optionally with `end_sec` for a saved A-B loop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub id: String,
    pub item_key: ItemKey,
    pub start_sec: f64,
    pub end_sec: Option<f64>,
    pub label: String,
    pub tags: Vec<Tag>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum MarkerError {
    #[error("marker start time must be non-negative and finite")]
    InvalidStart,
    #[error("A-B loop end time must be greater than start time")]
    InvalidRange,
}

impl Marker {
    pub fn validate(&self) -> Result<(), MarkerError> {
        if !self.start_sec.is_finite() || self.start_sec < 0.0 {
            return Err(MarkerError::InvalidStart);
        }
        if let Some(end) = self.end_sec
            && (!end.is_finite() || end <= self.start_sec)
        {
            return Err(MarkerError::InvalidRange);
        }
        Ok(())
    }

    pub fn is_loop(&self) -> bool {
        self.end_sec.is_some()
    }
}

/// Local playback history and completion signal for the Taste Graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryRecord {
    pub item_key: ItemKey,
    pub last_position_sec: f64,
    pub max_position_sec: f64,
    pub completion_ratio: f64,
    pub play_count: u32,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaylistKind {
    Saved,
    WatchLater,
    Custom,
}

impl PlaylistKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Saved => "saved",
            Self::WatchLater => "watch_later",
            Self::Custom => "custom",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "saved" => Some(Self::Saved),
            "watch_later" => Some(Self::WatchLater),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub kind: PlaylistKind,
    pub items: Vec<ItemKey>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StreamKind {
    Direct,
    Hls,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamCandidate {
    pub url: String,
    pub kind: StreamKind,
    pub quality: Option<String>,
    pub carry_required: bool,
    pub headers: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedStream {
    pub item_key: ItemKey,
    pub streams: Vec<StreamCandidate>,
    pub storyboard_vtt: Option<String>,
}

/// External Source Pack manifest (ADR 0012).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub modes: Vec<Mode>,
    pub allowed_domains: Vec<String>,
    pub entry: Option<String>,
    pub http_addon_url: Option<String>,
    pub signature: Option<String>,
}

/// Local affinity weight stored in the Vault for Taste Graph ranking (ADR 0014).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TasteWeight {
    pub entity_type: String,
    pub entity_id: String,
    pub score: f64,
    pub updated_at: DateTime<Utc>,
}

/// Paired LAN/PWA Companion device record (ADR 0011).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedDevice {
    pub device_id: String,
    pub label: String,
    pub token_hash: String,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_query_supports_namespaced_includes_excludes_and_text() {
        let q = TagQuery::parse("creator:Jane_Doe -tag:spoiler acoustic");
        assert_eq!(q.include, vec![Tag::new("creator", "jane_doe")]);
        assert_eq!(q.exclude, vec![Tag::new("tag", "spoiler")]);
        assert_eq!(q.text_terms, vec!["acoustic"]);

        let matching_tags = vec![Tag::new("creator", "jane_doe"), Tag::new("tag", "live")];
        assert!(q.matches(&matching_tags, "Unplugged Acoustic Set"));

        let blocked_tags = vec![
            Tag::new("creator", "jane_doe"),
            Tag::new("tag", "spoiler"),
        ];
        assert!(!q.matches(&blocked_tags, "Unplugged Acoustic Set"));
    }

    #[test]
    fn marker_validation_rejects_inverted_ab_loop() {
        let bad = Marker {
            id: "m1".into(),
            item_key: ItemKey::new("demo", "v1"),
            start_sec: 45.0,
            end_sec: Some(30.0),
            label: "Chorus".into(),
            tags: vec![],
            created_at: Utc::now(),
        };
        assert_eq!(bad.validate(), Err(MarkerError::InvalidRange));
    }
}
