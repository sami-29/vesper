use rusqlite::Connection;

use crate::StorageError;

pub const CURRENT_SCHEMA_VERSION: i32 = 1;

const MIGRATION_V1: &str = r#"
CREATE TABLE IF NOT EXISTS sources (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    version TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    sort_order INTEGER NOT NULL DEFAULT 0,
    manifest_json TEXT NOT NULL,
    session_json TEXT,
    installed_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS items (
    canonical_key TEXT PRIMARY KEY,
    source_id TEXT NOT NULL,
    item_id TEXT NOT NULL,
    mode TEXT NOT NULL,
    title TEXT NOT NULL,
    duration_sec INTEGER,
    thumbnail_url TEXT,
    dhash INTEGER,
    creators_json TEXT NOT NULL DEFAULT '[]',
    tags_json TEXT NOT NULL DEFAULT '[]',
    metadata_json TEXT NOT NULL DEFAULT '{}',
    indexed_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_items_mode ON items(mode);
CREATE INDEX IF NOT EXISTS idx_items_source ON items(source_id);
CREATE INDEX IF NOT EXISTS idx_items_dhash ON items(dhash);

CREATE TABLE IF NOT EXISTS creators (
    id TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    followed INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS creator_aliases (
    creator_id TEXT NOT NULL REFERENCES creators(id) ON DELETE CASCADE,
    source_id TEXT NOT NULL,
    remote_id TEXT NOT NULL,
    handle TEXT NOT NULL,
    PRIMARY KEY (source_id, remote_id)
);

CREATE TABLE IF NOT EXISTS item_tags (
    canonical_key TEXT NOT NULL REFERENCES items(canonical_key) ON DELETE CASCADE,
    namespace TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (canonical_key, namespace, value)
);

CREATE INDEX IF NOT EXISTS idx_item_tags_ns_val ON item_tags(namespace, value);

CREATE TABLE IF NOT EXISTS history (
    canonical_key TEXT PRIMARY KEY REFERENCES items(canonical_key) ON DELETE CASCADE,
    last_position_sec REAL NOT NULL,
    max_position_sec REAL NOT NULL,
    completion_ratio REAL NOT NULL,
    play_count INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS markers (
    id TEXT PRIMARY KEY,
    canonical_key TEXT NOT NULL REFERENCES items(canonical_key) ON DELETE CASCADE,
    start_sec REAL NOT NULL,
    end_sec REAL,
    label TEXT NOT NULL,
    tags_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_markers_item ON markers(canonical_key, start_sec);

CREATE TABLE IF NOT EXISTS playlists (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS playlist_items (
    playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
    canonical_key TEXT NOT NULL REFERENCES items(canonical_key) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    added_at TEXT NOT NULL,
    PRIMARY KEY (playlist_id, canonical_key)
);

CREATE TABLE IF NOT EXISTS taste_weights (
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    score REAL NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (entity_type, entity_id)
);

CREATE INDEX IF NOT EXISTS idx_taste_weights_score ON taste_weights(entity_type, score DESC);

CREATE TABLE IF NOT EXISTS paired_devices (
    device_id TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    token_hash TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL,
    last_seen_at TEXT,
    revoked_at TEXT
);

CREATE VIRTUAL TABLE IF NOT EXISTS fts_items USING fts5(
    canonical_key UNINDEXED,
    title,
    creators,
    tags
);

CREATE VIRTUAL TABLE IF NOT EXISTS fts_markers USING fts5(
    marker_id UNINDEXED,
    canonical_key UNINDEXED,
    label,
    tags
);

INSERT OR IGNORE INTO playlists (id, name, kind, created_at)
VALUES
    ('saved', 'Saved', 'saved', '2026-01-01T00:00:00Z'),
    ('watch_later', 'Watch Later', 'watch_later', '2026-01-01T00:00:00Z');
"#;

pub fn migrate(conn: &Connection) -> Result<(), StorageError> {
    let version: i32 = conn.query_row("PRAGMA user_version;", [], |row| row.get(0))?;
    if version < 1 {
        conn.execute_batch(MIGRATION_V1)?;
        conn.pragma_update(None, "user_version", CURRENT_SCHEMA_VERSION)?;
    }
    Ok(())
}
