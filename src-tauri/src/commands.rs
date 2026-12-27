use crate::backend::forge::ForgeAdapter;
use crate::backend::{
    BackendCapabilities, BackendDiagnostics, BackendHealth, BackendLoraItem, BackendMemoryUsage,
    BackendModelItem, BackendVaeItem, ForgeConnectConfig, GenerationBackend, GenerationProgress,
    Txt2ImgRequest,
};
use crate::credentials::{self, CredentialStatus};
use crate::db::{AppSettings, Database, GenerationRecord, LocalModelRecord, ModelDirectory};
use crate::error::{AppError, AppResult};
use crate::hardware::{execution_profiles, ExecutionProfileSpec, HardwareMonitor, HardwareSnapshot};
use crate::logger::{AppLogger, LogEntry};
use crate::paths::{ensure_within_dir, validate_loopback_url, AppPaths};
use crate::pnginfo::{export_png_copy, format_a1111_parameters, write_png_with_metadata};
use crate::safetensors::compute_file_sha256;
use crate::scanner::{scan_all_directories, ScanReport};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

pub struct AppState {
    pub paths: AppPaths,
    pub db: Database,
    pub logger: AppLogger,
    pub hardware: HardwareMonitor,
    pub backend: ForgeAdapter,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapInfo {
    pub app_version: String,
    pub data_dir: String,
    pub db_path: String,
    pub schema_version: i32,
    pub settings: AppSettings,
    pub hardware: HardwareSnapshot,
    pub profiles: Vec<ExecutionProfileSpec>,
    pub model_count: i64,
    pub civitai_token_status: CredentialStatus,
    pub civitai_red_token_status: CredentialStatus,
    pub lawful_use_notice: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateBatchResult {
    pub generations: Vec<GenerationRecord>,
    pub cancelled: bool,
    pub completed_count: usize,
    pub requested_count: usize,
}

#[tauri::command]
pub fn get_bootstrap_info(state: State<'_, AppState>) -> AppResult<BootstrapInfo> {
    let settings = state.db.load_settings(
        &state.paths.default_models_dir.to_string_lossy(),
        &state.paths.default_outputs_dir.to_string_lossy(),
    )?;
    let hardware = state.hardware.snapshot(Some(Path::new(&settings.outputs_dir)));
    let schema_version = state.db.schema_version()?;
    let model_count = state.db.model_count()?;
    let civitai_token_status = credentials::get_token_status("civitai_api_token")?;
    let civitai_red_token_status = credentials::get_token_status("civitai_red_api_token")?;

    Ok(BootstrapInfo {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        data_dir: state.paths.root.to_string_lossy().to_string(),
        db_path: state.paths.db_path.to_string_lossy().to_string(),
        schema_version,
        settings,
        hardware,
        profiles: execution_profiles(),
        model_count,
        civitai_token_status,
        civitai_red_token_status,
        lawful_use_notice: "Users are responsible for lawful local use and complying with applicable model licenses.".to_string(),
    })
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> AppResult<AppSettings> {
    let mut next = settings;
    next.forge_url = validate_loopback_url(&next.forge_url)?;

    if !next.outputs_dir.trim().is_empty() {
        let out_path = PathBuf::from(&next.outputs_dir);
        std::fs::create_dir_all(&out_path)
            .map_err(|e| AppError::io("Failed to create outputs directory", e))?;
        let _ = app.asset_protocol_scope().allow_directory(&out_path, true);
    }

    state.db.save_settings(&next)?;
    state.logger.info("settings", "Saved application settings.");
    Ok(next)
}

#[tauri::command]
pub fn get_hardware_snapshot(state: State<'_, AppState>) -> AppResult<HardwareSnapshot> {
    let settings = state.db.load_settings(
        &state.paths.default_models_dir.to_string_lossy(),
        &state.paths.default_outputs_dir.to_string_lossy(),
    )?;
    Ok(state.hardware.snapshot(Some(Path::new(&settings.outputs_dir))))
}

#[tauri::command]
pub fn list_execution_profiles() -> Vec<ExecutionProfileSpec> {
    execution_profiles()
}

#[tauri::command]
pub fn get_credential_status(key: String) -> AppResult<CredentialStatus> {
    credentials::get_token_status(&key)
}

#[tauri::command]
pub fn set_credential(
    state: State<'_, AppState>,
    key: String,
    value: String,
) -> AppResult<CredentialStatus> {
    let status = credentials::set_token(&key, &value)?;
    state.logger.info(
        "security",
        format!("Updated credential slot '{key}' in {}.", status.backend),
    );
    Ok(status)
}

#[tauri::command]
pub fn delete_credential(state: State<'_, AppState>, key: String) -> AppResult<CredentialStatus> {
    let status = credentials::delete_token(&key)?;
    state.logger.info(
        "security",
        format!("Cleared credential slot '{key}' from OS Credential Manager."),
    );
    Ok(status)
}

#[tauri::command]
pub fn create_database_backup(state: State<'_, AppState>) -> AppResult<String> {
    let path = state.db.create_backup(&state.paths.backups_dir)?;
    state
        .logger
        .info("database", format!("Created SQLite backup: {path}"));
    Ok(path)
}

#[tauri::command]
pub async fn backend_connect(
    state: State<'_, AppState>,
    config: Option<ForgeConnectConfig>,
) -> AppResult<BackendHealth> {
    let settings = state.db.load_settings(
        &state.paths.default_models_dir.to_string_lossy(),
        &state.paths.default_outputs_dir.to_string_lossy(),
    )?;
    let cfg = config.unwrap_or(ForgeConnectConfig {
        url: settings.forge_url,
        managed_launch_enabled: settings.managed_launch_enabled,
        forge_dir: settings.forge_dir,
        forge_python_path: settings.forge_python_path,
        forge_script_path: settings.forge_script_path,
        forge_extra_args: settings.forge_extra_args,
        execution_profile: settings.execution_profile,
    });
    state.backend.connect(&cfg).await
}

#[tauri::command]
pub async fn backend_disconnect(state: State<'_, AppState>) -> AppResult<()> {
    state.backend.disconnect().await
}

#[tauri::command]
pub async fn backend_health_check(state: State<'_, AppState>) -> AppResult<BackendHealth> {
    state.backend.health_check().await
}

#[tauri::command]
pub async fn backend_get_capabilities(state: State<'_, AppState>) -> AppResult<BackendCapabilities> {
    state.backend.get_capabilities().await
}

#[tauri::command]
pub async fn backend_list_models(state: State<'_, AppState>) -> AppResult<Vec<BackendModelItem>> {
    state.backend.list_models().await
}

#[tauri::command]
pub async fn backend_list_loras(state: State<'_, AppState>) -> AppResult<Vec<BackendLoraItem>> {
    state.backend.list_loras().await
}

#[tauri::command]
pub async fn backend_list_vaes(state: State<'_, AppState>) -> AppResult<Vec<BackendVaeItem>> {
    state.backend.list_vaes().await
}

#[tauri::command]
pub async fn backend_refresh_models(state: State<'_, AppState>) -> AppResult<()> {
    state.backend.refresh_models().await
}

#[tauri::command]
pub async fn backend_load_model(
    state: State<'_, AppState>,
    checkpoint_title: String,
) -> AppResult<()> {
    state.backend.load_model(&checkpoint_title).await
}

#[tauri::command]
pub async fn backend_unload_model(state: State<'_, AppState>) -> AppResult<String> {
    state.backend.unload_model().await
}

#[tauri::command]
pub async fn backend_get_progress(state: State<'_, AppState>) -> AppResult<GenerationProgress> {
    state.backend.get_progress().await
}

#[tauri::command]
pub async fn backend_cancel(state: State<'_, AppState>) -> AppResult<()> {
    state.backend.cancel().await
}

#[tauri::command]
pub async fn backend_get_memory_usage(state: State<'_, AppState>) -> AppResult<BackendMemoryUsage> {
    state.backend.get_memory_usage().await
}

#[tauri::command]
pub async fn backend_get_diagnostics(state: State<'_, AppState>) -> AppResult<BackendDiagnostics> {
    state.backend.get_diagnostics().await
}

#[tauri::command]
pub async fn generate_txt2img(
    state: State<'_, AppState>,
    request: Txt2ImgRequest,
    architecture: String,
) -> AppResult<GenerateBatchResult> {
    if state.backend.is_generating() {
        return Err(AppError::invalid_input(
            "Generation already running",
            "Wait for the current image generation to finish or cancel it before starting another.",
        ));
    }

    let settings = state.db.load_settings(
        &state.paths.default_models_dir.to_string_lossy(),
        &state.paths.default_outputs_dir.to_string_lossy(),
    )?;
    let outputs_dir = PathBuf::from(&settings.outputs_dir);
    let requested = request.batch_count.clamp(1, 16) as u32;
    let health = state.backend.health_check().await?;
    if !health.connected {
        return Err(AppError::backend_offline(
            &settings.forge_url,
            health.status_message,
        ));
    }

    state.backend.clear_cancel();
    let mut results = Vec::new();
    let mut cancelled = false;

    for idx in 0..requested {
        if state.backend.cancel_requested() {
            cancelled = true;
            break;
        }
        state.backend.set_batch_state(idx, requested);

        let mut iter_req = request.clone();
        if iter_req.seed >= 0 && idx > 0 {
            iter_req.seed = iter_req.seed.saturating_add(idx as i64);
        }

        let raw = match state.backend.generate(&iter_req).await {
            Ok(r) => r,
            Err(err) => {
                if state.backend.cancel_requested() {
                    cancelled = true;
                    break;
                }
                return Err(err);
            }
        };

        let ckpt_display = iter_req
            .checkpoint_title
            .clone()
            .or(health.active_checkpoint.clone())
            .unwrap_or_else(|| "Unknown".to_string());

        let pnginfo = format_a1111_parameters(
            &iter_req.prompt,
            &iter_req.negative_prompt,
            iter_req.steps,
            &iter_req.sampler,
            &iter_req.scheduler,
            iter_req.cfg_scale,
            raw.seed,
            iter_req.width,
            iter_req.height,
            raw.model_hash.as_deref(),
            &ckpt_display,
            iter_req.vae_name.as_deref(),
            iter_req.clip_skip,
            Some(&health.flavor),
        );

        let gen_id = Uuid::new_v4().to_string();
        let image_id = Uuid::new_v4().to_string();
        let created_at = Utc::now().to_rfc3339();

        let sidecar_json = if settings.save_json_sidecar {
            Some(
                serde_json::to_string_pretty(&serde_json::json!({
                    "id": gen_id,
                    "createdAt": created_at,
                    "prompt": iter_req.prompt,
                    "negativePrompt": iter_req.negative_prompt,
                    "checkpoint": ckpt_display,
                    "checkpointHash": raw.model_hash,
                    "architecture": architecture,
                    "vae": iter_req.vae_name,
                    "sampler": iter_req.sampler,
                    "scheduler": iter_req.scheduler,
                    "steps": iter_req.steps,
                    "cfgScale": iter_req.cfg_scale,
                    "seed": raw.seed,
                    "width": iter_req.width,
                    "height": iter_req.height,
                    "clipSkip": iter_req.clip_skip,
                    "executionProfile": settings.execution_profile,
                    "backendFlavor": health.flavor,
                    "generationTimeMs": raw.elapsed_ms,
                    "forgeInfo": raw.info_json,
                }))
                .unwrap_or_default(),
            )
        } else {
            None
        };

        let saved = write_png_with_metadata(
            &raw.png_bytes,
            &outputs_dir,
            raw.seed,
            &pnginfo,
            sidecar_json.as_deref(),
        )?;

        let rec = GenerationRecord {
            id: gen_id,
            created_at,
            prompt: iter_req.prompt,
            negative_prompt: iter_req.negative_prompt,
            checkpoint_name: ckpt_display,
            checkpoint_hash: raw.model_hash,
            architecture: architecture.clone(),
            vae_name: iter_req.vae_name,
            sampler: iter_req.sampler,
            scheduler: iter_req.scheduler,
            steps: iter_req.steps,
            cfg_scale: iter_req.cfg_scale,
            seed: raw.seed,
            width: saved.width as i32,
            height: saved.height as i32,
            clip_skip: iter_req.clip_skip,
            batch_index: idx as i32,
            batch_count: requested as i32,
            execution_profile: settings.execution_profile.clone(),
            backend_name: "forge".to_string(),
            backend_version: Some(health.flavor.clone()),
            generation_time_ms: raw.elapsed_ms,
            image_id,
            file_path: saved.file_path.to_string_lossy().to_string(),
            file_name: saved.file_name,
            pnginfo_text: pnginfo,
            file_exists: true,
        };

        let sidecar_str = saved
            .sidecar_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string());
        state.db.record_generation(
            &rec,
            saved.file_size_bytes as i64,
            Some(&saved.sha256),
            sidecar_str.as_deref(),
        )?;

        results.push(rec);
    }

    state.backend.set_batch_state(0, 1);
    state.logger.info(
        "generate",
        format!(
            "txt2img batch finished: {}/{requested} saved (cancelled={cancelled}).",
            results.len()
        ),
    );

    Ok(GenerateBatchResult {
        completed_count: results.len(),
        requested_count: requested as usize,
        cancelled,
        generations: results,
    })
}

#[tauri::command]
pub fn list_model_directories(state: State<'_, AppState>) -> AppResult<Vec<ModelDirectory>> {
    state.db.list_model_directories()
}

#[tauri::command]
pub fn add_model_directory(
    state: State<'_, AppState>,
    path: String,
    label: Option<String>,
    category: Option<String>,
) -> AppResult<ModelDirectory> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(AppError::invalid_input(
            "Empty folder path",
            "Select a valid local folder path to index.",
        ));
    }
    let p = Path::new(trimmed);
    if !p.exists() || !p.is_dir() {
        return Err(AppError::invalid_input(
            "Folder not found",
            format!("'{trimmed}' does not exist or is not a directory."),
        ));
    }
    let dir_label = label
        .filter(|s| !s.trim().is_empty())
        .or_else(|| p.file_name().and_then(|n| n.to_str()).map(String::from))
        .unwrap_or_else(|| trimmed.to_string());
    let cat = category.unwrap_or_else(|| "auto".to_string());
    let added = state.db.add_model_directory(trimmed, &dir_label, &cat)?;
    state
        .logger
        .info("library", format!("Added in-place model directory: {trimmed}"));
    Ok(added)
}

