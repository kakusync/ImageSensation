use crate::credentials;
use crate::error::{AppError, AppResult};
use crate::logger::AppLogger;
use reqwest::{header::AUTHORIZATION, header::RETRY_AFTER, Client, StatusCode, Url};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_THUMBNAIL_BYTES: usize = 8 * 1024 * 1024;
const THUMBNAIL_CACHE_MAX_BYTES: u64 = 250 * 1024 * 1024; // Bounded 250 MB disk cache

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CivitaiSource {
    Civitai,
    CivitaiRed,
}

impl CivitaiSource {
    pub fn api_base(self) -> &'static str {
        match self {
            CivitaiSource::Civitai => "https://civitai.com/api/v1",
            CivitaiSource::CivitaiRed => "https://civitai.red/api/v1",
        }
    }

    pub fn token_slot(self) -> &'static str {
        match self {
            CivitaiSource::Civitai => "civitai_api_token",
            CivitaiSource::CivitaiRed => "civitai_red_api_token",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CivitaiSource::Civitai => "civitai.com/api/v1",
            CivitaiSource::CivitaiRed => "civitai.red/api/v1",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CivitaiSearchParams {
    pub source: CivitaiSource,
    pub query: Option<String>,
    pub model_type: Option<String>,
    pub base_model: Option<String>,
    pub sort: Option<String>,
    pub period: Option<String>,
    pub tag: Option<String>,
    pub username: Option<String>,
    pub nsfw: bool,
    pub limit: Option<u32>,
    pub cursor: Option<String>,
    // Clearly separated client-side post-filters:
    pub safetensors_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CivitaiImageMeta {
    pub url: String,
    pub nsfw_level: Option<i64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub prompt: Option<String>,
    pub negative_prompt: Option<String>,
    pub sampler: Option<String>,
    pub cfg_scale: Option<f64>,
    pub steps: Option<i32>,
    pub seed: Option<i64>,
    pub clip_skip: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CivitaiFileSummary {
    pub id: i64,
    pub name: String,
    pub size_kb: f64,
    pub format: Option<String>,
    pub precision: Option<String>,
    pub sha256: Option<String>,
    pub autov2: Option<String>,
    pub download_url: String,
    pub is_primary: bool,
    pub is_pickle_risk: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CivitaiVersionSummary {
    pub id: i64,
    pub model_id: i64,
    pub name: String,
    pub base_model: String,
    pub air_urn: String,
    pub trained_words: Vec<String>,
    pub download_url: Option<String>,
    pub files: Vec<CivitaiFileSummary>,
    pub images: Vec<CivitaiImageMeta>,
    pub description_html: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CivitaiModelSummary {
    pub id: i64,
    pub name: String,
    pub model_type: String,
    pub creator_name: String,
    pub nsfw: bool,
    pub tags: Vec<String>,
    pub base_models: Vec<String>,
    pub download_count: i64,
    pub favorite_count: i64,
    pub rating: Option<f64>,
    pub latest_version: Option<CivitaiVersionSummary>,
    pub thumbnail_url: Option<String>,
    pub source_endpoint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CivitaiModelDetail {
    pub id: i64,
    pub name: String,
    pub model_type: String,
    pub creator_name: String,
    pub nsfw: bool,
    pub description_html: String,
    pub tags: Vec<String>,
    pub allow_commercial_use: Option<String>,
    pub versions: Vec<CivitaiVersionSummary>,
    pub source_endpoint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CivitaiSearchResponse {
    pub items: Vec<CivitaiModelSummary>,
    pub next_cursor: Option<String>,
    pub source_endpoint: String,
    pub server_filters_applied: Vec<String>,
    pub client_filters_applied: Vec<String>,
    pub raw_count_before_client_filter: usize,
    pub cooldown_until_epoch_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThumbnailCacheStats {
    pub file_count: usize,
    pub total_bytes: u64,
    pub max_bytes: u64,
    pub cache_dir: String,
}

#[derive(Clone)]
pub struct CivitaiClient {
    http: Client,
    logger: AppLogger,
    thumbnails_dir: PathBuf,
    cooldown_until_ms: Arc<Mutex<Option<u64>>>,
}

impl CivitaiClient {
    pub fn new(logger: AppLogger, thumbnails_dir: PathBuf) -> Self {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .user_agent("AetherStudio/0.2 (Windows Desktop; Official API Client)")
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            http,
            logger,
            thumbnails_dir,
            cooldown_until_ms: Arc::new(Mutex::new(None)),
        }
    }

    pub fn cooldown_until_ms(&self) -> Option<u64> {
        let now = now_epoch_ms();
        let mut g = self.cooldown_until_ms.lock().ok()?;
        if let Some(until) = *g {
            if until > now {
                return Some(until);
            }
            *g = None;
        }
        None
    }

    fn set_cooldown_secs(&self, secs: u64) -> u64 {
        let until = now_epoch_ms().saturating_add(secs.saturating_mul(1000));
        if let Ok(mut g) = self.cooldown_until_ms.lock() {
            *g = Some(until);
        }
        until
    }

    fn read_auth_token(&self, source: CivitaiSource) -> Option<String> {
        if let Ok(Some(tok)) = credentials::read_token_internal(source.token_slot()) {
            if !tok.trim().is_empty() {
                return Some(tok.trim().to_string());
            }
        }
        // Optional fallback to primary Civitai token for Civitai Red if separate key not set
        if source == CivitaiSource::CivitaiRed {
            if let Ok(Some(tok)) = credentials::read_token_internal("civitai_api_token") {
                if !tok.trim().is_empty() {
                    return Some(tok.trim().to_string());
                }
            }
        }
        None
    }

    async fn get_json_with_backoff(&self, url: Url, source: CivitaiSource) -> AppResult<Value> {
        if let Some(until) = self.cooldown_until_ms() {
            let wait_s = (until.saturating_sub(now_epoch_ms()) / 1000).max(1);
            return Err(AppError::new(
                "API_RATE_LIMITED",
                "API rate-limit cooldown active",
                format!(
                    "{} asked Aether Studio to wait before sending more requests (~{wait_s}s remaining).",
                    source.label()
                ),
                true,
                vec![
                    "Wait for the cooldown timer to finish before retrying.",
                    "Avoid rapid repeated searches.",
                ],
            ));
        }

        let token = self.read_auth_token(source);
        let mut attempt = 0u32;
        let max_attempts = 3u32;

        loop {
            attempt += 1;
            let mut req = self.http.get(url.clone());
            if let Some(tok) = &token {
                req = req.header(AUTHORIZATION, format!("Bearer {tok}"));
            }

            let resp = req.send().await.map_err(|e| {
                AppError::new(
                    "CIVITAI_NETWORK_ERROR",
                    "Could not reach Civitai API",
                    format!("Request to {} failed: {e}", source.label()),
                    true,
                    vec![
                        "Check your internet connection and verify no firewall blocks civitai.com / civitai.red.",
                        "Local generation, Library, and Gallery continue working 100% offline.",
                    ],
                )
            })?;

            let status = resp.status();

            if status == StatusCode::UNAUTHORIZED {
                return Err(AppError::new(
                    "API_UNAUTHORIZED",
                    "API token rejected (401 Unauthorized)",
                    format!(
                        "{} rejected the API request (missing, expired, or invalid bearer token). Existing tokens were not printed or logged.",
                        source.label()
                    ),
                    true,
                    vec![
                        "Update your API token in Settings > Security & Credentials (stored in Windows Credential Manager).",
                        "Confirm your token has access for the selected endpoint.",
                    ],
                ));
            }

            if status == StatusCode::TOO_MANY_REQUESTS || status == StatusCode::SERVICE_UNAVAILABLE
            {
                let retry_after = resp
                    .headers()
                    .get(RETRY_AFTER)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.trim().parse::<u64>().ok());
                let backoff_secs = retry_after.unwrap_or(2u64.pow(attempt)).clamp(2, 60);
                let until = self.set_cooldown_secs(backoff_secs);
                self.logger.warn(
                    "civitai",
                    format!(
                        "{} returned HTTP {status} (attempt {attempt}/{max_attempts}); backing off {backoff_secs}s (until {until}).",
                        source.label()
                    ),
                );
                if attempt >= max_attempts || backoff_secs > 10 {
                    return Err(AppError::new(
                        "API_RATE_LIMITED",
                        format!("Rate limited ({status})"),
                        format!(
                            "{} temporarily throttled requests. Cooldown active for {backoff_secs}s.",
                            source.label()
                        ),
                        true,
                        vec![
                            format!("Wait {backoff_secs}s before searching again."),
                            "Do not attempt to bypass rate limits.",
                        ],
                    ));
                }
                tokio::time::sleep(Duration::from_secs(backoff_secs)).await;
                continue;
            }

            if !status.is_success() {
                let body = resp.text().await.unwrap_or_default();
                let snippet: String = body.chars().take(240).collect();
                return Err(AppError::new(
                    "CIVITAI_HTTP_ERROR",
                    format!("Civitai API error ({status})"),
                    format!("{} returned HTTP {status}.", source.label()),
                    true,
                    vec!["Review query filters and retry."],
                )
                .with_details(snippet));
            }

            // Clear cooldown on healthy response
            if let Ok(mut g) = self.cooldown_until_ms.lock() {
                *g = None;
            }

            return resp.json::<Value>().await.map_err(|e| {
                AppError::invalid_input(
                    "Invalid Civitai API response",
                    format!("Failed to decode JSON response: {e}"),
                )
            });
        }
    }

    pub async fn search_models(
        &self,
        params: &CivitaiSearchParams,
    ) -> AppResult<CivitaiSearchResponse> {
        let mut url = Url::parse(&format!("{}/models", params.source.api_base()))
            .map_err(|e| AppError::invalid_input("Invalid API URL", e.to_string()))?;

        let mut server_filters = Vec::new();
        let mut client_filters = Vec::new();

        {
            let mut q = url.query_pairs_mut();
            let limit = params.limit.unwrap_or(20).clamp(1, 50);
            q.append_pair("limit", &limit.to_string());

            if let Some(query) = params.query.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                q.append_pair("query", query);
                server_filters.push(format!("query={query}"));
            }
            if let Some(mt) = params.model_type.as_deref().filter(|s| !s.is_empty() && *s != "All")
            {
                let api_type = map_model_type_to_api(mt);
                q.append_pair("types", api_type);
                server_filters.push(format!("types={api_type}"));
            }
            if let Some(bm) = params.base_model.as_deref().filter(|s| !s.is_empty() && *s != "All")
            {
                let api_base = map_base_model_to_api(bm);
                q.append_pair("baseModels", api_base);
                server_filters.push(format!("baseModels={api_base}"));
            }
            if let Some(sort) = params.sort.as_deref().filter(|s| !s.is_empty()) {
                q.append_pair("sort", sort);
                server_filters.push(format!("sort={sort}"));
            }
            if let Some(period) = params.period.as_deref().filter(|s| !s.is_empty()) {
                q.append_pair("period", period);
                server_filters.push(format!("period={period}"));
            }
            if let Some(tag) = params.tag.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                q.append_pair("tag", tag);
                server_filters.push(format!("tag={tag}"));
            }
            if let Some(user) = params.username.as_deref().map(str::trim).filter(|s| !s.is_empty())
            {
                q.append_pair("username", user);
                server_filters.push(format!("username={user}"));
            }
            q.append_pair("nsfw", if params.nsfw { "true" } else { "false" });
            server_filters.push(format!("nsfw={}", params.nsfw));

            if let Some(cursor) = params.cursor.as_deref().filter(|s| !s.is_empty()) {
                q.append_pair("cursor", cursor);
            }
        }

        if params.safetensors_only {
            client_filters.push("format=SafeTensors".to_string());
        }

        self.logger.info(
            "civitai",
            format!("GET {} ({})", params.source.label(), server_filters.join(", ")),
        );

        let body = self.get_json_with_backoff(url, params.source).await?;
        let raw_items = body
            .get("items")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let raw_count = raw_items.len();

        let next_cursor = body
            .pointer("/metadata/nextCursor")
            .and_then(|v| v.as_str())
            .map(String::from);

        let mut parsed_items: Vec<CivitaiModelSummary> = raw_items
            .iter()
            .filter_map(|item| parse_model_summary(item, params.source))
            .collect();

        if params.safetensors_only {
            parsed_items.retain(|m| {
                m.latest_version.as_ref().is_some_and(|v| {
                    v.files.iter().any(|f| {
                        f.format
                            .as_deref()
                            .is_some_and(|fmt| fmt.eq_ignore_ascii_case("SafeTensor"))
                            || f.name.to_ascii_lowercase().ends_with(".safetensors")
                    })
                })
            });
        }

        Ok(CivitaiSearchResponse {
            items: parsed_items,
            next_cursor,
            source_endpoint: params.source.label().to_string(),
            server_filters_applied: server_filters,
            client_filters_applied: client_filters,
            raw_count_before_client_filter: raw_count,
            cooldown_until_epoch_ms: self.cooldown_until_ms(),
        })
    }

    pub async fn get_model_detail(
        &self,
        source: CivitaiSource,
        model_id: i64,
    ) -> AppResult<CivitaiModelDetail> {
        let url = Url::parse(&format!("{}/models/{model_id}", source.api_base()))
            .map_err(|e| AppError::invalid_input("Invalid model URL", e.to_string()))?;
        let body = self.get_json_with_backoff(url, source).await?;
        parse_model_detail(&body, source).ok_or_else(|| {
            AppError::invalid_input(
                "Malformed model detail response",
                "Civitai API returned an incomplete model object.",
            )
        })
    }

    /// Looks up a resource version by SHA-256 hash using the official documented endpoint.
    #[allow(dead_code)]
    pub async fn lookup_version_by_hash(
        &self,
        source: CivitaiSource,
        sha256: &str,
    ) -> AppResult<CivitaiVersionSummary> {
        let clean = sha256.trim().to_ascii_lowercase();
        let url = Url::parse(&format!("{}/model-versions/by-hash/{clean}", source.api_base()))
            .map_err(|e| AppError::invalid_input("Invalid hash lookup URL", e.to_string()))?;
        let body = self.get_json_with_backoff(url, source).await?;
        let model_id = body.get("modelId").and_then(|v| v.as_i64()).unwrap_or(0);
        let model_type = body
            .pointer("/model/type")
            .and_then(|v| v.as_str())
            .unwrap_or("Checkpoint");
        parse_version(&body, model_id, model_type).ok_or_else(|| {
            AppError::invalid_input("Model version not found", "No matching version returned.")
        })
    }

    /// Downloads and caches a remote Civitai preview thumbnail on disk (strict bounded 250 MB LRU cache).
    pub async fn cache_thumbnail(&self, raw_url: &str) -> AppResult<PathBuf> {
        let parsed = Url::parse(raw_url.trim())
            .map_err(|e| AppError::invalid_input("Invalid thumbnail URL", e.to_string()))?;

        if parsed.scheme() != "https" {
            return Err(AppError::invalid_input(
                "Blocked insecure thumbnail URL",
                "Only HTTPS thumbnails from Civitai hosts are cached.",
            ));
        }

        let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
        let allowed_host = host == "civitai.com"
            || host.ends_with(".civitai.com")
            || host == "civitai.red"
            || host.ends_with(".civitai.red");
        if !allowed_host {
            return Err(AppError::invalid_input(
                "Blocked thumbnail host",
                format!("Thumbnail host '{host}' is not an allowed Civitai CDN domain."),
            ));
        }

        fs::create_dir_all(&self.thumbnails_dir)
            .map_err(|e| AppError::io("Failed to create thumbnail cache directory", e))?;

        let key = hex::encode(Sha256::digest(raw_url.as_bytes()));
        let ext = if raw_url.to_ascii_lowercase().contains(".png") {
            "png"
        } else if raw_url.to_ascii_lowercase().contains(".webp") {
            "webp"
        } else {
            "jpg"
        };
        let target = self.thumbnails_dir.join(format!("{key}.{ext}"));
        if target.exists() {
            return Ok(target);
        }

        let resp = self
            .http
            .get(parsed)
            .timeout(Duration::from_secs(15))
            .send()
            .await
            .map_err(|e| AppError::invalid_input("Thumbnail fetch failed", e.to_string()))?;

        if !resp.status().is_success() {
            return Err(AppError::invalid_input(
                "Thumbnail unavailable",
                format!("CDN returned HTTP {}", resp.status()),
            ));
        }

        let ct = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !ct.starts_with("image/") {
            return Err(AppError::invalid_input(
                "Invalid thumbnail content type",
                format!("Expected image/*, received '{ct}'."),
            ));
        }

        let bytes = resp
            .bytes()
            .await
            .map_err(|e| AppError::invalid_input("Thumbnail read failed", e.to_string()))?;
        if bytes.len() > MAX_THUMBNAIL_BYTES {
            return Err(AppError::invalid_input(
                "Thumbnail too large",
                "Skipped caching image exceeding 8 MB thumbnail limit.",
            ));
        }

        let tmp = target.with_extension("tmp");
        fs::write(&tmp, &bytes).map_err(|e| AppError::io("Failed saving cached thumbnail", e))?;
        let _ = fs::rename(&tmp, &target);

        evict_thumbnail_cache_if_needed(&self.thumbnails_dir, THUMBNAIL_CACHE_MAX_BYTES);
        Ok(target)
    }

    pub fn thumbnail_cache_stats(&self) -> ThumbnailCacheStats {
        let mut count = 0usize;
        let mut total = 0u64;
        if let Ok(entries) = fs::read_dir(&self.thumbnails_dir) {
            for e in entries.flatten() {
                if let Ok(m) = e.metadata() {
                    if m.is_file() {
                        count += 1;
                        total = total.saturating_add(m.len());
                    }
                }
            }
        }
        ThumbnailCacheStats {
            file_count: count,
            total_bytes: total,
            max_bytes: THUMBNAIL_CACHE_MAX_BYTES,
            cache_dir: self.thumbnails_dir.to_string_lossy().to_string(),
        }
    }

    pub fn clear_thumbnail_cache(&self) -> AppResult<u64> {
        let mut freed = 0u64;
        if let Ok(entries) = fs::read_dir(&self.thumbnails_dir) {
            for e in entries.flatten() {
                if let Ok(m) = e.metadata() {
                    if m.is_file() && fs::remove_file(e.path()).is_ok() {
                        freed = freed.saturating_add(m.len());
                    }
                }
            }
        }
        self.logger.info(
            "civitai",
            format!("Cleared thumbnail cache ({} bytes freed).", freed),
        );
        Ok(freed)
    }
}

fn evict_thumbnail_cache_if_needed(dir: &Path, max_bytes: u64) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
    let mut total = 0u64;
    for e in entries.flatten() {
        if let Ok(m) = e.metadata() {
            if m.is_file() {
                let len = m.len();
                let mtime = m.modified().unwrap_or(UNIX_EPOCH);
                total = total.saturating_add(len);
                files.push((e.path(), len, mtime));
            }
        }
    }
    if total <= max_bytes {
        return;
    }
    files.sort_by_key(|f| f.2); // Evict oldest first
    let target = max_bytes * 85 / 100;
    for (path, len, _) in files {
        if total <= target {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
}

fn map_model_type_to_api(label: &str) -> &str {
    match label {
        "Checkpoint" => "Checkpoint",
        "LoRA" => "LORA",
        "LyCORIS" => "LoCon",
        "VAE" => "VAE",
        "Embedding" => "TextualInversion",
        "ControlNet" => "Controlnet",
        "Upscaler" => "Upscaler",
        other => other,
    }
}

fn map_base_model_to_api(label: &str) -> &str {
    match label {
        "SD 1.5" => "SD 1.5",
        "SDXL" => "SDXL 1.0",
        "Pony" => "Pony",
        "Illustrious" => "Illustrious",
        "FLUX" => "Flux.1 D",
        other => other,
    }
}

fn build_air_urn(base_model: &str, model_type: &str, model_id: i64, version_id: i64) -> String {
    let base_slug = match base_model.to_ascii_lowercase().as_str() {
        s if s.contains("flux") => "flux1",
        s if s.contains("pony") => "sdxl",
        s if s.contains("illustrious") => "sdxl",
        s if s.contains("sdxl") => "sdxl",
        s if s.contains("1.5") => "sd1",
        _ => "sd",
    };
    let type_slug = match model_type.to_ascii_lowercase().as_str() {
        "checkpoint" => "checkpoint",
        "lora" => "lora",
        "locon" | "lycoris" => "lycoris",
        "vae" => "vae",
        "textualinversion" | "embedding" => "embedding",
        "controlnet" => "controlnet",
        "upscaler" => "upscaler",
        _ => "model",
    };
    format!("urn:air:{base_slug}:{type_slug}:civitai:{model_id}@{version_id}")
}

fn parse_model_summary(v: &Value, source: CivitaiSource) -> Option<CivitaiModelSummary> {
    let id = v.get("id")?.as_i64()?;
    let name = v.get("name").and_then(|s| s.as_str()).unwrap_or("Untitled").to_string();
    let model_type = v.get("type").and_then(|s| s.as_str()).unwrap_or("Unknown").to_string();
    let creator_name = v
        .pointer("/creator/username")
        .and_then(|s| s.as_str())
        .unwrap_or("Unknown")
        .to_string();
    let nsfw = v.get("nsfw").and_then(|b| b.as_bool()).unwrap_or(false);
    let tags = v
        .get("tags")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .take(12)
                .collect()
        })
        .unwrap_or_default();

    let versions_arr = v.get("modelVersions").and_then(|a| a.as_array());
    let latest_version = versions_arr
        .and_then(|arr| arr.first())
        .and_then(|ver| parse_version(ver, id, &model_type));

    let mut base_models: Vec<String> = Vec::new();
    if let Some(arr) = versions_arr {
        for ver in arr {
            if let Some(bm) = ver.get("baseModel").and_then(|s| s.as_str()) {
                if !bm.is_empty() && !base_models.iter().any(|x| x == bm) {
                    base_models.push(bm.to_string());
                }
            }
        }
    }

    let thumbnail_url = latest_version
        .as_ref()
        .and_then(|lv| lv.images.first())
        .map(|img| img.url.clone());

    Some(CivitaiModelSummary {
        id,
        name,
        model_type,
        creator_name,
        nsfw,
        tags,
        base_models,
        download_count: v
            .pointer("/stats/downloadCount")
            .and_then(|n| n.as_i64())
            .unwrap_or(0),
        favorite_count: v
            .pointer("/stats/favoriteCount")
            .and_then(|n| n.as_i64())
            .unwrap_or(0),
        rating: v.pointer("/stats/rating").and_then(|n| n.as_f64()),
        latest_version,
        thumbnail_url,
        source_endpoint: source.label().to_string(),
    })
}

fn parse_model_detail(v: &Value, source: CivitaiSource) -> Option<CivitaiModelDetail> {
    let id = v.get("id")?.as_i64()?;
    let name = v.get("name").and_then(|s| s.as_str()).unwrap_or("Untitled").to_string();
    let model_type = v.get("type").and_then(|s| s.as_str()).unwrap_or("Unknown").to_string();
    let creator_name = v
        .pointer("/creator/username")
        .and_then(|s| s.as_str())
        .unwrap_or("Unknown")
        .to_string();
    let nsfw = v.get("nsfw").and_then(|b| b.as_bool()).unwrap_or(false);
    let raw_desc = v
        .get("description")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_string();
    let tags = v
        .get("tags")
        .and_then(|a| a.as_array())
        .map(|arr| arr.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();

    let allow_commercial_use = v.get("allowCommercialUse").and_then(|val| {
        if let Some(s) = val.as_str() {
            Some(s.to_string())
        } else if let Some(arr) = val.as_array() {
            let parts: Vec<&str> = arr.iter().filter_map(|x| x.as_str()).collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join(", "))
            }
        } else {
            None
        }
    });

    let versions = v
        .get("modelVersions")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|ver| parse_version(ver, id, &model_type))
                .collect()
        })
        .unwrap_or_default();

    Some(CivitaiModelDetail {
        id,
        name,
        model_type,
        creator_name,
        nsfw,
        description_html: strip_dangerous_html_blocks(&raw_desc),
        tags,
        allow_commercial_use,
        versions,
        source_endpoint: source.label().to_string(),
    })
}

