pub mod forge;

use crate::error::AppResult;
use crate::logger::LogEntry;
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackendHealth {
    pub connected: bool,
    pub mode: String, // "attached" | "managed" | "disconnected"
    pub url: String,
    pub flavor: String, // "Forge" | "Forge Neo" | "A1111-compatible" | "Unknown"
    pub version: Option<String>,
    pub active_checkpoint: Option<String>,
    pub active_vae: Option<String>,
    pub managed_pid: Option<u32>,
    pub latency_ms: Option<u64>,
    pub status_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackendCapabilities {
    pub detected_flavor: String,
    pub supports_txt2img: bool,
    pub supports_img2img: bool,
    pub supports_unload_checkpoint: bool,
    pub supports_reload_checkpoint: bool,
    pub supports_server_kill: bool,
    pub supports_schedulers_api: bool,
    pub supports_memory_api: bool,
    pub supports_controlnet: bool,
    pub supports_adetailer: bool,
    pub supports_restore_faces: bool,
    pub samplers: Vec<String>,
    pub schedulers: Vec<String>,
    pub active_cmd_flags: Vec<String>,
}

impl Default for BackendCapabilities {
    fn default() -> Self {
        Self {
            detected_flavor: "Unknown".into(),
            supports_txt2img: false,
            supports_img2img: false,
            supports_unload_checkpoint: false,
            supports_reload_checkpoint: false,
            supports_server_kill: false,
            supports_schedulers_api: false,
            supports_memory_api: false,
            supports_controlnet: false,
            supports_adetailer: false,
            supports_restore_faces: false,
            samplers: Vec::new(),
            schedulers: Vec::new(),
            active_cmd_flags: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackendModelItem {
    pub title: String,
    pub model_name: String,
    pub hash: Option<String>,
    pub sha256: Option<String>,
    pub filename: Option<String>,
    pub architecture_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackendLoraItem {
    pub name: String,
    pub alias: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackendVaeItem {
    pub model_name: String,
    pub filename: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Txt2ImgRequest {
    pub prompt: String,
    pub negative_prompt: String,
    pub checkpoint_title: Option<String>,
    pub vae_name: Option<String>,
    pub sampler: String,
    pub scheduler: String,
    pub steps: i32,
    pub cfg_scale: f64,
    pub seed: i64,
    pub width: i32,
    pub height: i32,
    pub clip_skip: Option<i32>,
    pub batch_count: i32,
    pub restore_faces: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawGeneratedImage {
    pub png_bytes: Vec<u8>,
    pub seed: i64,
    pub info_json: Option<String>,
    pub model_hash: Option<String>,
    pub elapsed_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerationProgress {
    pub active: bool,
    pub progress: f64, // 0.0 ..= 1.0
    pub eta_seconds: Option<f64>,
    pub sampling_step: Option<u32>,
    pub sampling_steps: Option<u32>,
    pub job_name: Option<String>,
    pub iterations_per_sec: Option<f64>,
    pub current_image_base64: Option<String>,
    pub batch_index: u32,
    pub batch_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackendMemoryUsage {
    pub vram_used_mib: Option<u64>,
    pub vram_total_mib: Option<u64>,
    pub vram_free_mib: Option<u64>,
    pub ram_used_mib: Option<u64>,
    pub ram_total_mib: Option<u64>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackendDiagnostics {
    pub url: String,
    pub mode: String,
    pub health: BackendHealth,
    pub capabilities: BackendCapabilities,
    pub manual_launch_hint: String,
    pub recent_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgeConnectConfig {
    pub url: String,
    pub managed_launch_enabled: bool,
    pub forge_dir: String,
    pub forge_python_path: String,
    pub forge_script_path: String,
    pub forge_extra_args: String,
    pub execution_profile: String,
}

/// Unified generation backend adapter contract required by Directive 04.1.
#[allow(dead_code)]
pub trait GenerationBackend: Send + Sync {
    fn connect<'a>(&'a self, config: &'a ForgeConnectConfig) -> BoxFuture<'a, AppResult<BackendHealth>>;
    fn disconnect(&self) -> BoxFuture<'_, AppResult<()>>;
    fn health_check(&self) -> BoxFuture<'_, AppResult<BackendHealth>>;
    fn get_capabilities(&self) -> BoxFuture<'_, AppResult<BackendCapabilities>>;
    fn list_models(&self) -> BoxFuture<'_, AppResult<Vec<BackendModelItem>>>;
    fn list_loras(&self) -> BoxFuture<'_, AppResult<Vec<BackendLoraItem>>>;
    fn list_vaes(&self) -> BoxFuture<'_, AppResult<Vec<BackendVaeItem>>>;
    fn refresh_models(&self) -> BoxFuture<'_, AppResult<()>>;
    fn load_model<'a>(&'a self, checkpoint_title: &'a str) -> BoxFuture<'a, AppResult<()>>;
    fn unload_model(&self) -> BoxFuture<'_, AppResult<String>>;
    fn generate<'a>(&'a self, req: &'a Txt2ImgRequest) -> BoxFuture<'a, AppResult<RawGeneratedImage>>;
    fn get_progress(&self) -> BoxFuture<'_, AppResult<GenerationProgress>>;
    fn cancel(&self) -> BoxFuture<'_, AppResult<()>>;
    fn get_memory_usage(&self) -> BoxFuture<'_, AppResult<BackendMemoryUsage>>;
    fn get_logs(&self, limit: usize) -> Vec<LogEntry>;
    fn get_diagnostics(&self) -> BoxFuture<'_, AppResult<BackendDiagnostics>>;
}