#[tauri::command]
pub fn remove_model_directory(state: State<'_, AppState>, directory_id: String) -> AppResult<()> {
    state.db.remove_model_directory(&directory_id)?;
    state
        .logger
        .info("library", "Removed model directory registration (files on disk untouched).");
    Ok(())
}

#[tauri::command]
pub async fn scan_model_directories(state: State<'_, AppState>) -> AppResult<ScanReport> {
    let db = state.db.clone();
    let logger = state.logger.clone();
    tokio::task::spawn_blocking(move || scan_all_directories(&db, &logger))
        .await
        .map_err(|e| AppError::invalid_input("Scanner task failed", e.to_string()))?
}

#[tauri::command]
pub fn list_local_models(state: State<'_, AppState>) -> AppResult<Vec<LocalModelRecord>> {
    state.db.list_local_models()
}

#[tauri::command]
pub async fn compute_model_sha256(
    state: State<'_, AppState>,
    model_id: String,
) -> AppResult<String> {
    let file_path = state
        .db
        .get_local_model_path(&model_id)?
        .ok_or_else(|| AppError::invalid_input("Model not found", "No indexed file found for this model ID."))?;
    let path_buf = PathBuf::from(&file_path);
    if !path_buf.exists() {
        return Err(AppError::new(
            "MODEL_UNAVAILABLE",
            "Model file unavailable",
            format!("File is missing or its external drive is disconnected: {file_path}"),
            true,
            vec!["Reconnect the external drive and re-scan the library."],
        ));
    }

    let hash = tokio::task::spawn_blocking(move || compute_file_sha256(&path_buf))
        .await
        .map_err(|e| AppError::invalid_input("Hashing task failed", e.to_string()))??;
    state.db.update_model_sha256(&model_id, &hash)?;
    Ok(hash)
}

