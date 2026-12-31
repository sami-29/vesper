use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::ServeDir;
use vesper_core::carry::{relay_media_type, rewrite_playlist, segment_content_type, url_encode};
use vesper_core::companion::{PairingBroker, generate_secret_token};
use vesper_core::dedup::collapse_duplicates;
use vesper_core::taste::{apply_signal, rank_for_you};
use vesper_core::{
    Creator, CreatorAlias, HistoryRecord, ItemCluster, ItemKey, Marker, MediaItem, Mode,
    PairedDevice, ResolvedStream, SourceManifest, StreamKind, Tag, TagQuery, TasteSignal,
};
use vesper_plugin_runtime::demo::{PEERTUBE_DEMO_SCRIPT, peertube_demo_manifest};
use vesper_plugin_runtime::{HttpClient, JsPluginHost, SourcePackIndex, UreqHttpClient};
use vesper_storage::Vault;

pub const DEFAULT_BIND_ADDR: &str = "127.0.0.1:8420";

/// Shared application state powering both the standalone daemon and Tauri v2 desktop shell.
pub struct AppState {
    pub vault: Mutex<Vault>,
    pub plugins: Mutex<HashMap<String, LoadedPlugin>>,
    pub http: Arc<dyn HttpClient>,
    pub pairing: PairingBroker,
}

pub struct LoadedPlugin {
    pub manifest: SourceManifest,
    pub script: String,
    pub enabled: bool,
    pub kv: Arc<Mutex<HashMap<String, String>>>,
}

impl AppState {
    pub fn new(vault: Vault, http: Arc<dyn HttpClient>) -> Self {
        Self {
            vault: Mutex::new(vault),
            plugins: Mutex::new(HashMap::new()),
            http,
            pairing: PairingBroker::default(),
        }
    }

    pub fn with_default_http(vault: Vault) -> Self {
        Self::new(vault, Arc::new(UreqHttpClient))
    }

    pub fn register_plugin(&self, manifest: SourceManifest, script: String, enabled: bool) {
        self.plugins.lock().unwrap().insert(
            manifest.id.clone(),
            LoadedPlugin {
                manifest,
                script,
                enabled,
                kv: Arc::new(Mutex::new(HashMap::new())),
            },
        );
    }
}

/// Builds the Vesper HTTP router, optionally serving the built Svelte 5 SPA from `web_dist_dir`.
pub fn build_router(state: Arc<AppState>, web_dist_dir: Option<PathBuf>) -> Router {
    let api = Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/sources", get(list_sources))
        .route("/api/v1/sources/demo", post(enable_demo_source))
        .route("/api/v1/sources/install", post(install_source_pack))
        .route("/api/v1/browse", get(browse))
        .route("/api/v1/search", get(search))
        .route("/api/v1/resolve/{source_id}/{item_id}", get(resolve_stream))
        .route("/api/v1/carry/playlist", get(carry_playlist))
        .route("/api/v1/carry/segment", get(carry_segment))
        .route("/api/v1/vault/markers", get(list_markers).post(save_marker))
        .route("/api/v1/vault/markers/{id}", delete(delete_marker))
        .route("/api/v1/vault/creators", get(list_followed_creators))
        .route("/api/v1/vault/creators/follow", post(follow_creator))
        .route("/api/v1/vault/history", post(record_history))
        .route("/api/v1/vault/search", get(vault_search))
        .route("/api/v1/vault/backup", post(export_vault_backup))
        .route("/api/v1/vault/restore", post(restore_vault_backup))
        .route("/api/v1/companion/pair", post(issue_pairing_code))
        .route("/api/v1/companion/redeem", post(redeem_pairing_code))
        .route("/api/v1/companion/devices", get(list_companion_devices))
        .route("/api/v1/companion/devices/{id}", delete(revoke_companion_device))
        .with_state(state)
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        );

    if let Some(dir) = web_dist_dir
        && dir.exists()
    {
        return api.fallback_service(ServeDir::new(dir));
    }
    api
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    version: &'static str,
    vault_mode: &'static str,
    sources_count: usize,
}

