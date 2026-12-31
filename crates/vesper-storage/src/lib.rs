pub mod keychain;
pub mod schema;

use std::io::Write;
use std::path::{Path, PathBuf};

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use chrono::{DateTime, Utc};
use rusqlite::serialize::OwnedData;
use rusqlite::{Connection, DatabaseName, OptionalExtension, params};
use sha2::{Digest, Sha256};
use thiserror::Error;
use vesper_core::companion::generate_secret_token;
use vesper_core::{
    Creator, CreatorAlias, HistoryRecord, ItemKey, Marker, MediaItem, Mode, PairedDevice, Tag,
    TasteWeight,
};

pub use keychain::{MemoryKeyStore, OsKeychain, VaultKeyStore};

const VAULT_MAGIC: &[u8; 8] = b"VESPERV1";
const NONCE_LEN: usize = 12;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("keychain error: {0}")]
    Keychain(String),
    #[error("vault key rejected or vault file is corrupt")]
    InvalidKey,
    #[error("invalid marker: {0}")]
    InvalidMarker(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// Selects between the Operator's real encrypted Vault and the plausible-deniability Decoy Vault.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultMode {
    Primary,
    Decoy,
}

impl VaultMode {
    pub fn file_name(self) -> &'static str {
        match self {
            Self::Primary => "primary.vault",
            Self::Decoy => "decoy.vault",
        }
    }

    pub fn keychain_slot(self) -> &'static str {
        match self {
            Self::Primary => "primary-key",
            Self::Decoy => "decoy-key",
        }
    }
}

/// Encrypted SQLite Vault storing all local Vesper data (ADR 0013).
///
/// The SQLite database runs in memory so zero plaintext SQLite, WAL, or SHM sidecar files ever
/// touch disk. Every mutation atomically serializes and encrypts the database using authenticated
/// AES-256-GCM with a fresh 96-bit OS-random nonce.
pub struct Vault {
    conn: Connection,
    path: PathBuf,
    mode: VaultMode,
    key_bytes: [u8; 32],
}

impl Vault {
    /// Opens or creates an encrypted Vault inside `dir` using the given `VaultKeyStore`.
    pub fn open_with_keystore(
        dir: impl AsRef<Path>,
        mode: VaultMode,
        keystore: &dyn VaultKeyStore,
    ) -> Result<Self, StorageError> {
        let dir = dir.as_ref();
        std::fs::create_dir_all(dir)?;
        let key = keystore.load_or_create_key(mode.keychain_slot())?;
        let path = dir.join(mode.file_name());
        Self::open_with_key(path, mode, &key)
    }