#[tauri::command]
pub fn list_generations(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> AppResult<Vec<GenerationRecord>> {
    state.db.list_generations(limit.unwrap_or(100).clamp(1, 500))
}

#[tauri::command]
pub fn delete_generation(
    state: State<'_, AppState>,
    generation_id: String,
    delete_file: bool,
) -> AppResult<()> {
    let maybe_path = state.db.delete_generation(&generation_id)?;
    if delete_file {
        if let Some(p) = maybe_path {
            let settings = state.db.load_settings(
                &state.paths.default_models_dir.to_string_lossy(),
                &state.paths.default_outputs_dir.to_string_lossy(),
            )?;
            let target = PathBuf::from(&p);
            if target.exists() {
                if let Ok(canon) = ensure_within_dir(Path::new(&settings.outputs_dir), &target) {
                    let _ = std::fs::remove_file(&canon);
                    let sidecar = canon.with_extension("json");
                    if sidecar.exists() {
                        let _ = std::fs::remove_file(sidecar);
                    }
                }
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub fn export_generation_copy(
    state: State<'_, AppState>,
    image_id: String,
    destination_path: String,
    strip_metadata: bool,
) -> AppResult<String> {
    let settings = state.db.load_settings(
        &state.paths.default_models_dir.to_string_lossy(),
        &state.paths.default_outputs_dir.to_string_lossy(),
    )?;
    let source = state
        .db
        .get_image_path(&image_id)?
        .ok_or_else(|| AppError::invalid_input("Image not found", "Output record was not found."))?;
    let canon_src = ensure_within_dir(Path::new(&settings.outputs_dir), Path::new(&source))?;
    let dst = PathBuf::from(&destination_path);
    export_png_copy(&canon_src, &dst, strip_metadata)?;
    state.logger.info(
        "gallery",
        format!("Exported copy (strip_metadata={strip_metadata}) to {}", dst.display()),
    );
    Ok(dst.to_string_lossy().to_string())
}

#[tauri::command]
pub fn open_in_explorer(state: State<'_, AppState>, target_path: String) -> AppResult<()> {
    let p = Path::new(&target_path);
    if !p.exists() {
        return Err(AppError::invalid_input(
            "Path not found",
            format!("Cannot open missing path: {target_path}"),
        ));
    }

    // Only permit opening files/folders that live inside app root, outputs_dir, or registered model dirs
    let settings = state.db.load_settings(
        &state.paths.default_models_dir.to_string_lossy(),
        &state.paths.default_outputs_dir.to_string_lossy(),
    )?;
    let mut allowed_roots = vec![
        state.paths.root.clone(),
        PathBuf::from(&settings.outputs_dir),
        PathBuf::from(&settings.models_root_dir),
    ];
    if let Ok(dirs) = state.db.list_model_directories() {
        for d in dirs {
            allowed_roots.push(PathBuf::from(d.path));
        }
    }

    let allowed = allowed_roots
        .iter()
        .any(|root| root.exists() && ensure_within_dir(root, p).is_ok());

    if !allowed {
        return Err(AppError::invalid_input(
            "Access denied",
            "Path is outside configured Aether Studio data, output, or model directories.",
        ));
    }

    #[cfg(windows)]
    {
        let mut cmd = std::process::Command::new("explorer");
        if p.is_file() {
            cmd.arg("/select,").arg(p);
        } else {
            cmd.arg(p);
        }
        cmd.spawn()
            .map_err(|e| AppError::io("Failed to launch File Explorer", e))?;
    }
    Ok(())
}

#[tauri::command]
pub fn get_logs(state: State<'_, AppState>, limit: Option<usize>) -> Vec<LogEntry> {
    state.logger.recent(limit.unwrap_or(250).clamp(1, 1000))
}

#[tauri::command]
pub async fn export_diagnostic_bundle(
    state: State<'_, AppState>,
    destination_zip: Option<String>,
) -> AppResult<String> {
    let settings = state.db.load_settings(
        &state.paths.default_models_dir.to_string_lossy(),
        &state.paths.default_outputs_dir.to_string_lossy(),
    )?;
    let diag = state.backend.get_diagnostics().await?;
    let hw = state.hardware.snapshot(Some(Path::new(&settings.outputs_dir)));
    let target = destination_zip
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            state.paths.logs_dir.join(format!(
                "aether-diagnostics-{}.zip",
                Utc::now().format("%Y%m%d_%H%M%S")
            ))
        });

    let diag_json = serde_json::to_string_pretty(&diag).unwrap_or_default();
    let hw_json = serde_json::to_string_pretty(&hw).unwrap_or_default();
    let settings_json = serde_json::to_string_pretty(&serde_json::json!({
        "forgeUrl": settings.forge_url,
        "managedLaunchEnabled": settings.managed_launch_enabled,
        "executionProfile": settings.execution_profile,
        "saveJsonSidecar": settings.save_json_sidecar,
        "stripMetadataOnExport": settings.strip_metadata_on_export,
        "schemaVersion": state.db.schema_version().unwrap_or(0),
        "tokensIncluded": false
    }))
    .unwrap_or_default();

    let saved = state
        .logger
        .export_bundle(&target, &diag_json, &hw_json, &settings_json)?;
    state
        .logger
        .info("diagnostics", format!("Exported diagnostic bundle to {saved}"));
    Ok(saved)
}