async fn health(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    let vault_mode = match state.vault.lock().unwrap().mode() {
        vesper_storage::VaultMode::Primary => "primary",
        vesper_storage::VaultMode::Decoy => "decoy",
    };
    let sources_count = state.plugins.lock().unwrap().len();
    Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        vault_mode,
        sources_count,
    })
}

#[derive(Serialize)]
struct SourceSummary {
    id: String,
    name: String,
    version: String,
    author: String,
    modes: Vec<Mode>,
    enabled: bool,
}

async fn list_sources(State(state): State<Arc<AppState>>) -> Json<Vec<SourceSummary>> {
    let plugins = state.plugins.lock().unwrap();
    let mut list: Vec<SourceSummary> = plugins
        .values()
        .map(|p| SourceSummary {
            id: p.manifest.id.clone(),
            name: p.manifest.name.clone(),
            version: p.manifest.version.clone(),
            author: p.manifest.author.clone(),
            modes: p.manifest.modes.clone(),
            enabled: p.enabled,
        })
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    Json(list)
}

async fn enable_demo_source(State(state): State<Arc<AppState>>) -> Json<SourceSummary> {
    let manifest = peertube_demo_manifest();
    let summary = SourceSummary {
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        author: manifest.author.clone(),
        modes: manifest.modes.clone(),
        enabled: true,
    };
    state.register_plugin(manifest, PEERTUBE_DEMO_SCRIPT.to_string(), true);
    Json(summary)
}

#[derive(Deserialize)]
struct InstallPackRequest {
    manifest_url: String,
}

#[derive(Serialize)]
struct InstallPackResponse {
    pack_id: String,
    installed_sources: Vec<String>,
    signature_verified: bool,
}

async fn install_source_pack(
    State(state): State<Arc<AppState>>,
    Json(req): Json<InstallPackRequest>,
) -> Result<Json<InstallPackResponse>, ApiError> {
    let manifest_url = req.manifest_url.trim();
    if !(manifest_url.starts_with("http://") || manifest_url.starts_with("https://")) {
        return Err(ApiError::bad_request(
            "manifest_url must be an http:// or https:// URL",
        ));
    }

    let resp = state
        .http
        .get(manifest_url, &[])
        .map_err(|e| ApiError::bad_gateway(e.to_string()))?;
    let pack: SourcePackIndex = serde_json::from_str(&resp.body)
        .map_err(|e| ApiError::bad_request(format!("invalid Source Pack manifest: {e}")))?;

    let signature_verified = pack
        .verify_signature()
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    let mut installed = Vec::new();
    for source in pack.sources {
        let Some(entry) = source.entry.as_deref() else {
            continue;
        };
        let script_url = vesper_core::carry::resolve_url(manifest_url, entry);
        let script_resp = state
            .http
            .get(&script_url, &[])
            .map_err(|e| ApiError::bad_gateway(format!("failed fetching plugin script: {e}")))?;
        installed.push(source.id.clone());
        state.register_plugin(source, script_resp.body, true);
    }

    Ok(Json(InstallPackResponse {
        pack_id: pack.pack_id,
        installed_sources: installed,
        signature_verified,
    }))
}

#[derive(Deserialize)]
struct BrowseParams {
    mode: Option<String>,
    source: Option<String>,
    cursor: Option<String>,
    sort: Option<String>,
    filter: Option<String>,
    dedup: Option<bool>,
}

#[derive(Serialize)]
struct SourceStatus {
    source_id: String,
    ok: bool,
    error: Option<String>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
struct BrowseResponse {
    mode: Mode,
    items: Vec<MediaItem>,
    clusters: Vec<ItemCluster>,
    sources: Vec<SourceStatus>,
}

fn finalize_feed(
    state: &AppState,
    raw_items: Vec<MediaItem>,
    sort: Option<&str>,
    filter: Option<&str>,
    dedup: bool,
) -> (Vec<MediaItem>, Vec<ItemCluster>) {
    let filtered: Vec<MediaItem> = match filter.map(str::trim).filter(|s| !s.is_empty()) {
        Some(expr) => {
            let query = TagQuery::parse(expr);
            raw_items
                .into_iter()
                .filter(|item| query.matches(&item.tags, &item.title))
                .collect()
        }
        None => raw_items,
    };

    let scored: Vec<(MediaItem, f64)> = if sort == Some("for_you") {
        let (weights, followed) = state
            .vault
            .lock()
            .ok()
            .map(|v| {
                let w = v.list_all_taste_weights().unwrap_or_default();
                let f = v
                    .list_followed_creators()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|c| c.display_name)
                    .collect::<Vec<_>>();
                (w, f)
            })
            .unwrap_or_default();
        rank_for_you(filtered, &weights, &followed, Utc::now())
    } else {
        filtered.into_iter().map(|i| (i, 0.0)).collect()
    };