    /// Opens or creates an encrypted Vault at `path` using an explicit encryption key.
    pub fn open_with_key(
        path: impl AsRef<Path>,
        mode: VaultMode,
        key: &str,
    ) -> Result<Self, StorageError> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }

        let key_bytes = derive_vault_key(key);
        let mut conn = Connection::open_in_memory()?;

        if path.exists() {
            let encrypted = std::fs::read(&path)?;
            let plaintext = decrypt_envelope(&encrypted, &key_bytes)?;
            let owned = owned_sqlite_buffer(&plaintext)?;
            conn.deserialize(DatabaseName::Main, owned, false)?;
        }

        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        schema::migrate(&conn)?;

        let vault = Self {
            conn,
            path,
            mode,
            key_bytes,
        };
        vault.flush()?;
        Ok(vault)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn mode(&self) -> VaultMode {
        self.mode
    }

    /// Serializes the in-memory SQLite database, encrypts it with AES-256-GCM, and atomically
    /// writes it to `self.path`.
    pub fn flush(&self) -> Result<(), StorageError> {
        let serialized = self.conn.serialize(DatabaseName::Main)?;
        let encrypted = encrypt_envelope(&serialized, &self.key_bytes)?;

        let tmp_path = self.path.with_extension("vault.tmp");
        {
            let mut file = std::fs::File::create(&tmp_path)?;
            file.write_all(&encrypted)?;
            file.sync_all()?;
        }
        std::fs::rename(&tmp_path, &self.path)?;
        Ok(())
    }

    /// Inserts or updates a MediaItem along with its normalized tags and FTS5 index row.
    pub fn upsert_item(&mut self, item: &MediaItem) -> Result<(), StorageError> {
        {
            let tx = self.conn.transaction()?;
            let canonical = item.key.canonical();
            let creators_json = serde_json::to_string(&item.creators)?;
            let tags_json = serde_json::to_string(&item.tags)?;
            let metadata_json = serde_json::to_string(&item.metadata)?;
            let dhash_i64 = item.dhash.map(|h| h as i64);

            tx.execute(
                r#"
                INSERT INTO items (
                    canonical_key, source_id, item_id, mode, title, duration_sec,
                    thumbnail_url, dhash, creators_json, tags_json, metadata_json, indexed_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                ON CONFLICT(canonical_key) DO UPDATE SET
                    mode = excluded.mode,
                    title = excluded.title,
                    duration_sec = excluded.duration_sec,
                    thumbnail_url = excluded.thumbnail_url,
                    dhash = COALESCE(excluded.dhash, items.dhash),
                    creators_json = excluded.creators_json,
                    tags_json = excluded.tags_json,
                    metadata_json = excluded.metadata_json,
                    indexed_at = excluded.indexed_at
                "#,
                params![
                    canonical,
                    item.key.source_id,
                    item.key.item_id,
                    item.mode.as_str(),
                    item.title,
                    item.duration_sec.map(i64::from),
                    item.thumbnail_url,
                    dhash_i64,
                    creators_json,
                    tags_json,
                    metadata_json,
                    item.indexed_at.to_rfc3339(),
                ],
            )?;

            tx.execute(
                "DELETE FROM item_tags WHERE canonical_key = ?1",
                params![canonical],
            )?;
            for tag in &item.tags {
                tx.execute(
                    "INSERT OR IGNORE INTO item_tags (canonical_key, namespace, value) VALUES (?1, ?2, ?3)",
                    params![canonical, tag.namespace, tag.value],
                )?;
            }

            let creators_text = item.creators.join(" ");
            let tags_text = item
                .tags
                .iter()
                .map(Tag::canonical)
                .collect::<Vec<_>>()
                .join(" ");

            tx.execute(
                "DELETE FROM fts_items WHERE canonical_key = ?1",
                params![canonical],
            )?;
            tx.execute(
                "INSERT INTO fts_items (canonical_key, title, creators, tags) VALUES (?1, ?2, ?3, ?4)",
                params![canonical, item.title, creators_text, tags_text],
            )?;

            tx.commit()?;
        }
        self.flush()
    }

    pub fn get_item(&self, key: &ItemKey) -> Result<Option<MediaItem>, StorageError> {
        let canonical = key.canonical();
        let row = self
            .conn
            .query_row(
                r#"
                SELECT source_id, item_id, mode, title, duration_sec, thumbnail_url,
                       dhash, creators_json, tags_json, metadata_json, indexed_at
                FROM items
                WHERE canonical_key = ?1
                "#,
                params![canonical],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, Option<i64>>(4)?,
                        row.get::<_, Option<String>>(5)?,
                        row.get::<_, Option<i64>>(6)?,
                        row.get::<_, String>(7)?,
                        row.get::<_, String>(8)?,
                        row.get::<_, String>(9)?,
                        row.get::<_, String>(10)?,
                    ))
                },
            )
            .optional()?;

        let Some((
            source_id,
            item_id,
            mode_str,
            title,
            duration_sec,
            thumbnail_url,
            dhash,
            creators_json,
            tags_json,
            metadata_json,
            indexed_at_str,
        )) = row
        else {
            return Ok(None);
        };

        Ok(Some(MediaItem {
            key: ItemKey::new(source_id, item_id),
            mode: Mode::parse(&mode_str).unwrap_or(Mode::Watch),
            title,
            duration_sec: duration_sec.and_then(|d| u32::try_from(d).ok()),
            thumbnail_url,
            dhash: dhash.map(|h| h as u64),
            creators: serde_json::from_str(&creators_json)?,
            tags: serde_json::from_str(&tags_json)?,
            metadata: serde_json::from_str(&metadata_json)?,
            indexed_at: parse_timestamp(&indexed_at_str),
        }))
    }

    /// Full-text searches indexed items across title, creators, and tags using FTS5.
    pub fn search_items_fts(&self, query: &str, limit: usize) -> Result<Vec<ItemKey>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT canonical_key FROM fts_items WHERE fts_items MATCH ?1 ORDER BY rank LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![query, limit as i64], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            if let Some(key) = ItemKey::parse(&row?) {
                out.push(key);
            }
        }
        Ok(out)
    }

    /// Inserts or updates a cross-source Creator and its source aliases.
    pub fn upsert_creator(&mut self, creator: &Creator) -> Result<(), StorageError> {
        {
            let tx = self.conn.transaction()?;
            tx.execute(
                r#"
                INSERT INTO creators (id, display_name, followed, created_at)
                VALUES (?1, ?2, ?3, ?4)
                ON CONFLICT(id) DO UPDATE SET
                    display_name = excluded.display_name,
                    followed = excluded.followed
                "#,
                params![
                    creator.id,
                    creator.display_name,
                    i32::from(creator.followed),
                    creator.created_at.to_rfc3339(),
                ],
            )?;

            for alias in &creator.aliases {
                tx.execute(
                    r#"
                    INSERT INTO creator_aliases (creator_id, source_id, remote_id, handle)
                    VALUES (?1, ?2, ?3, ?4)
                    ON CONFLICT(source_id, remote_id) DO UPDATE SET
                        creator_id = excluded.creator_id,
                        handle = excluded.handle
                    "#,
                    params![creator.id, alias.source_id, alias.remote_id, alias.handle],
                )?;
            }
            tx.commit()?;
        }
        self.flush()
    }

    pub fn list_followed_creators(&self) -> Result<Vec<Creator>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, display_name, followed, created_at FROM creators WHERE followed = 1 ORDER BY display_name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i32>(2)? != 0,
                row.get::<_, String>(3)?,
            ))
        })?;

        let mut creators = Vec::new();
        for row in rows {
            let (id, display_name, followed, created_at_str) = row?;
            let mut alias_stmt = self.conn.prepare(
                "SELECT source_id, remote_id, handle FROM creator_aliases WHERE creator_id = ?1",
            )?;
            let aliases = alias_stmt
                .query_map(params![id], |r| {
                    Ok(CreatorAlias {
                        source_id: r.get(0)?,
                        remote_id: r.get(1)?,
                        handle: r.get(2)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            creators.push(Creator {
                id,
                display_name,
                followed,
                aliases,
                created_at: parse_timestamp(&created_at_str),
            });
        }
        Ok(creators)
    }

    /// Saves a timestamped Marker (or A-B loop when `end_sec` is set) and updates FTS5.
    pub fn save_marker(&mut self, marker: &Marker) -> Result<(), StorageError> {
        marker
            .validate()
            .map_err(|err| StorageError::InvalidMarker(err.to_string()))?;

        {
            let tx = self.conn.transaction()?;
            let canonical = marker.item_key.canonical();
            let tags_json = serde_json::to_string(&marker.tags)?;

            tx.execute(
                r#"
                INSERT INTO markers (id, canonical_key, start_sec, end_sec, label, tags_json, created_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                ON CONFLICT(id) DO UPDATE SET
                    start_sec = excluded.start_sec,
                    end_sec = excluded.end_sec,
                    label = excluded.label,
                    tags_json = excluded.tags_json
                "#,
                params![
                    marker.id,
                    canonical,
                    marker.start_sec,
                    marker.end_sec,
                    marker.label,
                    tags_json,
                    marker.created_at.to_rfc3339(),
                ],
            )?;

            let tags_text = marker
                .tags
                .iter()
                .map(Tag::canonical)
                .collect::<Vec<_>>()
                .join(" ");
            tx.execute(
                "DELETE FROM fts_markers WHERE marker_id = ?1",
                params![marker.id],
            )?;
            tx.execute(
                "INSERT INTO fts_markers (marker_id, canonical_key, label, tags) VALUES (?1, ?2, ?3, ?4)",
                params![marker.id, canonical, marker.label, tags_text],
            )?;

            tx.commit()?;
        }
        self.flush()
    }

    pub fn list_markers_for_item(&self, key: &ItemKey) -> Result<Vec<Marker>, StorageError> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, canonical_key, start_sec, end_sec, label, tags_json, created_at
            FROM markers
            WHERE canonical_key = ?1
            ORDER BY start_sec ASC
            "#,
        )?;
        let rows = stmt.query_map(params![key.canonical()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, f64>(2)?,
                row.get::<_, Option<f64>>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
            ))
        })?;

        let mut out = Vec::new();
        for row in rows {
            let (id, canonical, start_sec, end_sec, label, tags_json, created_at) = row?;
            if let Some(item_key) = ItemKey::parse(&canonical) {
                out.push(Marker {
                    id,
                    item_key,
                    start_sec,
                    end_sec,
                    label,
                    tags: serde_json::from_str(&tags_json)?,
                    created_at: parse_timestamp(&created_at),
                });
            }
        }
        Ok(out)
    }

    pub fn search_markers_fts(&self, query: &str, limit: usize) -> Result<Vec<String>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT marker_id FROM fts_markers WHERE fts_markers MATCH ?1 ORDER BY rank LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![query, limit as i64], |row| row.get::<_, String>(0))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn delete_marker(&mut self, marker_id: &str) -> Result<bool, StorageError> {
        let deleted = {
            let tx = self.conn.transaction()?;
            let count = tx.execute("DELETE FROM markers WHERE id = ?1", params![marker_id])?;
            tx.execute(
                "DELETE FROM fts_markers WHERE marker_id = ?1",
                params![marker_id],
            )?;
            tx.commit()?;
            count
        };
        if deleted > 0 {
            self.flush()?;
        }
        Ok(deleted > 0)
    }

    pub fn record_history(&self, record: &HistoryRecord) -> Result<(), StorageError> {
        self.conn.execute(
            r#"
            INSERT INTO history (
                canonical_key, last_position_sec, max_position_sec, completion_ratio, play_count, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(canonical_key) DO UPDATE SET
                last_position_sec = excluded.last_position_sec,
                max_position_sec = MAX(history.max_position_sec, excluded.max_position_sec),
                completion_ratio = MAX(history.completion_ratio, excluded.completion_ratio),
                play_count = history.play_count + 1,
                updated_at = excluded.updated_at
            "#,
            params![
                record.item_key.canonical(),
                record.last_position_sec,
                record.max_position_sec,
                record.completion_ratio,
                i64::from(record.play_count.max(1)),
                record.updated_at.to_rfc3339(),
            ],
        )?;
        self.flush()
    }

    pub fn upsert_taste_weight(&self, weight: &TasteWeight) -> Result<(), StorageError> {
        self.conn.execute(
            r#"
            INSERT INTO taste_weights (entity_type, entity_id, score, updated_at)
            VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT(entity_type, entity_id) DO UPDATE SET
                score = excluded.score,
                updated_at = excluded.updated_at
            "#,
            params![
                weight.entity_type,
                weight.entity_id,
                weight.score,
                weight.updated_at.to_rfc3339(),
            ],
        )?;
        self.flush()
    }

    pub fn top_taste_weights(
        &self,
        entity_type: &str,
        limit: usize,
    ) -> Result<Vec<TasteWeight>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT entity_type, entity_id, score, updated_at FROM taste_weights WHERE entity_type = ?1 ORDER BY score DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![entity_type, limit as i64], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, f64>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (entity_type, entity_id, score, updated_at) = row?;
            out.push(TasteWeight {
                entity_type,
                entity_id,
                score,
                updated_at: parse_timestamp(&updated_at),
            });
        }
        Ok(out)
    }

    pub fn get_taste_weight(
        &self,
        entity_type: &str,
        entity_id: &str,
    ) -> Result<Option<TasteWeight>, StorageError> {
        let row = self
            .conn
            .query_row(
                "SELECT entity_type, entity_id, score, updated_at FROM taste_weights WHERE entity_type = ?1 AND entity_id = ?2",
                params![entity_type, entity_id.to_ascii_lowercase()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, f64>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?;
        Ok(row.map(|(entity_type, entity_id, score, updated_at)| TasteWeight {
            entity_type,
            entity_id,
            score,
            updated_at: parse_timestamp(&updated_at),
        }))
    }

    pub fn list_all_taste_weights(&self) -> Result<Vec<TasteWeight>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT entity_type, entity_id, score, updated_at FROM taste_weights")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, f64>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (entity_type, entity_id, score, updated_at) = row?;
            out.push(TasteWeight {
                entity_type,
                entity_id,
                score,
                updated_at: parse_timestamp(&updated_at),
            });
        }
        Ok(out)
    }

    pub fn register_paired_device(&self, device: &PairedDevice) -> Result<(), StorageError> {
        self.conn.execute(
            r#"
            INSERT INTO paired_devices (device_id, label, token_hash, created_at, last_seen_at, revoked_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            "#,
            params![
                device.device_id,
                device.label,
                device.token_hash,
                device.created_at.to_rfc3339(),
                device.last_seen_at.map(|ts| ts.to_rfc3339()),
                device.revoked_at.map(|ts| ts.to_rfc3339()),
            ],
        )?;
        self.flush()
    }

    pub fn verify_device_token(&self, token_hash: &str) -> Result<Option<String>, StorageError> {
        let device_id = self
            .conn
            .query_row(
                "SELECT device_id FROM paired_devices WHERE token_hash = ?1 AND revoked_at IS NULL",
                params![token_hash],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        if let Some(ref id) = device_id {
            let _ = self.conn.execute(
                "UPDATE paired_devices SET last_seen_at = ?1 WHERE device_id = ?2",
                params![Utc::now().to_rfc3339(), id],
            );
            let _ = self.flush();
        }
        Ok(device_id)
    }

    pub fn revoke_device(&self, device_id: &str) -> Result<bool, StorageError> {
        let updated = self.conn.execute(
            "UPDATE paired_devices SET revoked_at = ?1 WHERE device_id = ?2 AND revoked_at IS NULL",
            params![Utc::now().to_rfc3339(), device_id],
        )?;
        if updated > 0 {
            self.flush()?;
        }
        Ok(updated > 0)
    }

    pub fn list_paired_devices(&self) -> Result<Vec<PairedDevice>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT device_id, label, token_hash, created_at, last_seen_at, revoked_at FROM paired_devices ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (device_id, label, token_hash, created_at, last_seen_at, revoked_at) = row?;
            out.push(PairedDevice {
                device_id,
                label,
                token_hash,
                created_at: parse_timestamp(&created_at),
                last_seen_at: last_seen_at.as_deref().map(parse_timestamp),
                revoked_at: revoked_at.as_deref().map(parse_timestamp),
            });
        }
        Ok(out)
    }

    /// Exports a portable AES-256-GCM encrypted backup blob locked with `passphrase`.
    pub fn export_encrypted_backup(&self, passphrase: &str) -> Result<Vec<u8>, StorageError> {
        if passphrase.trim().len() < 8 {
            return Err(StorageError::InvalidKey);
        }
        let serialized = self.conn.serialize(DatabaseName::Main)?;
        let backup_key = derive_vault_key(passphrase);
        encrypt_envelope(&serialized, &backup_key)
    }

    /// Decrypts a portable `.vault` backup blob with `passphrase` and replaces the live Vault.
    pub fn import_encrypted_backup(
        &mut self,
        blob: &[u8],
        passphrase: &str,
    ) -> Result<(), StorageError> {
        let backup_key = derive_vault_key(passphrase);
        let plaintext = decrypt_envelope(blob, &backup_key)?;
        let owned = owned_sqlite_buffer(&plaintext)?;
        let mut restored = Connection::open_in_memory()?;
        restored.deserialize(DatabaseName::Main, owned, false)?;
        restored.execute_batch("PRAGMA foreign_keys = ON;")?;
        schema::migrate(&restored)?;
        self.conn = restored;
        self.flush()
    }

    pub fn get_marker(&self, marker_id: &str) -> Result<Option<Marker>, StorageError> {
        let row = self
            .conn
            .query_row(
                r#"
                SELECT id, canonical_key, start_sec, end_sec, label, tags_json, created_at
                FROM markers
                WHERE id = ?1
                "#,
                params![marker_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, f64>(2)?,
                        row.get::<_, Option<f64>>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, String>(6)?,
                    ))
                },
            )
            .optional()?;
        let Some((id, canonical, start_sec, end_sec, label, tags_json, created_at)) = row else {
            return Ok(None);
        };
        let Some(item_key) = ItemKey::parse(&canonical) else {
            return Ok(None);
        };
        Ok(Some(Marker {
            id,
            item_key,
            start_sec,
            end_sec,
            label,
            tags: serde_json::from_str(&tags_json)?,
            created_at: parse_timestamp(&created_at),
        }))
    }
}