fn parse_version(v: &Value, model_id: i64, model_type: &str) -> Option<CivitaiVersionSummary> {
    let id = v.get("id")?.as_i64()?;
    let name = v.get("name").and_then(|s| s.as_str()).unwrap_or("v1").to_string();
    let base_model = v
        .get("baseModel")
        .and_then(|s| s.as_str())
        .unwrap_or("Unknown")
        .to_string();
    let trained_words = v
        .get("trainedWords")
        .and_then(|a| a.as_array())
        .map(|arr| arr.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let download_url = v.get("downloadUrl").and_then(|s| s.as_str()).map(String::from);
    let description_html = v
        .get("description")
        .and_then(|s| s.as_str())
        .map(strip_dangerous_html_blocks);
    let created_at = v.get("createdAt").and_then(|s| s.as_str()).map(String::from);

    let files = v
        .get("files")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|f| {
                    let fid = f.get("id")?.as_i64()?;
                    let fname = f.get("name").and_then(|s| s.as_str()).unwrap_or("model").to_string();
                    let size_kb = f.get("sizeKB").and_then(|n| n.as_f64()).unwrap_or(0.0);
                    let format = f
                        .pointer("/metadata/format")
                        .and_then(|s| s.as_str())
                        .map(String::from);
                    let precision = f
                        .pointer("/metadata/fp")
                        .and_then(|s| s.as_str())
                        .map(String::from);
                    let sha256 = f
                        .pointer("/hashes/SHA256")
                        .and_then(|s| s.as_str())
                        .map(|s| s.to_ascii_lowercase());
                    let autov2 = f
                        .pointer("/hashes/AutoV2")
                        .and_then(|s| s.as_str())
                        .map(String::from);
                    let dl = f
                        .get("downloadUrl")
                        .and_then(|s| s.as_str())
                        .unwrap_or("")
                        .to_string();
                    let is_primary = f.get("primary").and_then(|b| b.as_bool()).unwrap_or(false);
                    let lower = fname.to_ascii_lowercase();
                    let is_pickle_risk = lower.ends_with(".ckpt")
                        || lower.ends_with(".pt")
                        || lower.ends_with(".pth")
                        || lower.ends_with(".bin")
                        || format
                            .as_deref()
                            .is_some_and(|fmt| fmt.eq_ignore_ascii_case("PickleTensor"));

                    Some(CivitaiFileSummary {
                        id: fid,
                        name: fname,
                        size_kb,
                        format,
                        precision,
                        sha256,
                        autov2,
                        download_url: dl,
                        is_primary,
                        is_pickle_risk,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let images = v
        .get("images")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|img| {
                    let url = img.get("url").and_then(|s| s.as_str())?.to_string();
                    // Skip video previews in image gallery
                    let lower = url.to_ascii_lowercase();
                    if lower.ends_with(".mp4") || lower.ends_with(".webm") {
                        return None;
                    }
                    let meta = img.get("meta");
                    let width = img.get("width").and_then(|n| n.as_u64()).map(|n| n as u32);
                    let height = img.get("height").and_then(|n| n.as_u64()).map(|n| n as u32);
                    Some(CivitaiImageMeta {
                        url,
                        nsfw_level: img.get("nsfwLevel").and_then(|n| n.as_i64()),
                        width,
                        height,
                        prompt: meta
                            .and_then(|m| m.get("prompt"))
                            .and_then(|s| s.as_str())
                            .map(String::from),
                        negative_prompt: meta
                            .and_then(|m| m.get("negativePrompt"))
                            .and_then(|s| s.as_str())
                            .map(String::from),
                        sampler: meta
                            .and_then(|m| m.get("sampler"))
                            .and_then(|s| s.as_str())
                            .map(String::from),
                        cfg_scale: meta
                            .and_then(|m| m.get("cfgScale"))
                            .and_then(|n| n.as_f64()),
                        steps: meta
                            .and_then(|m| m.get("steps"))
                            .and_then(|n| n.as_i64())
                            .map(|n| n as i32),
                        seed: meta.and_then(|m| m.get("seed")).and_then(|n| n.as_i64()),
                        clip_skip: meta
                            .and_then(|m| m.get("clipSkip"))
                            .and_then(|n| n.as_i64())
                            .map(|n| n as i32),
                    })
                })
                .take(16)
                .collect()
        })
        .unwrap_or_default();

    Some(CivitaiVersionSummary {
        id,
        model_id,
        name,
        base_model: base_model.clone(),
        air_urn: build_air_urn(&base_model, model_type, model_id, id),
        trained_words,
        download_url,
        files,
        images,
        description_html,
        created_at,
    })
}

/// Defense-in-depth server-side strip of script/style/iframe blocks before frontend DOMPurify.
pub fn strip_dangerous_html_blocks(html: &str) -> String {
    let mut out = html.to_string();
    for tag in ["script", "style", "iframe", "object", "embed"] {
        let open_needle = format!("<{tag}");
        let close_needle = format!("</{tag}>");
        loop {
            let lower = out.to_ascii_lowercase();
            let Some(start) = lower.find(&open_needle) else {
                break;
            };
            if let Some(rel_end) = lower[start..].find(&close_needle) {
                let end = start + rel_end + close_needle.len();
                out.replace_range(start..end, "");
            } else if let Some(rel_gt) = lower[start..].find('>') {
                out.replace_range(start..start + rel_gt + 1, "");
            } else {
                out.truncate(start);
                break;
            }
        }
    }
    out
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_air_urn_cleanly() {
        assert_eq!(
            build_air_urn("SDXL 1.0", "Checkpoint", 123, 456),
            "urn:air:sdxl:checkpoint:civitai:123@456"
        );
        assert_eq!(
            build_air_urn("SD 1.5", "LORA", 7, 89),
            "urn:air:sd1:lora:civitai:7@89"
        );
    }

    #[test]
    fn strips_dangerous_html_blocks() {
        let dirty = r#"<p>Hello</p><script>alert(1)</script><iframe src="https://evil"></iframe><b>world</b>"#;
        let clean = strip_dangerous_html_blocks(dirty);
        assert!(!clean.to_ascii_lowercase().contains("script"));
        assert!(!clean.to_ascii_lowercase().contains("iframe"));
        assert!(clean.contains("<p>Hello</p>"));
        assert!(clean.contains("<b>world</b>"));
    }
}