    let clusters = if dedup {
        collapse_duplicates(scored)
    } else {
        scored
            .into_iter()
            .map(|(primary, taste_score)| ItemCluster {
                primary,
                alternates: Vec::new(),
                taste_score,
            })
            .collect()
    };

    let items = clusters.iter().map(|c| c.primary.clone()).collect();
    (items, clusters)
}

fn record_item_taste_signal(vault: &Vault, key: &ItemKey, signal: TasteSignal) {
    let Ok(Some(item)) = vault.get_item(key) else {
        return;
    };
    let now = Utc::now();
    for creator in &item.creators {
        let norm = creator.trim().to_ascii_lowercase();
        if norm.is_empty() {
            continue;
        }
        let existing = vault.get_taste_weight("creator", &norm).ok().flatten();
        let updated = apply_signal(existing.as_ref(), "creator", &norm, signal, now);
        let _ = vault.upsert_taste_weight(&updated);
    }
    for tag in &item.tags {
        if tag.namespace == "source" {
            continue;
        }
        let canon = tag.canonical();
        let existing = vault.get_taste_weight("tag", &canon).ok().flatten();
        let updated = apply_signal(existing.as_ref(), "tag", &canon, signal, now);
        let _ = vault.upsert_taste_weight(&updated);
    }
}

async fn browse(
    State(state): State<Arc<AppState>>,
    Query(params): Query<BrowseParams>,
) -> Json<BrowseResponse> {
    let mode = params
        .mode
        .as_deref()
        .and_then(Mode::parse)
        .unwrap_or(Mode::Watch);

    let targets: Vec<(SourceManifest, String, Arc<Mutex<HashMap<String, String>>>)> = {
        let guard = state.plugins.lock().unwrap();
        guard
            .values()
            .filter(|p| p.enabled && p.manifest.modes.contains(&mode))
            .filter(|p| {
                params
                    .source
                    .as_deref()
                    .is_none_or(|wanted| p.manifest.id == wanted)
            })
            .map(|p| (p.manifest.clone(), p.script.clone(), Arc::clone(&p.kv)))
            .collect()
    };

    let mut all_items = Vec::new();
    let mut statuses = Vec::new();

    for (manifest, script, kv) in targets {
        let host = JsPluginHost::with_kv(manifest.clone(), script, Arc::clone(&state.http), kv);
        match host.browse(mode, None, params.cursor.as_deref()) {
            Ok(page) => {
                if let Ok(mut vault) = state.vault.lock() {
                    for item in &page.items {
                        let _ = vault.upsert_item(item);
                    }
                }
                all_items.extend(page.items);
                statuses.push(SourceStatus {
                    source_id: manifest.id,
                    ok: true,
                    error: None,
                    next_cursor: page.next_cursor,
                });
            }
            Err(err) => {
                statuses.push(SourceStatus {
                    source_id: manifest.id,
                    ok: false,
                    error: Some(err.to_string()),
                    next_cursor: None,
                });
            }
        }
    }

    let (items, clusters) = finalize_feed(
        &state,
        all_items,
        params.sort.as_deref(),
        params.filter.as_deref(),
        params.dedup.unwrap_or(true),
    );

    Json(BrowseResponse {
        mode,
        items,
        clusters,
        sources: statuses,
    })
}

#[derive(Deserialize)]
struct SearchParams {
    mode: Option<String>,
    q: String,
    cursor: Option<String>,
    sort: Option<String>,
    filter: Option<String>,
    dedup: Option<bool>,
}

