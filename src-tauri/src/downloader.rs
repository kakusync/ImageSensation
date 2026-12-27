use crate::backend::forge::ForgeAdapter;
use crate::backend::GenerationBackend;
use crate::credentials;
use crate::db::{Database, DownloadRow};
use crate::dependencies::{analyze_checkpoint_dependencies, DependencyReport};
use crate::error::{AppError, AppResult};
use crate::logger::AppLogger;
use crate::paths::{model_type_subfolder, sanitize_filename};
use crate::safetensors::inspect_model_file;
use chrono::Utc;
use futures_util::StreamExt;
use reqwest::header::{ACCEPT_RANGES, AUTHORIZATION, CONTENT_LENGTH, RANGE};
use reqwest::{Client, StatusCode, Url};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sysinfo::Disks;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartDownloadRequest {
    pub source: String, // "civitai" | "civitai_red" | "verified_dependency"
    pub url: String,
    pub file_name: String,
    pub model_type: String,
    pub expected_sha256: Option<String>,
    pub expected_bytes: Option<u64>,
    pub models_root_dir: String,
    pub action_mode: String, // "prepare" | "use"
    pub display_name: String,
    pub base_model_hint: Option<String>,
    pub trained_words: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressSnapshot {
    pub id: String,
    pub file_name: String,
    pub display_name: String,
    pub model_type: String,
    pub target_path: String,
    pub state: String, // queued|connecting|downloading|paused|verifying|installing|resolving_dependencies|completed|failed|cancelled
    pub downloaded_bytes: u64,
    pub expected_bytes: Option<u64>,
    pub speed_bytes_per_sec: Option<f64>,
    pub eta_seconds: Option<f64>,
    pub supports_range: bool,
    pub action_mode: String,
    pub base_model_hint: Option<String>,
    pub trained_words: Vec<String>,
    pub installed_architecture: Option<String>,
    pub dependency_report: Option<DependencyReport>,
    pub error_message: Option<String>,
    pub updated_at: String,
}

struct JobControl {
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct DownloadManager {
    http: Client,
    db: Database,
    logger: AppLogger,
    active_snapshots: Arc<Mutex<HashMap<String, DownloadProgressSnapshot>>>,
    controls: Arc<Mutex<HashMap<String, JobControl>>>,
}

impl DownloadManager {
    pub fn new(db: Database, logger: AppLogger) -> Self {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(60 * 60))
            .user_agent("AetherStudio/0.2 (Windows Desktop Download Engine)")
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            http,
            db,
            logger,
            active_snapshots: Arc::new(Mutex::new(HashMap::new())),
            controls: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn list_downloads(&self) -> Vec<DownloadProgressSnapshot> {
        let mut out = Vec::new();
        if let Ok(g) = self.active_snapshots.lock() {
            out.extend(g.values().cloned());
        }
        // Include persisted historical rows not currently in memory
        if let Ok(rows) = self.db.list_downloads(50) {
            for r in rows {
                if !out.iter().any(|x| x.id == r.id) {
                    let fname = Path::new(&r.target_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("file")
                        .to_string();
                    out.push(DownloadProgressSnapshot {
                        id: r.id,
                        file_name: fname.clone(),
                        display_name: fname,
                        model_type: r.model_type,
                        target_path: r.target_path,
                        state: r.state,
                        downloaded_bytes: r.downloaded_bytes.max(0) as u64,
                        expected_bytes: r.expected_bytes.map(|b| b.max(0) as u64),
                        speed_bytes_per_sec: None,
                        eta_seconds: None,
                        supports_range: r.supports_range,
                        action_mode: "prepare".into(),
                        base_model_hint: None,
                        trained_words: Vec::new(),
                        installed_architecture: None,
                        dependency_report: None,
                        error_message: r.error_message,
                        updated_at: r.updated_at,
                    });
                }
            }
        }
        out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        out
    }

    pub fn pause(&self, id: &str) -> AppResult<()> {
        let snap = self
            .active_snapshots
            .lock()
            .ok()
            .and_then(|g| g.get(id).cloned())
            .ok_or_else(|| AppError::invalid_input("Download not found", "No active download matches this ID."))?;

        if !snap.supports_range {
            return Err(AppError::invalid_input(
                "Pause not supported by server",
                "This download server did not advertise HTTP Accept-Ranges: bytes, so Pause/Resume is disabled.",
            ));
        }

        if let Ok(g) = self.controls.lock() {
            if let Some(ctrl) = g.get(id) {
                ctrl.pause.store(true, Ordering::SeqCst);
            }
        }
        Ok(())
    }

    pub fn cancel(&self, id: &str) -> AppResult<()> {
        if let Ok(g) = self.controls.lock() {
            if let Some(ctrl) = g.get(id) {
                ctrl.cancel.store(true, Ordering::SeqCst);
            }
        }
        Ok(())
    }

    pub fn start_download(
        &self,
        req: StartDownloadRequest,
        backend: ForgeAdapter,
    ) -> AppResult<DownloadProgressSnapshot> {
        let parsed = Url::parse(req.url.trim()).map_err(|e| {
            AppError::invalid_input("Invalid download URL", format!("Could not parse URL: {e}"))
        })?;
        if parsed.scheme() != "https" {
            return Err(AppError::invalid_input(
                "Insecure download blocked",
                "Model downloads require HTTPS.",
            ));
        }

        let safe_name = sanitize_filename(&req.file_name);
        let sub = model_type_subfolder(&req.model_type);
        let target_dir = PathBuf::from(&req.models_root_dir).join(sub);
        fs::create_dir_all(&target_dir)
            .map_err(|e| AppError::io("Failed to create target model folder", e))?;

        let target_path = target_dir.join(&safe_name);
        let part_path = target_dir.join(format!("{safe_name}.part"));

        // Duplicate detection via SHA-256 or identical target file
        if let Some(sha) = req.expected_sha256.as_deref().filter(|s| !s.is_empty()) {
            if let Ok(Some(existing)) = self.db.find_model_by_sha256(sha) {
                return Err(AppError::new(
                    "DUPLICATE_MODEL",
                    "Model already installed",
                    format!(
                        "A matching SHA-256 file is already indexed in your Library: {}",
                        existing.file_path
                    ),
                    true,
                    vec!["Use the already-installed copy in Create or Library."],
                ));
            }
        }
        if target_path.exists() {
            return Err(AppError::new(
                "DUPLICATE_FILENAME",
                "File already exists in target folder",
                format!("'{}' already exists.", target_path.display()),
                true,
                vec!["Re-scan Library to verify it, or remove the existing file before downloading again."],
            ));
        }

        // Pre-download disk-space check (block BEFORE writing .part!)
        let needed_bytes = req.expected_bytes.unwrap_or(512 * 1024 * 1024);
        let buffer_bytes = 256 * 1024 * 1024; // 256 MiB safety buffer
        if let Some(avail) = available_space_bytes(&target_dir) {
            if avail < needed_bytes.saturating_add(buffer_bytes) {
                return Err(AppError::new(
                    "INSUFFICIENT_DISK_SPACE",
                    "Insufficient disk space",
                    format!(
                        "Download blocked before creating temp file. Required: ~{:.2} GB (with safety buffer), Available: {:.2} GB.",
                        (needed_bytes + buffer_bytes) as f64 / (1024.0 * 1024.0 * 1024.0),
                        avail as f64 / (1024.0 * 1024.0 * 1024.0)
                    ),
                    true,
                    vec![
                        "Free disk space or change your Models Root Directory in Settings > Directories.",
                    ],
                ));
            }
        }

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let existing_part_bytes = fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);

        let initial = DownloadProgressSnapshot {
            id: id.clone(),
            file_name: safe_name,
            display_name: req.display_name.clone(),
            model_type: req.model_type.clone(),
            target_path: target_path.to_string_lossy().to_string(),
            state: "queued".into(),
            downloaded_bytes: existing_part_bytes,
            expected_bytes: req.expected_bytes,
            speed_bytes_per_sec: None,
            eta_seconds: None,
            supports_range: false,
            action_mode: req.action_mode.clone(),
            base_model_hint: req.base_model_hint.clone(),
            trained_words: req.trained_words.clone(),
            installed_architecture: None,
            dependency_report: None,
            error_message: None,
            updated_at: now.clone(),
        };

        let _ = self.db.upsert_download(&DownloadRow {
            id: id.clone(),
            source_url: req.url.clone(),
            target_path: target_path.to_string_lossy().to_string(),
            temp_part_path: Some(part_path.to_string_lossy().to_string()),
            model_type: req.model_type.clone(),
            expected_sha256: req.expected_sha256.clone(),
            expected_bytes: req.expected_bytes.map(|b| b as i64),
            downloaded_bytes: existing_part_bytes as i64,
            state: "queued".into(),
            supports_range: false,
            error_message: None,
            created_at: now.clone(),
            updated_at: now,
        });

        let cancel = Arc::new(AtomicBool::new(false));
        let pause = Arc::new(AtomicBool::new(false));
        if let Ok(mut g) = self.active_snapshots.lock() {
            g.insert(id.clone(), initial.clone());
        }
        if let Ok(mut g) = self.controls.lock() {
            g.insert(
                id.clone(),
                JobControl {
                    cancel: cancel.clone(),
                    pause: pause.clone(),
                },
            );
        }

        let mgr = self.clone();
        let id_task = id.clone();
        tokio::spawn(async move {
            mgr.run_download_task(
                id_task,
                req,
                parsed,
                target_path,
                part_path,
                cancel,
                pause,
                backend,
            )
            .await;
        });

        Ok(initial)
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_download_task(
        self,
        id: String,
        req: StartDownloadRequest,
        url: Url,
        target_path: PathBuf,
        part_path: PathBuf,
        cancel: Arc<AtomicBool>,
        pause: Arc<AtomicBool>,
        backend: ForgeAdapter,
    ) {
        self.update_state(&id, "connecting", None, None, None, None);

        let token = match req.source.as_str() {
            "civitai" => credentials::read_token_internal("civitai_api_token").ok().flatten(),
            "civitai_red" => credentials::read_token_internal("civitai_red_api_token")
                .ok()
                .flatten()
                .or_else(|| credentials::read_token_internal("civitai_api_token").ok().flatten()),
            _ => None,
        };

        let existing_bytes = fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
        let mut builder = self.http.get(url);
        if let Some(tok) = &token {
            if !tok.trim().is_empty() {
                builder = builder.header(AUTHORIZATION, format!("Bearer {}", tok.trim()));
            }
        }
        if existing_bytes > 0 {
            builder = builder.header(RANGE, format!("bytes={existing_bytes}-"));
        }

        let resp = match builder.send().await {
            Ok(r) => r,
            Err(e) => {
                self.fail(&id, &req, &target_path, &part_path, format!("Connection failed: {e}"));
                return;
            }
        };

        let status = resp.status();
        if status == StatusCode::UNAUTHORIZED {
            self.fail(
                &id,
                &req,
                &target_path,
                &part_path,
                "HTTP 401 Unauthorized — update your API token in Settings > Security & Credentials.".into(),
            );
            return;
        }
        if !status.is_success() {
            self.fail(
                &id,
                &req,
                &target_path,
                &part_path,
                format!("Download server returned HTTP {status}."),
            );
            return;
        }

        let supports_range = status == StatusCode::PARTIAL_CONTENT
            || resp
                .headers()
                .get(ACCEPT_RANGES)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.to_ascii_lowercase().contains("bytes"));

        let resumed = status == StatusCode::PARTIAL_CONTENT && existing_bytes > 0;
        let mut downloaded = if resumed { existing_bytes } else { 0 };
        let content_len = resp
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        let expected_total = if resumed {
            content_len.map(|c| c + existing_bytes).or(req.expected_bytes)
        } else {
            content_len.or(req.expected_bytes)
        };

        if let Ok(mut g) = self.active_snapshots.lock() {
            if let Some(s) = g.get_mut(&id) {
                s.supports_range = supports_range;
                s.expected_bytes = expected_total;
                s.downloaded_bytes = downloaded;
                s.state = "downloading".into();
                s.updated_at = Utc::now().to_rfc3339();
            }
        }

        let file_res = if resumed {
            OpenOptions::new().create(true).append(true).open(&part_path)
        } else {
            OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&part_path)
        };
        let mut file = match file_res {
            Ok(f) => f,
            Err(e) => {
                self.fail(&id, &req, &target_path, &part_path, format!("Cannot write .part file: {e}"));
                return;
            }
        };

        let mut stream = resp.bytes_stream();
        let started = Instant::now();
        let mut bytes_this_run = 0u64;
        let mut last_ui_tick = Instant::now();

        while let Some(chunk_res) = stream.next().await {
            if cancel.load(Ordering::SeqCst) {
                drop(file);
                if !supports_range {
                    let _ = fs::remove_file(&part_path);
                }
                self.finish_status(&id, "cancelled", downloaded, supports_range, None);
                self.logger.info("download", format!("Cancelled download: {}", req.file_name));
                return;
            }
            if pause.load(Ordering::SeqCst) && supports_range {
                drop(file);
                self.finish_status(&id, "paused", downloaded, true, None);
                self.logger.info("download", format!("Paused download at {downloaded} bytes: {}", req.file_name));
                return;
            }

            let chunk = match chunk_res {
                Ok(c) => c,
                Err(e) => {
                    drop(file);
                    // Preserve .part if resumable
                    if !supports_range {
                        let _ = fs::remove_file(&part_path);
                    }
                    self.fail(
                        &id,
                        &req,
                        &target_path,
                        &part_path,
                        format!("Stream interrupted: {e}"),
                    );
                    return;
                }
            };

            if let Err(e) = file.write_all(&chunk) {
                drop(file);
                self.fail(&id, &req, &target_path, &part_path, format!("Disk write error: {e}"));
                return;
            }

            let n = chunk.len() as u64;
            downloaded = downloaded.saturating_add(n);
            bytes_this_run = bytes_this_run.saturating_add(n);

            if last_ui_tick.elapsed() >= Duration::from_millis(250) {
                let elapsed = started.elapsed().as_secs_f64().max(0.05);
                let speed = bytes_this_run as f64 / elapsed;
                let eta = expected_total.and_then(|tot| {
                    if speed > 1.0 && tot > downloaded {
                        Some((tot - downloaded) as f64 / speed)
                    } else {
                        None
                    }
                });
                self.update_state(
                    &id,
                    "downloading",
                    Some(downloaded),
                    Some(speed),
                    eta,
                    None,
                );
                last_ui_tick = Instant::now();
            }
        }

        let _ = file.flush();
        drop(file);

        // State: Verifying (streaming SHA-256)
        self.update_state(&id, "verifying", Some(downloaded), None, None, None);
        let computed_sha = match compute_sha256_async(&part_path).await {
            Ok(h) => h,
            Err(e) => {
                self.fail(&id, &req, &target_path, &part_path, format!("SHA-256 verify failed: {e}"));
                return;
            }
        };

        if let Some(expected) = req.expected_sha256.as_deref().filter(|s| !s.is_empty()) {
            if !computed_sha.eq_ignore_ascii_case(expected.trim()) {
                // Quarantine / delete hash-mismatched file; NEVER register in Library!
                let _ = fs::remove_file(&part_path);
                self.fail(
                    &id,
                    &req,
                    &target_path,
                    &part_path,
                    format!(
                        "SHA-256 mismatch! Expected {}, got {}. Temp file removed and NOT registered.",
                        expected.trim().to_ascii_lowercase(),
                        computed_sha
                    ),
                );
                return;
            }
        }

        // State: Installing (move .part -> final path, index in SQLite, refresh Forge)
        self.update_state(&id, "installing", Some(downloaded), None, None, None);
        if let Err(e) = fs::rename(&part_path, &target_path) {
            self.fail(&id, &req, &target_path, &part_path, format!("Failed moving file into Library: {e}"));
            return;
        }

        let inspection = inspect_model_file(&target_path, &req.model_type);
        let models_root = PathBuf::from(&req.models_root_dir);
        let dir_rec = self
            .db
            .add_model_directory(
                &models_root.to_string_lossy(),
                "Aether Models Pool",
                "auto",
            )
            .ok();

        let stem = target_path
            .file_stem()
            .and_then(|n| n.to_str())
            .unwrap_or(&req.display_name)
            .to_string();
        let arch = if inspection.architecture != "Unknown" {
            inspection.architecture.clone()
        } else {
            req.base_model_hint.clone().unwrap_or_else(|| "Unknown".into())
        };

        if let Some(d) = dir_rec {
            let _ = self.db.upsert_local_model(
                &d.id,
                &stem,
                &target_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("model"),
                &target_path.to_string_lossy(),
                &inspection.model_type,
                &arch,
                &inspection.format,
                downloaded as i64,
                Some(&computed_sha),
                inspection.is_pickle_warning,
                inspection.tensor_count,
                inspection.metadata_summary.as_deref(),
                &inspection.classification_reason,
            );
        }

        // Best-effort backend model refresh (non-fatal if Forge offline)
        let _ = backend.refresh_models().await;

        // State: Resolving Dependencies (analyze header & shared pool; NEVER auto-download large weights!)
        self.update_state(&id, "resolving_dependencies", Some(downloaded), None, None, None);
        let dep_report = if inspection.model_type == "checkpoint" {
            analyze_checkpoint_dependencies(
                &self.db,
                &models_root,
                &stem,
                &arch,
                Some(&target_path),
            )
            .ok()
        } else {
            None
        };

        let now = Utc::now().to_rfc3339();
        if let Ok(mut g) = self.active_snapshots.lock() {
            if let Some(s) = g.get_mut(&id) {
                s.state = "completed".into();
                s.downloaded_bytes = downloaded;
                s.speed_bytes_per_sec = None;
                s.eta_seconds = Some(0.0);
                s.installed_architecture = Some(arch);
                s.dependency_report = dep_report;
                s.updated_at = now.clone();
            }
        }
        let _ = self.db.upsert_download(&DownloadRow {
            id: id.clone(),
            source_url: req.url,
            target_path: target_path.to_string_lossy().to_string(),
            temp_part_path: None,
            model_type: req.model_type,
            expected_sha256: req.expected_sha256,
            expected_bytes: expected_total.map(|b| b as i64),
            downloaded_bytes: downloaded as i64,
            state: "completed".into(),
            supports_range,
            error_message: None,
            created_at: now.clone(),
            updated_at: now,
        });
        if let Ok(mut g) = self.controls.lock() {
            g.remove(&id);
        }
        self.logger.info(
            "download",
            format!("Completed & verified {} (sha256={}).", req.file_name, &computed_sha[..12]),
        );
    }

    fn update_state(
        &self,
        id: &str,
        state: &str,
        downloaded: Option<u64>,
        speed: Option<f64>,
        eta: Option<f64>,
        err: Option<String>,
    ) {
        if let Ok(mut g) = self.active_snapshots.lock() {
            if let Some(s) = g.get_mut(id) {
                s.state = state.into();
                if let Some(d) = downloaded {
                    s.downloaded_bytes = d;
                }
                s.speed_bytes_per_sec = speed;
                s.eta_seconds = eta;
                if err.is_some() {
                    s.error_message = err;
                }
                s.updated_at = Utc::now().to_rfc3339();
            }
        }
    }

    fn finish_status(
        &self,
        id: &str,
        state: &str,
        downloaded: u64,
        supports_range: bool,
        err: Option<String>,
    ) {
        let now = Utc::now().to_rfc3339();
        let target_path = {
            let mut g = match self.active_snapshots.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if let Some(s) = g.get_mut(id) {
                s.state = state.into();
                s.downloaded_bytes = downloaded;
                s.speed_bytes_per_sec = None;
                s.eta_seconds = None;
                s.supports_range = supports_range;
                s.error_message = err.clone();
                s.updated_at = now.clone();
                Some(s.clone())
            } else {
                None
            }
        };
        if let Some(s) = target_path {
            let _ = self.db.upsert_download(&DownloadRow {
                id: s.id,
                source_url: String::new(),
                target_path: s.target_path,
                temp_part_path: None,
                model_type: s.model_type,
                expected_sha256: None,
                expected_bytes: s.expected_bytes.map(|b| b as i64),
                downloaded_bytes: downloaded as i64,
                state: state.into(),
                supports_range,
                error_message: err,
                created_at: now.clone(),
                updated_at: now,
            });
        }
        if let Ok(mut g) = self.controls.lock() {
            g.remove(id);
        }
    }

    fn fail(
        &self,
        id: &str,
        req: &StartDownloadRequest,
        _target: &Path,
        _part: &Path,
        msg: String,
    ) {
        self.logger
            .error("download", format!("Download failed ({}): {msg}", req.file_name));
        self.finish_status(id, "failed", 0, false, Some(msg));
    }
}

async fn compute_sha256_async(path: &Path) -> Result<String, std::io::Error> {
    let mut file = tokio::fs::File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 4 * 1024 * 1024];
    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn available_space_bytes(target: &Path) -> Option<u64> {
    let disks = Disks::new_with_refreshed_list();
    let best = disks
        .iter()
        .filter(|d| target.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())?;
    Some(best.available_space())
}
