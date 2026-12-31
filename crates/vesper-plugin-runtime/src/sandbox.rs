use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use boa_engine::object::ObjectInitializer;
use boa_engine::property::Attribute;
use boa_engine::{Context, JsArgs, JsError, JsResult, JsString, JsValue, NativeFunction, Source};
use chrono::Utc;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use vesper_core::{
    ItemKey, MediaItem, Mode, ResolvedStream, SourceManifest, StreamCandidate, StreamKind, Tag,
};

use crate::manifest::check_url_allowed;
use crate::{BrowsePage, RuntimeError};

const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
const MAX_LOOP_ITERATIONS: u64 = 100_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

/// Network transport used by the plugin sandbox and HTTP addon bridge.
pub trait HttpClient: Send + Sync {
    fn get(&self, url: &str, headers: &[(String, String)]) -> Result<HttpResponse, RuntimeError>;
}

/// Production HTTP client backed by `ureq` with strict timeouts.
#[derive(Debug, Default, Clone)]
pub struct UreqHttpClient;

impl HttpClient for UreqHttpClient {
    fn get(&self, url: &str, headers: &[(String, String)]) -> Result<HttpResponse, RuntimeError> {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(15)))
            .http_status_as_error(false)
            .build();
        let agent: ureq::Agent = config.into();
        let mut req = agent.get(url).header("User-Agent", DEFAULT_USER_AGENT);
        for (name, value) in headers {
            req = req.header(name, value);
        }
        let mut response = req
            .call()
            .map_err(|err| RuntimeError::Http(err.to_string()))?;
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(|err| RuntimeError::Http(err.to_string()))?;
        Ok(HttpResponse { status, body })
    }
}

/// Deterministic offline HTTP client for unit & contract tests.
#[derive(Default)]
pub struct MockHttpClient {
    responses: Mutex<HashMap<String, HttpResponse>>,
}

impl MockHttpClient {
    pub fn register(&self, url: impl Into<String>, status: u16, body: impl Into<String>) {
        self.responses.lock().unwrap().insert(
            url.into(),
            HttpResponse {
                status,
                body: body.into(),
            },
        );
    }
}

impl HttpClient for MockHttpClient {
    fn get(&self, url: &str, _headers: &[(String, String)]) -> Result<HttpResponse, RuntimeError> {
        self.responses
            .lock()
            .unwrap()
            .get(url)
            .cloned()
            .ok_or_else(|| RuntimeError::Http(format!("no mock response registered for {url}")))
    }
}

/// Sandboxed ECMAScript plugin host powered by pure-Rust `boa_engine` (ADR 0012).
///
/// Plugins receive zero filesystem, shell, environment, or arbitrary socket APIs. They can only
/// call the capability-scoped `vesper` global object (`fetch` restricted to `allowed_domains`,
/// `select` backed by Rust `scraper`, and plugin-scoped `kvGet`/`kvSet`).
pub struct JsPluginHost {
    manifest: SourceManifest,
    script: String,
    http: Arc<dyn HttpClient>,
    kv: Arc<Mutex<HashMap<String, String>>>,
}

impl JsPluginHost {
    pub fn new(
        manifest: SourceManifest,
        script: impl Into<String>,
        http: Arc<dyn HttpClient>,
    ) -> Self {
        Self::with_kv(manifest, script, http, Arc::new(Mutex::new(HashMap::new())))
    }

    pub fn with_kv(
        manifest: SourceManifest,
        script: impl Into<String>,
        http: Arc<dyn HttpClient>,
        kv: Arc<Mutex<HashMap<String, String>>>,
    ) -> Self {
        Self {
            manifest,
            script: script.into(),
            http,
            kv,
        }
    }

    pub fn manifest(&self) -> &SourceManifest {
        &self.manifest
    }

    pub fn browse(
        &self,
        mode: Mode,
        feed: Option<&str>,
        cursor: Option<&str>,
    ) -> Result<BrowsePage, RuntimeError> {
        let req = serde_json::json!({
            "mode": mode.as_str(),
            "feed": feed,
            "cursor": cursor,
        });
        let raw_json = self.invoke_entry("browse", &req)?;
        parse_browse_page(&self.manifest.id, mode, &raw_json)
    }

    pub fn search(
        &self,
        mode: Mode,
        query: &str,
        cursor: Option<&str>,
    ) -> Result<BrowsePage, RuntimeError> {
        let req = serde_json::json!({
            "mode": mode.as_str(),
            "query": query,
            "cursor": cursor,
        });
        let raw_json = self.invoke_entry("search", &req)?;
        parse_browse_page(&self.manifest.id, mode, &raw_json)
    }

    pub fn resolve_stream(&self, item_id: &str) -> Result<ResolvedStream, RuntimeError> {
        let req = serde_json::json!({ "itemId": item_id });
        let raw_json = self.invoke_entry("resolveStream", &req)?;
        parse_resolved_stream(&self.manifest.id, item_id, &raw_json)
    }