async fn search(
    State(state): State<Arc<AppState>>,
    Query(params): Query<SearchParams>,
) -> Json<BrowseResponse> {
    let mode = params
        .mode
        .as_deref()
        .and_then(Mode::parse)
        .unwrap_or(Mode::Watch);

    let targets: Vec<(SourceManifest, String, Arc<Mutex<HashMap<String, String>>>)> = {
        let guard = state.plugins.lock().unwrap();
        guard
            .values()
            .filter(|p| p.enabled && p.manifest.modes.contains(&mode))
            .map(|p| (p.manifest.clone(), p.script.clone(), Arc::clone(&p.kv)))
            .collect()
    };

    let mut all_items = Vec::new();
    let mut statuses = Vec::new();

    for (manifest, script, kv) in targets {
        let host = JsPluginHost::with_kv(manifest.clone(), script, Arc::clone(&state.http), kv);
        match host.search(mode, &params.q, params.cursor.as_deref()) {
            Ok(page) => {
                if let Ok(mut vault) = state.vault.lock() {
                    for item in &page.items {
                        let _ = vault.upsert_item(item);
                    }
                }
                all_items.extend(page.items);
                statuses.push(SourceStatus {
                    source_id: manifest.id,
                    ok: true,
                    error: None,
                    next_cursor: page.next_cursor,
                });
            }
            Err(err) => {
                statuses.push(SourceStatus {
                    source_id: manifest.id,
                    ok: false,
                    error: Some(err.to_string()),
                    next_cursor: None,
                });
            }
        }
    }

    let (items, clusters) = finalize_feed(
        &state,
        all_items,
        params.sort.as_deref(),
        params.filter.as_deref(),
        params.dedup.unwrap_or(true),
    );

    Json(BrowseResponse {
        mode,
        items,
        clusters,
        sources: statuses,
    })
}

async fn resolve_stream(
    State(state): State<Arc<AppState>>,
    Path((source_id, item_id)): Path<(String, String)>,
) -> Result<Json<ResolvedStream>, ApiError> {
    let plugin = {
        let guard = state.plugins.lock().unwrap();
        guard
            .get(&source_id)
            .map(|p| (p.manifest.clone(), p.script.clone(), Arc::clone(&p.kv)))
    }
    .ok_or_else(|| ApiError::not_found(format!("source '{source_id}' is not installed")))?;

    let host = JsPluginHost::with_kv(plugin.0, plugin.1, Arc::clone(&state.http), plugin.2);
    let mut resolved = host
        .resolve_stream(&item_id)
        .map_err(|e| ApiError::bad_gateway(e.to_string()))?;

    for cand in &mut resolved.streams {
        if cand.carry_required {
            cand.url = match cand.kind {
                StreamKind::Hls => format!("/api/v1/carry/playlist?url={}", url_encode(&cand.url)),
                StreamKind::Direct => {
                    format!("/api/v1/carry/segment?url={}", url_encode(&cand.url))
                }
            };
        }
    }

    Ok(Json(resolved))
}

#[derive(Deserialize)]
struct CarryParams {
    url: String,
}

async fn carry_playlist(
    State(state): State<Arc<AppState>>,
    Query(params): Query<CarryParams>,
) -> Result<Response, ApiError> {
    let resp = state
        .http
        .get(&params.url, &[])
        .map_err(|e| ApiError::bad_gateway(e.to_string()))?;
    let rewritten = rewrite_playlist(&resp.body, &params.url);
    let mut headers = relay_security_headers();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/vnd.apple.mpegurl"),
    );
    Ok((StatusCode::OK, headers, rewritten).into_response())
}

async fn carry_segment(
    State(state): State<Arc<AppState>>,
    Query(params): Query<CarryParams>,
) -> Result<Response, ApiError> {
    let resp = state
        .http
        .get(&params.url, &[])
        .map_err(|e| ApiError::bad_gateway(e.to_string()))?;
    let media_type = relay_media_type(segment_content_type(&params.url))
        .unwrap_or_else(|| "application/octet-stream".to_string());
    let mut headers = relay_security_headers();
    if let Ok(val) = HeaderValue::from_str(&media_type) {
        headers.insert(header::CONTENT_TYPE, val);
    }
    Ok((StatusCode::OK, headers, resp.body.into_bytes()).into_response())
}

