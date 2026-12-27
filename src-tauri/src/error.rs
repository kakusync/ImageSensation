use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: String,
    pub title: String,
    pub message: String,
    pub work_preserved: bool,
    pub recovery_actions: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
}

impl AppError {
    pub fn new(
        code: impl Into<String>,
        title: impl Into<String>,
        message: impl Into<String>,
        work_preserved: bool,
        recovery_actions: Vec<impl Into<String>>,
    ) -> Self {
        Self {
            code: code.into(),
            title: title.into(),
            message: message.into(),
            work_preserved,
            recovery_actions: recovery_actions.into_iter().map(Into::into).collect(),
            details: None,
        }
    }

    pub fn with_details(mut self, details: impl Into<String>) -> Self {
        self.details = Some(details.into());
        self
    }

    pub fn backend_offline(url: &str, details: impl Into<String>) -> Self {
        Self::new(
            "BACKEND_OFFLINE",
            "Generation backend offline",
            format!(
                "Could not connect to a running Forge / Forge Neo API server at {url}."
            ),
            true,
            vec![
                "Start WebUI Forge or Forge Neo with --api --nowebui on 127.0.0.1.",
                "Or enable Managed Launch in Settings > Backend and verify your Forge paths.",
                "Click Reconnect once the local server finishes starting.",
            ],
        )
        .with_details(details)
    }

    pub fn gpu_oom(details: impl Into<String>) -> Self {
        Self::new(
            "GPU_OOM",
            "GPU out of memory",
            "Generation ran out of VRAM on the active GPU. Active prompts, seed, checkpoint, and settings were preserved unchanged.",
            true,
            vec![
                "Click Unload Model / Free VRAM in the telemetry bar and retry.",
                "Switch to the Low VRAM execution profile or enable VAE Tiling / Slicing in Forge.",
                "Close other GPU-heavy desktop apps (browsers with hardware acceleration, games) to free DWM VRAM headroom.",
            ],
        )
        .with_details(details)
    }

    pub fn io(context: &str, err: std::io::Error) -> Self {
        Self::new(
            "IO_ERROR",
            "Local filesystem error",
            format!("{context}: {err}"),
            true,
            vec![
                "Verify the folder exists, is connected, and is writable by your Windows account.",
                "Check Diagnostics logs if the problem persists.",
            ],
        )
    }

    pub fn db(context: &str, err: rusqlite::Error) -> Self {
        Self::new(
            "DATABASE_ERROR",
            "Local database error",
            format!("{context}: {err}"),
            true,
            vec![
                "Ensure sufficient disk space is available in the Aether Studio data directory.",
                "Try creating or restoring a database backup from Settings > Storage.",
            ],
        )
    }

    pub fn invalid_input(title: &str, message: impl Into<String>) -> Self {
        Self::new(
            "INVALID_INPUT",
            title,
            message,
            true,
            vec!["Review the highlighted field and try again."],
        )
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}: {}", self.code, self.title, self.message)
    }
}

impl std::error::Error for AppError {}

pub type AppResult<T> = Result<T, AppError>;