fn derive_vault_key(key: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"vesper-vault-v1:");
    hasher.update(key.as_bytes());
    hasher.finalize().into()
}

fn encrypt_envelope(plaintext: &[u8], key_bytes: &[u8; 32]) -> Result<Vec<u8>, StorageError> {
    let cipher = Aes256Gcm::new_from_slice(key_bytes).map_err(|_| StorageError::InvalidKey)?;
    let random_hex = generate_secret_token()
        .ok_or_else(|| StorageError::Keychain("OS random generator unavailable".to_string()))?;
    let mut nonce_bytes = [0u8; NONCE_LEN];
    for (i, slot) in nonce_bytes.iter_mut().enumerate() {
        let byte_hex = &random_hex[i * 2..i * 2 + 2];
        *slot = u8::from_str_radix(byte_hex, 16).unwrap_or(0);
    }
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|_| StorageError::InvalidKey)?;

    let mut out = Vec::with_capacity(VAULT_MAGIC.len() + NONCE_LEN + ciphertext.len());
    out.extend_from_slice(VAULT_MAGIC);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

fn decrypt_envelope(envelope: &[u8], key_bytes: &[u8; 32]) -> Result<Vec<u8>, StorageError> {
    if envelope.len() < VAULT_MAGIC.len() + NONCE_LEN
        || &envelope[..VAULT_MAGIC.len()] != VAULT_MAGIC
    {
        return Err(StorageError::InvalidKey);
    }
    let nonce = Nonce::from_slice(&envelope[VAULT_MAGIC.len()..VAULT_MAGIC.len() + NONCE_LEN]);
    let ciphertext = &envelope[VAULT_MAGIC.len() + NONCE_LEN..];
    let cipher = Aes256Gcm::new_from_slice(key_bytes).map_err(|_| StorageError::InvalidKey)?;
    cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| StorageError::InvalidKey)
}