fn relay_security_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; sandbox"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers
}

#[derive(Deserialize)]
struct MarkerListParams {
    item: String,
}

async fn list_markers(
    State(state): State<Arc<AppState>>,
    Query(params): Query<MarkerListParams>,
) -> Result<Json<Vec<Marker>>, ApiError> {
    let key = ItemKey::parse(&params.item)
        .ok_or_else(|| ApiError::bad_request("item must be source_id:item_id"))?;
    let vault = state.vault.lock().unwrap();
    let markers = vault
        .list_markers_for_item(&key)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(markers))
}

#[derive(Deserialize)]
struct SaveMarkerRequest {
    id: String,
    item_key: String,
    start_sec: f64,
    end_sec: Option<f64>,
    label: String,
    #[serde(default)]
    tags: Vec<String>,
}

async fn save_marker(
    State(state): State<Arc<AppState>>,
    Json(req): Json<SaveMarkerRequest>,
) -> Result<Json<Marker>, ApiError> {
    let item_key = ItemKey::parse(&req.item_key)
        .ok_or_else(|| ApiError::bad_request("item_key must be source_id:item_id"))?;
    let marker = Marker {
        id: req.id,
        item_key,
        start_sec: req.start_sec,
        end_sec: req.end_sec,
        label: req.label,
        tags: req.tags.iter().filter_map(|t| Tag::parse(t)).collect(),
        created_at: Utc::now(),
    };
    let mut vault = state.vault.lock().unwrap();
    vault
        .save_marker(&marker)
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    record_item_taste_signal(&vault, &marker.item_key, TasteSignal::MarkerAdded);
    Ok(Json(marker))
}

async fn list_followed_creators(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<Creator>>, ApiError> {
    let vault = state.vault.lock().unwrap();
    let list = vault
        .list_followed_creators()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(list))
}

#[derive(Deserialize)]
struct FollowCreatorRequest {
    display_name: String,
    source_id: String,
    #[serde(default)]
    remote_id: Option<String>,
    followed: bool,
}

async fn follow_creator(
    State(state): State<Arc<AppState>>,
    Json(req): Json<FollowCreatorRequest>,
) -> Result<Json<Creator>, ApiError> {
    let norm = req.display_name.trim().to_ascii_lowercase();
    if norm.is_empty() {
        return Err(ApiError::bad_request("display_name is required"));
    }
    let now = Utc::now();
    let creator = Creator {
        id: format!("creator:{norm}"),
        display_name: req.display_name.trim().to_string(),
        followed: req.followed,
        aliases: vec![CreatorAlias {
            source_id: req.source_id,
            remote_id: req.remote_id.unwrap_or_else(|| norm.clone()),
            handle: req.display_name.trim().to_string(),
        }],
        created_at: now,
    };
    let mut vault = state.vault.lock().unwrap();
    vault
        .upsert_creator(&creator)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    if req.followed {
        let existing = vault.get_taste_weight("creator", &norm).ok().flatten();
        let updated = apply_signal(
            existing.as_ref(),
            "creator",
            &norm,
            TasteSignal::CreatorFollowed,
            now,
        );
        let _ = vault.upsert_taste_weight(&updated);
    }
    Ok(Json(creator))
}

