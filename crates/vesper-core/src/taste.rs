use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};

use crate::{MediaItem, TasteWeight};

const HALF_LIFE_DAYS: f64 = 30.0;

/// Local user interaction signals that feed the encrypted Taste Graph (ADR 0014).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TasteSignal {
    WatchProgress { completion_ratio: f64 },
    MarkerAdded,
    Saved,
    CreatorFollowed,
}

impl TasteSignal {
    pub fn delta(self) -> f64 {
        match self {
            Self::WatchProgress { completion_ratio } => {
                if completion_ratio >= 0.70 {
                    2.5
                } else if completion_ratio >= 0.30 {
                    1.0
                } else if completion_ratio > 0.0 && completion_ratio < 0.10 {
                    -0.3
                } else {
                    0.2
                }
            }
            Self::MarkerAdded => 3.0,
            Self::Saved => 2.5,
            Self::CreatorFollowed => 4.0,
        }
    }
}

/// Applies exponential time decay to a stored weight based on elapsed days.
pub fn decayed_score(weight: &TasteWeight, now: DateTime<Utc>) -> f64 {
    let elapsed_secs = (now - weight.updated_at).num_seconds().max(0) as f64;
    let elapsed_days = elapsed_secs / 86_400.0;
    let decay = 0.5_f64.powf(elapsed_days / HALF_LIFE_DAYS);
    weight.score * decay
}

/// Updates an existing taste weight with a new signal, applying decay first.
pub fn apply_signal(
    existing: Option<&TasteWeight>,
    entity_type: &str,
    entity_id: &str,
    signal: TasteSignal,
    now: DateTime<Utc>,
) -> TasteWeight {
    let base = existing.map(|w| decayed_score(w, now)).unwrap_or(0.0);
    TasteWeight {
        entity_type: entity_type.to_string(),
        entity_id: entity_id.to_ascii_lowercase(),
        score: (base + signal.delta()).clamp(-10.0, 100.0),
        updated_at: now,
    }
}

/// Scores a single MediaItem against local Taste Graph weights and followed Creators.
pub fn score_item(
    item: &MediaItem,
    weights: &[TasteWeight],
    followed_creators: &HashSet<String>,
    now: DateTime<Utc>,
) -> f64 {
    let mut tag_map: HashMap<&str, f64> = HashMap::new();
    let mut creator_map: HashMap<&str, f64> = HashMap::new();

    for w in weights {
        let score = decayed_score(w, now);
        match w.entity_type.as_str() {
            "tag" => {
                tag_map.insert(w.entity_id.as_str(), score);
            }
            "creator" => {
                creator_map.insert(w.entity_id.as_str(), score);
            }
            _ => {}
        }
    }

    let mut total = 0.0;
    for creator in &item.creators {
        let norm = creator.trim().to_ascii_lowercase();
        if followed_creators.contains(&norm) {
            total += 5.0;
        }
        if let Some(w) = creator_map.get(norm.as_str()) {
            total += *w * 1.5;
        }
    }

    for tag in &item.tags {
        if tag.namespace == "source" {
            continue;
        }
        let canon = tag.canonical();
        if let Some(w) = tag_map.get(canon.as_str()) {
            total += *w;
        }
    }

    total
}

/// Ranks items in descending order of local Taste Graph affinity, preserving original order on ties.
pub fn rank_for_you(
    items: Vec<MediaItem>,
    weights: &[TasteWeight],
    followed_creators: &[String],
    now: DateTime<Utc>,
) -> Vec<(MediaItem, f64)> {
    let followed_set: HashSet<String> = followed_creators
        .iter()
        .map(|c| c.trim().to_ascii_lowercase())
        .collect();

    let mut scored: Vec<(usize, MediaItem, f64)> = items
        .into_iter()
        .enumerate()
        .map(|(idx, item)| {
            let s = score_item(&item, weights, &followed_set, now);
            (idx, item, s)
        })
        .collect();

    scored.sort_by(|a, b| {
        b.2.partial_cmp(&a.2)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });

    scored
        .into_iter()
        .map(|(_, item, score)| (item, score))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ItemKey, Mode, Tag};

    fn make_item(id: &str, creator: &str, tag: &str) -> MediaItem {
        MediaItem {
            key: ItemKey::new("demo", id),
            mode: Mode::Watch,
            title: id.to_string(),
            duration_sec: Some(300),
            thumbnail_url: None,
            dhash: None,
            creators: vec![creator.to_string()],
            tags: vec![Tag::new("tag", tag)],
            metadata: serde_json::json!({}),
            indexed_at: Utc::now(),
        }
    }

    #[test]
    fn for_you_ranks_followed_creators_and_high_affinity_tags_first() {
        let now = Utc::now();
        let w = apply_signal(None, "tag", "tag:synthwave", TasteSignal::MarkerAdded, now);
        let items = vec![
            make_item("plain", "Random", "news"),
            make_item("liked-tag", "Other", "synthwave"),
            make_item("followed", "Studio Nocturne", "ambient"),
        ];

        let ranked = rank_for_you(
            items,
            &[w],
            &["Studio Nocturne".to_string()],
            now,
        );
        assert_eq!(ranked[0].0.key.item_id, "followed");
        assert_eq!(ranked[1].0.key.item_id, "liked-tag");
        assert_eq!(ranked[2].0.key.item_id, "plain");
    }
}