fn owned_sqlite_buffer(bytes: &[u8]) -> Result<OwnedData, StorageError> {
    use rusqlite::ffi::{sqlite3_malloc64, sqlite3_uint64};
    use std::ptr::NonNull;

    let size = bytes.len();
    let ptr = unsafe { sqlite3_malloc64(size as sqlite3_uint64) }.cast::<u8>();
    let Some(non_null) = NonNull::new(ptr) else {
        return Err(StorageError::Io(std::io::Error::new(
            std::io::ErrorKind::OutOfMemory,
            "sqlite3_malloc64 failed",
        )));
    };
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), non_null.as_ptr(), size);
        Ok(OwnedData::from_raw_nonnull(non_null, size))
    }
}

fn parse_timestamp(raw: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn sample_item(id: &str, title: &str) -> MediaItem {
        MediaItem {
            key: ItemKey::new("demo", id),
            mode: Mode::Watch,
            title: title.to_string(),
            duration_sec: Some(612),
            thumbnail_url: Some("https://cdn.example.com/thumb.jpg".to_string()),
            dhash: Some(0xDEAD_BEEF_CAFE_BABE),
            creators: vec!["Studio Nocturne".to_string()],
            tags: vec![Tag::new("tag", "ambient"), Tag::new("creator", "nocturne")],
            metadata: serde_json::json!({"resolution": "1080p"}),
            indexed_at: Utc::now(),
        }
    }

    #[test]
    fn vault_encrypts_at_rest_and_rejects_wrong_key() {
        let dir = tempdir().unwrap();
        let secret_title = "UltraSecretMidnightShowcase9941";

        {
            let mut vault = Vault::open_with_key(
                dir.path().join("primary.vault"),
                VaultMode::Primary,
                "correct-key-123",
            )
            .unwrap();
            vault.upsert_item(&sample_item("v1", secret_title)).unwrap();
        }

        // Raw file on disk must NOT contain the plaintext SQLite header or item title.
        let raw_bytes = std::fs::read(dir.path().join("primary.vault")).unwrap();
        assert!(!raw_bytes.starts_with(b"SQLite format 3"));
        assert!(raw_bytes.starts_with(VAULT_MAGIC));
        assert!(
            !raw_bytes
                .windows(secret_title.len())
                .any(|w| w == secret_title.as_bytes()),
            "vault file leaked plaintext title on disk"
        );

        // Reopening with the right key restores persisted data cleanly.
        let reopened = Vault::open_with_key(
            dir.path().join("primary.vault"),
            VaultMode::Primary,
            "correct-key-123",
        )
        .unwrap();
        assert_eq!(
            reopened
                .get_item(&ItemKey::new("demo", "v1"))
                .unwrap()
                .unwrap()
                .title,
            secret_title
        );

        // Wrong key must fail cleanly.
        let wrong = Vault::open_with_key(
            dir.path().join("primary.vault"),
            VaultMode::Primary,
            "wrong-key-999",
        );
        assert!(matches!(wrong, Err(StorageError::InvalidKey)));
    }

    #[test]
    fn decoy_vault_is_completely_isolated_from_primary() {
        let dir = tempdir().unwrap();
        let keystore = MemoryKeyStore::default();

        let mut primary =
            Vault::open_with_keystore(dir.path(), VaultMode::Primary, &keystore).unwrap();
        primary
            .upsert_item(&sample_item("v1", "Primary Only Video"))
            .unwrap();

        let decoy = Vault::open_with_keystore(dir.path(), VaultMode::Decoy, &keystore).unwrap();
        assert!(decoy.get_item(&ItemKey::new("demo", "v1")).unwrap().is_none());
    }

    #[test]
    fn markers_ab_loops_and_fts5_search_work_end_to_end() {
        let dir = tempdir().unwrap();
        let keystore = MemoryKeyStore::default();
        let mut vault =
            Vault::open_with_keystore(dir.path(), VaultMode::Primary, &keystore).unwrap();

        let item = sample_item("v42", "Synthwave Rooftop Session");
        vault.upsert_item(&item).unwrap();

        let marker = Marker {
            id: "m1".to_string(),
            item_key: item.key.clone(),
            start_sec: 120.5,
            end_sec: Some(155.0),
            label: "Neon Guitar Solo".to_string(),
            tags: vec![Tag::new("mood", "highlight")],
            created_at: Utc::now(),
        };
        vault.save_marker(&marker).unwrap();

        let found_items = vault.search_items_fts("rooftop", 10).unwrap();
        assert_eq!(found_items, vec![item.key.clone()]);

        let found_markers = vault.search_markers_fts("guitar", 10).unwrap();
        assert_eq!(found_markers, vec!["m1".to_string()]);

        let listed = vault.list_markers_for_item(&item.key).unwrap();
        assert_eq!(listed.len(), 1);
        assert!(listed[0].is_loop());
    }

    #[test]
    fn companion_device_tokens_verify_until_revoked() {
        let dir = tempdir().unwrap();
        let keystore = MemoryKeyStore::default();
        let vault = Vault::open_with_keystore(dir.path(), VaultMode::Primary, &keystore).unwrap();

        let device = PairedDevice {
            device_id: "phone-1".to_string(),
            label: "Pixel 9".to_string(),
            token_hash: "sha256:abcdef0123456789".to_string(),
            created_at: Utc::now(),
            last_seen_at: None,
            revoked_at: None,
        };
        vault.register_paired_device(&device).unwrap();
        assert_eq!(
            vault.verify_device_token("sha256:abcdef0123456789").unwrap(),
            Some("phone-1".to_string())
        );
        assert!(vault.revoke_device("phone-1").unwrap());
        assert_eq!(
            vault.verify_device_token("sha256:abcdef0123456789").unwrap(),
            None
        );
    }
}