    /// Evaluates an arbitrary expression inside the sandbox (useful for sandbox-isolation tests).
    pub fn eval_json(&self, expr: &str) -> Result<serde_json::Value, RuntimeError> {
        let mut ctx = self.build_context()?;
        let wrapped = format!("JSON.stringify({expr})");
        let val = ctx
            .eval(Source::from_bytes(wrapped.as_bytes()))
            .map_err(|err| RuntimeError::Script(err.to_string()))?;
        let text = val
            .to_string(&mut ctx)
            .map_err(|err| RuntimeError::Script(err.to_string()))?
            .to_std_string_escaped();
        Ok(serde_json::from_str(&text)?)
    }

    fn invoke_entry(
        &self,
        fn_name: &str,
        arg: &serde_json::Value,
    ) -> Result<serde_json::Value, RuntimeError> {
        let mut ctx = self.build_context()?;
        ctx.eval(Source::from_bytes(self.script.as_bytes()))
            .map_err(|err| RuntimeError::Script(err.to_string()))?;

        let arg_literal = serde_json::to_string(arg)?;
        let call_src = format!(
            "(function() {{ \
                if (typeof globalThis.plugin !== 'object' || typeof globalThis.plugin.{fn_name} !== 'function') {{ \
                    throw new Error('plugin.{fn_name} is not defined'); \
                }} \
                return JSON.stringify(globalThis.plugin.{fn_name}({arg_literal})); \
            }})()"
        );
        let result = ctx
            .eval(Source::from_bytes(call_src.as_bytes()))
            .map_err(|err| RuntimeError::Script(err.to_string()))?;
        let json_str = result
            .to_string(&mut ctx)
            .map_err(|err| RuntimeError::Script(err.to_string()))?
            .to_std_string_escaped();
        Ok(serde_json::from_str(&json_str)?)
    }

    fn build_context(&self) -> Result<Context, RuntimeError> {
        let mut ctx = Context::default();
        ctx.runtime_limits_mut()
            .set_loop_iteration_limit(MAX_LOOP_ITERATIONS);

        let allowed_domains = Arc::new(self.manifest.allowed_domains.clone());
        let http = Arc::clone(&self.http);

        // SAFETY: closure captures only Arcs with no Boa GC pointers.
        let fetch_fn = unsafe {
            NativeFunction::from_closure(
                move |_this, args, context| -> JsResult<JsValue> {
                    let url_str = args
                        .get_or_undefined(0)
                        .to_string(context)?
                        .to_std_string_escaped();

                    if let Err(err) = check_url_allowed(&url_str, &allowed_domains) {
                        return Err(JsError::from_opaque(JsValue::from(JsString::from(
                            err.to_string(),
                        ))));
                    }

                    let mut headers = Vec::new();
                    if let Some(hdr_val) = args.get(1)
                        && !hdr_val.is_undefined()
                        && !hdr_val.is_null()
                    {
                        let hdr_json = hdr_val.to_string(context)?.to_std_string_escaped();
                        if let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&hdr_json)
                        {
                            headers.extend(map);
                        }
                    }

                    let resp = http.get(&url_str, &headers).map_err(|err| {
                        JsError::from_opaque(JsValue::from(JsString::from(err.to_string())))
                    })?;
                    let payload = serde_json::to_string(&resp).map_err(|err| {
                        JsError::from_opaque(JsValue::from(JsString::from(err.to_string())))
                    })?;
                    Ok(JsValue::from(JsString::from(payload)))
                },
            )
        };

        // `vesper.select(html, cssSelector)` -> JSON array of `{ text, attrs }`
        let select_fn = NativeFunction::from_fn_ptr(|_this, args, context| -> JsResult<JsValue> {
            let html_str = args
                .get_or_undefined(0)
                .to_string(context)?
                .to_std_string_escaped();
            let css_str = args
                .get_or_undefined(1)
                .to_string(context)?
                .to_std_string_escaped();
            let selector = Selector::parse(&css_str).map_err(|err| {
                JsError::from_opaque(JsValue::from(JsString::from(format!(
                    "invalid CSS selector '{css_str}': {err:?}"
                ))))
            })?;
            let doc = Html::parse_document(&html_str);
            let nodes: Vec<serde_json::Value> = doc
                .select(&selector)
                .map(|el| {
                    let text: String = el.text().collect::<Vec<_>>().join("").trim().to_string();
                    let attrs: HashMap<String, String> = el
                        .value()
                        .attrs()
                        .map(|(k, v)| (k.to_string(), v.to_string()))
                        .collect();
                    serde_json::json!({ "text": text, "attrs": attrs })
                })
                .collect();
            let encoded = serde_json::to_string(&nodes).unwrap_or_else(|_| "[]".to_string());
            Ok(JsValue::from(JsString::from(encoded)))
        });

