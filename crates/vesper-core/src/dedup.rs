use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::MediaItem;

/// A deduplicated Browse card collapsing identical uploads across multiple Sources (ADR 0014).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemCluster {
    pub primary: MediaItem,
    pub alternates: Vec<MediaItem>,
    pub taste_score: f64,
}

/// Computes the Hamming distance between two 64-bit perceptual difference hashes (`dHash`).
pub fn hamming_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// Normalizes a media title by lowercasing, removing bracketed resolution/tag noise, and stripping punctuation.
pub fn normalize_title(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    let mut in_bracket = false;
    for ch in raw.chars() {
        match ch {
            '[' | '(' => in_bracket = true,
            ']' | ')' => in_bracket = false,
            _ if !in_bracket => {
                if ch.is_alphanumeric() || ch.is_whitespace() {
                    for lower in ch.to_lowercase() {
                        cleaned.push(lower);
                    }
                } else {
                    cleaned.push(' ');
                }
            }
            _ => {}
        }
    }
    cleaned
        .split_whitespace()
        .filter(|tok| !matches!(*tok, "hd" | "4k" | "1080p" | "720p" | "full" | "video"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Jaccard token similarity between two normalized titles (`0.0..=1.0`).
pub fn title_similarity(a: &str, b: &str) -> f64 {
    let norm_a = normalize_title(a);
    let norm_b = normalize_title(b);
    let set_a: HashSet<&str> = norm_a.split_whitespace().collect();
    let set_b: HashSet<&str> = norm_b.split_whitespace().collect();
    if set_a.is_empty() || set_b.is_empty() {
        return 0.0;
    }
    let intersection = set_a.intersection(&set_b).count() as f64;
    let union = set_a.union(&set_b).count() as f64;
    intersection / union
}

/// Returns whether two items from different Sources represent the same underlying work.
pub fn is_cross_source_duplicate(a: &MediaItem, b: &MediaItem) -> bool {
    if a.mode != b.mode || a.key.source_id == b.key.source_id {
        return false;
    }

    // If both durations are known, they must agree within max(10s, 5% of length).
    if let (Some(da), Some(db)) = (a.duration_sec, b.duration_sec) {
        let diff = da.abs_diff(db);
        let tolerance = ((da.max(db) as f64) * 0.05).round() as u32;
        if diff > tolerance.max(10) {
            return false;
        }
    }

    // Strong perceptual hash match (dHash Hamming distance <= 10 bits out of 64).
    if let (Some(ha), Some(hb)) = (a.dhash, b.dhash)
        && hamming_distance(ha, hb) <= 10
    {
        return true;
    }

    // Fallback: high normalized title token overlap.
    title_similarity(&a.title, &b.title) >= 0.72
}

/// Collapses cross-source duplicates into `ItemCluster`s while keeping the highest-ranked item primary.
pub fn collapse_duplicates(scored_items: Vec<(MediaItem, f64)>) -> Vec<ItemCluster> {
    let mut clusters: Vec<ItemCluster> = Vec::new();

    for (item, score) in scored_items {
        if let Some(existing) = clusters
            .iter_mut()
            .find(|c| is_cross_source_duplicate(&c.primary, &item))
        {
            existing.alternates.push(item);
            if score > existing.taste_score {
                existing.taste_score = score;
            }
        } else {
            clusters.push(ItemCluster {
                primary: item,
                alternates: Vec::new(),
                taste_score: score,
            });
        }
    }

    clusters
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::{ItemKey, Mode};

    fn item(source: &str, id: &str, title: &str, dur: u32, dhash: Option<u64>) -> MediaItem {
        MediaItem {
            key: ItemKey::new(source, id),
            mode: Mode::Watch,
            title: title.to_string(),
            duration_sec: Some(dur),
            thumbnail_url: None,
            dhash,
            creators: vec![],
            tags: vec![],
            metadata: serde_json::json!({}),
            indexed_at: Utc::now(),
        }
    }

    #[test]
    fn collapses_cross_source_reuploads_by_title_and_duration_or_dhash() {
        let a = item("source-a", "1", "Midnight Synth Session [1080p]", 600, Some(0xAAAA_BBBB_CCCC_DDDD));
        let b = item("source-b", "99", "Midnight Synth Session (HD)", 604, Some(0xAAAA_BBBB_CCCC_DDDF));
        let c = item("source-b", "100", "Unrelated Morning Walk", 600, Some(0x0000_0000_0000_0000));

        let clusters = collapse_duplicates(vec![(a, 5.0), (b, 4.0), (c, 1.0)]);
        assert_eq!(clusters.len(), 2);
        assert_eq!(clusters[0].primary.key.source_id, "source-a");
        assert_eq!(clusters[0].alternates.len(), 1);
        assert_eq!(clusters[0].alternates[0].key.source_id, "source-b");
        assert_eq!(clusters[1].primary.key.item_id, "100");
    }
}
