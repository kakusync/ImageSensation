use crate::error::{AppError, AppResult};
use std::fs;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root: PathBuf,
    pub db_path: PathBuf,
    pub default_models_dir: PathBuf,
    pub default_outputs_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub thumbnails_dir: PathBuf,
}

impl AppPaths {
    pub fn initialize(root: PathBuf) -> AppResult<Self> {
        let paths = Self {
            db_path: root.join("aether_studio.sqlite"),
            default_models_dir: root.join("models"),
            default_outputs_dir: root.join("outputs"),
            backups_dir: root.join("backups"),
            logs_dir: root.join("logs"),
            thumbnails_dir: root.join("cache").join("thumbnails"),
            root,
        };

        for dir in [
            &paths.root,
            &paths.default_models_dir,
            &paths.default_outputs_dir,
            &paths.backups_dir,
            &paths.logs_dir,
            &paths.thumbnails_dir,
        ] {
            fs::create_dir_all(dir)
                .map_err(|e| AppError::io("Failed to create application directory", e))?;
        }

        // Standard shared model & dependency pool subfolders (empty; never auto-downloads weights)
        for sub in [
            "checkpoints",
            "loras",
            "lycoris",
            "vae",
            "text_encoders",
            "embeddings",
            "controlnet",
            "upscalers",
        ] {
            fs::create_dir_all(paths.default_models_dir.join(sub))
                .map_err(|e| AppError::io("Failed to create model subfolder", e))?;
        }

        Ok(paths)
    }
}

/// Maps a model type string into its canonical shared subfolder under `models_root_dir`.
pub fn model_type_subfolder(model_type: &str) -> &'static str {
    match model_type.trim().to_ascii_lowercase().as_str() {
        "checkpoint" | "checkpoints" => "checkpoints",
        "lora" | "loras" => "loras",
        "lycoris" | "locon" => "lycoris",
        "vae" => "vae",
        "text_encoder" | "text_encoders" | "clip" | "t5" => "text_encoders",
        "embedding" | "embeddings" | "textualinversion" => "embeddings",
        "controlnet" => "controlnet",
        "upscaler" | "upscalers" => "upscalers",
        _ => "checkpoints",
    }
}

/// Sanitizes a single filename component to prevent path traversal and invalid Windows chars.
pub fn sanitize_filename(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("output");

    let cleaned: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();

    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "output".to_string()
    } else {
        trimmed.chars().take(180).collect()
    }
}

/// Validates that a child path resolves inside an allowed base directory.
pub fn ensure_within_dir(base: &Path, candidate: &Path) -> AppResult<PathBuf> {
    let base_canon = base
        .canonicalize()
        .map_err(|e| AppError::io("Failed to canonicalize base directory", e))?;

    // Reject explicit parent traversal components up front
    for comp in candidate.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(AppError::invalid_input(
                "Invalid path",
                "Path traversal ('..') is not permitted.",
            ));
        }
    }

    let candidate_canon = candidate
        .canonicalize()
        .map_err(|e| AppError::io("Failed to canonicalize target path", e))?;

    if !candidate_canon.starts_with(&base_canon) {
        return Err(AppError::invalid_input(
            "Access denied",
            "Requested file path is outside the allowed directory scope.",
        ));
    }

    Ok(candidate_canon)
}

/// Validates that a configured backend URL binds strictly to loopback (127.0.0.1 / localhost).
pub fn validate_loopback_url(raw_url: &str) -> AppResult<String> {
    let trimmed = raw_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(AppError::invalid_input(
            "Invalid backend URL",
            "Backend URL cannot be empty. Use http://127.0.0.1:7860.",
        ));
    }

    let parsed = reqwest::Url::parse(trimmed).map_err(|e| {
        AppError::invalid_input("Invalid backend URL", format!("Could not parse URL: {e}"))
    })?;

    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err(AppError::invalid_input(
            "Unsupported URL scheme",
            "Backend URL must use http:// or https:// on 127.0.0.1.",
        ));
    }

    match parsed.host_str() {
        Some("127.0.0.1") | Some("localhost") | Some("[::1]") | Some("::1") => Ok(trimmed.to_string()),
        Some(other) => Err(AppError::invalid_input(
            "Non-loopback URL blocked",
            format!(
                "For local privacy, Aether Studio only connects to 127.0.0.1 / localhost (got '{other}'). Remote LAN access is disabled in Milestone 1."
            ),
        )),
        None => Err(AppError::invalid_input(
            "Invalid backend URL",
            "Backend URL must specify a loopback host such as 127.0.0.1.",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_filenames() {
        assert_eq!(sanitize_filename("../evil:name?.png"), "evil_name_.png");
        assert_eq!(sanitize_filename(".."), "output");
        assert_eq!(sanitize_filename("valid_001.png"), "valid_001.png");
    }

    #[test]
    fn enforces_loopback_urls() {
        assert!(validate_loopback_url("http://127.0.0.1:7860/").is_ok());
        assert!(validate_loopback_url("http://localhost:7860").is_ok());
        assert!(validate_loopback_url("http://192.168.1.5:7860").is_err());
        assert!(validate_loopback_url("https://example.com").is_err());
        assert!(validate_loopback_url("file:///C:/test").is_err());
    }
}