        let kv_read = Arc::clone(&self.kv);
        // SAFETY: closure captures only Arc<Mutex<HashMap>> with no Boa GC pointers.
        let kv_get_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, context| -> JsResult<JsValue> {
                let key = args
                    .get_or_undefined(0)
                    .to_string(context)?
                    .to_std_string_escaped();
                let val = kv_read.lock().unwrap().get(&key).cloned();
                match val {
                    Some(v) => Ok(JsValue::from(JsString::from(v))),
                    None => Ok(JsValue::null()),
                }
            })
        };

        let kv_write = Arc::clone(&self.kv);
        // SAFETY: closure captures only Arc<Mutex<HashMap>> with no Boa GC pointers.
        let kv_set_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, context| -> JsResult<JsValue> {
                let key = args
                    .get_or_undefined(0)
                    .to_string(context)?
                    .to_std_string_escaped();
                let value = args
                    .get_or_undefined(1)
                    .to_string(context)?
                    .to_std_string_escaped();
                kv_write.lock().unwrap().insert(key, value);
                Ok(JsValue::undefined())
            })
        };

        let vesper_obj = ObjectInitializer::new(&mut ctx)
            .function(fetch_fn, JsString::from("fetch"), 2)
            .function(select_fn, JsString::from("select"), 2)
            .function(kv_get_fn, JsString::from("kvGet"), 1)
            .function(kv_set_fn, JsString::from("kvSet"), 2)
            .build();

        ctx.register_global_property(JsString::from("vesper"), vesper_obj, Attribute::READONLY)
            .map_err(|err| RuntimeError::Script(err.to_string()))?;

        Ok(ctx)
    }
}

#[derive(Deserialize)]
struct RawBrowsePage {
    #[serde(default)]
    items: Vec<RawItem>,
    #[serde(default, rename = "nextCursor")]
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
struct RawItem {
    id: String,
    title: String,
    #[serde(default, rename = "durationSec")]
    duration_sec: Option<u32>,
    #[serde(default, rename = "thumbnailUrl")]
    thumbnail_url: Option<String>,
    #[serde(default)]
    creators: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    metadata: serde_json::Value,
}

#[derive(Deserialize)]
struct RawResolvedStream {
    #[serde(default)]
    streams: Vec<RawStreamCandidate>,
    #[serde(default, rename = "storyboardVtt")]
    storyboard_vtt: Option<String>,
}

#[derive(Deserialize)]
struct RawStreamCandidate {
    url: String,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    quality: Option<String>,
    #[serde(default, rename = "carryRequired")]
    carry_required: bool,
    #[serde(default)]
    headers: HashMap<String, String>,
}

fn parse_browse_page(
    source_id: &str,
    mode: Mode,
    raw: &serde_json::Value,
) -> Result<BrowsePage, RuntimeError> {
    let parsed: RawBrowsePage = serde_json::from_value(raw.clone())?;
    let now = Utc::now();
    let items = parsed
        .items
        .into_iter()
        .map(|item| {
            let mut tags: Vec<Tag> = item
                .tags
                .into_iter()
                .filter_map(|t| Tag::parse(&t))
                .collect();
            tags.push(Tag::new("source", source_id));
            MediaItem {
                key: ItemKey::new(source_id, item.id),
                mode,
                title: item.title,
                duration_sec: item.duration_sec,
                thumbnail_url: item.thumbnail_url,
                dhash: None,
                creators: item.creators,
                tags,
                metadata: if item.metadata.is_null() {
                    serde_json::json!({})
                } else {
                    item.metadata
                },
                indexed_at: now,
            }
        })
        .collect();

    Ok(BrowsePage {
        items,
        next_cursor: parsed.next_cursor,
    })
}

fn parse_resolved_stream(
    source_id: &str,
    item_id: &str,
    raw: &serde_json::Value,
) -> Result<ResolvedStream, RuntimeError> {
    let parsed: RawResolvedStream = serde_json::from_value(raw.clone())?;
    let streams = parsed
        .streams
        .into_iter()
        .map(|cand| {
            let kind = match cand.kind.as_deref() {
                Some("hls") => StreamKind::Hls,
                _ => {
                    if cand
                        .url
                        .split('?')
                        .next()
                        .unwrap_or(&cand.url)
                        .to_ascii_lowercase()
                        .ends_with(".m3u8")
                    {
                        StreamKind::Hls
                    } else {
                        StreamKind::Direct
                    }
                }
            };
            StreamCandidate {
                url: cand.url,
                kind,
                quality: cand.quality,
                carry_required: cand.carry_required,
                headers: cand.headers.into_iter().collect(),
            }
        })
        .collect();

    Ok(ResolvedStream {
        item_key: ItemKey::new(source_id, item_id),
        streams,
        storyboard_vtt: parsed.storyboard_vtt,
    })
}