async fn delete_marker(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let mut vault = state.vault.lock().unwrap();
    vault
        .delete_marker(&id)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct RecordHistoryRequest {
    item_key: String,
    last_position_sec: f64,
    max_position_sec: f64,
    completion_ratio: f64,
}

async fn record_history(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RecordHistoryRequest>,
) -> Result<StatusCode, ApiError> {
    let item_key = ItemKey::parse(&req.item_key)
        .ok_or_else(|| ApiError::bad_request("item_key must be source_id:item_id"))?;
    let record = HistoryRecord {
        item_key,
        last_position_sec: req.last_position_sec,
        max_position_sec: req.max_position_sec,
        completion_ratio: req.completion_ratio,
        play_count: 1,
        updated_at: Utc::now(),
    };
    let vault = state.vault.lock().unwrap();
    vault
        .record_history(&record)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    record_item_taste_signal(
        &vault,
        &record.item_key,
        TasteSignal::WatchProgress {
            completion_ratio: record.completion_ratio,
        },
    );
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct VaultSearchParams {
    q: String,
}

#[derive(Serialize)]
struct VaultSearchResponse {
    item_keys: Vec<String>,
    marker_ids: Vec<String>,
    items: Vec<MediaItem>,
    markers: Vec<Marker>,
}

async fn vault_search(
    State(state): State<Arc<AppState>>,
    Query(params): Query<VaultSearchParams>,
) -> Result<Json<VaultSearchResponse>, ApiError> {
    let vault = state.vault.lock().unwrap();
    let keys = vault
        .search_items_fts(&params.q, 25)
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    let marker_ids = vault
        .search_markers_fts(&params.q, 25)
        .map_err(|e| ApiError::bad_request(e.to_string()))?;

    let items: Vec<MediaItem> = keys
        .iter()
        .filter_map(|k| vault.get_item(k).ok().flatten())
        .collect();
    let markers: Vec<Marker> = marker_ids
        .iter()
        .filter_map(|id| vault.get_marker(id).ok().flatten())
        .collect();

    Ok(Json(VaultSearchResponse {
        item_keys: keys.into_iter().map(|k| k.canonical()).collect(),
        marker_ids,
        items,
        markers,
    }))
}

#[derive(Serialize)]
struct PairingResponse {
    code: String,
    expires_at: String,
}

async fn issue_pairing_code(
    State(state): State<Arc<AppState>>,
) -> Result<Json<PairingResponse>, ApiError> {
    let challenge = state
        .pairing
        .issue()
        .ok_or_else(|| ApiError::internal("OS random source unavailable".to_string()))?;
    Ok(Json(PairingResponse {
        code: challenge.code,
        expires_at: challenge.expires_at.to_rfc3339(),
    }))
}

#[derive(Deserialize)]
struct RedeemPairingRequest {
    code: String,
    label: Option<String>,
}

#[derive(Serialize)]
struct RedeemPairingResponse {
    device_id: String,
    label: String,
    token: String,
}

async fn redeem_pairing_code(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RedeemPairingRequest>,
) -> Result<Response, ApiError> {
    if !state.pairing.consume(req.code.trim()) {
        return Err(ApiError::bad_request("pairing code is invalid or expired"));
    }
    let token = generate_secret_token()
        .ok_or_else(|| ApiError::internal("OS random source unavailable".to_string()))?;
    let device_id = format!("dev-{}", &token[..12]);
    let label = req
        .label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Companion Device")
        .to_string();

    let device = PairedDevice {
        device_id: device_id.clone(),
        label: label.clone(),
        token_hash: token.clone(),
        created_at: Utc::now(),
        last_seen_at: Some(Utc::now()),
        revoked_at: None,
    };

    state
        .vault
        .lock()
        .unwrap()
        .register_paired_device(&device)
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let mut headers = HeaderMap::new();
    let cookie = format!("vesper_device={token}; HttpOnly; SameSite=Strict; Path=/");
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        headers.insert(header::SET_COOKIE, val);
    }

    Ok((
        StatusCode::OK,
        headers,
        Json(RedeemPairingResponse {
            device_id,
            label,
            token,
        }),
    )
        .into_response())
}

#[derive(Serialize)]
struct PairedDeviceSummary {
    device_id: String,
    label: String,
    created_at: String,
    last_seen_at: Option<String>,
    revoked: bool,
}

async fn list_companion_devices(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<PairedDeviceSummary>>, ApiError> {
    let devices = state
        .vault
        .lock()
        .unwrap()
        .list_paired_devices()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(
        devices
            .into_iter()
            .map(|d| PairedDeviceSummary {
                device_id: d.device_id,
                label: d.label,
                created_at: d.created_at.to_rfc3339(),
                last_seen_at: d.last_seen_at.map(|ts| ts.to_rfc3339()),
                revoked: d.revoked_at.is_some(),
            })
            .collect(),
    ))
}

async fn revoke_companion_device(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    state
        .vault
        .lock()
        .unwrap()
        .revoke_device(&id)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct BackupRequest {
    passphrase: String,
}

async fn export_vault_backup(
    State(state): State<Arc<AppState>>,
    Json(req): Json<BackupRequest>,
) -> Result<Response, ApiError> {
    let bytes = state
        .vault
        .lock()
        .unwrap()
        .export_encrypted_backup(&req.passphrase)
        .map_err(|_| ApiError::bad_request("backup passphrase must be at least 8 characters"))?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"vesper-backup.vault\""),
    );
    Ok((StatusCode::OK, headers, bytes).into_response())
}

#[derive(Deserialize)]
struct RestoreRequest {
    passphrase: String,
    vault_hex: String,
}

async fn restore_vault_backup(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RestoreRequest>,
) -> Result<StatusCode, ApiError> {
    let bytes = decode_hex_bytes(&req.vault_hex)
        .ok_or_else(|| ApiError::bad_request("invalid backup payload encoding"))?;
    state
        .vault
        .lock()
        .unwrap()
        .import_encrypted_backup(&bytes, &req.passphrase)
        .map_err(|_| ApiError::bad_request("invalid backup passphrase or corrupt vault file"))?;
    Ok(StatusCode::NO_CONTENT)
}

fn decode_hex_bytes(input: &str) -> Option<Vec<u8>> {
    let clean = input.trim();
    if !clean.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(clean.len() / 2);
    for i in (0..clean.len()).step_by(2) {
        let byte = u8::from_str_radix(&clean[i..i + 2], 16).ok()?;
        out.push(byte);
    }
    Some(out)
}

struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn bad_request(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: msg.into(),
        }
    }
    fn not_found(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: msg.into(),
        }
    }
    fn bad_gateway(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_GATEWAY,
            message: msg.into(),
        }
    }
    fn internal(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: msg.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(serde_json::json!({ "error": self.message })),
        )
            .into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tempfile::tempdir;
    use tower::ServiceExt;
    use vesper_plugin_runtime::MockHttpClient;
    use vesper_storage::{MemoryKeyStore, VaultMode};

    fn test_app(mock: Arc<MockHttpClient>) -> Router {
        let dir = tempdir().unwrap();
        let keystore = MemoryKeyStore::default();
        let vault = Vault::open_with_keystore(dir.keep(), VaultMode::Primary, &keystore).unwrap();
        let state = Arc::new(AppState::new(vault, mock));
        build_router(state, None)
    }

    #[tokio::test]
    async fn health_enable_demo_browse_resolve_and_markers_flow() {
        let mock = Arc::new(MockHttpClient::default());
        mock.register(
            "https://framatube.org/api/v1/videos?count=20&start=0&sort=-trending",
            200,
            r#"{"data":[{"uuid":"v-100","name":"Midnight Synth Documentary","duration":900,"thumbnailPath":"/thumbs/100.jpg","channel":{"displayName":"Open Film"},"tags":["synth"]}]}"#,
        );
        mock.register(
            "https://framatube.org/api/v1/videos/v-100",
            200,
            r#"{"streamingPlaylists":[{"playlistUrl":"https://framatube.org/hls/v-100.m3u8"}],"files":[]}"#,
        );

        let app = test_app(mock);

        // 1. Health check starts empty (content-neutral core).
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let health: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(health["sources_count"], 0);

        // 2. Enable benign open-media demo Source.
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/sources/demo")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        // 3. Browse Watch mode -> indexes item into encrypted Vault.
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/browse?mode=watch")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let browse: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(browse["items"][0]["title"], "Midnight Synth Documentary");

        // 4. Resolve stream.
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/resolve/demo-peertube/v-100")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        // 5. Save a timestamped A-B Loop Marker & verify FTS5 search finds it.
        let marker_body = serde_json::json!({
            "id": "m-1",
            "item_key": "demo-peertube:v-100",
            "start_sec": 30.0,
            "end_sec": 45.0,
            "label": "Analog Bass Drop",
            "tags": ["mood:peak"]
        });
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/vault/markers")
                    .header("content-type", "application/json")
                    .body(Body::from(marker_body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/vault/search?q=analog")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let found: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(found["marker_ids"][0], "m-1");
    }
}
