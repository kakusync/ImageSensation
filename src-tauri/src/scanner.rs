use crate::db::Database;
use crate::error::AppResult;
use crate::logger::AppLogger;
use crate::safetensors::{compute_file_sha256, inspect_model_file};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use walkdir::WalkDir;

const AUTO_HASH_MAX_BYTES: u64 = 150 * 1024 * 1024; // Avoid stalling quick scans on 6.5 GB checkpoints

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub directories_scanned: usize,
    pub directories_unavailable: usize,
    pub models_indexed: usize,
    pub pickle_warnings: usize,
    pub marked_unavailable: usize,
    pub errors: Vec<String>,
}

fn is_supported_model_ext(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some("safetensors" | "sft" | "ckpt" | "pt" | "pth" | "bin")
    )
}

fn infer_category_from_relative_dir(root: &Path, file: &Path, configured: &str) -> String {
    if configured != "auto" && !configured.is_empty() {
        return configured.to_string();
    }
    if let Ok(rel) = file.strip_prefix(root) {
        let lowered = rel.to_string_lossy().to_ascii_lowercase();
        if lowered.contains("lora") {
            return "lora".to_string();
        }
        if lowered.contains("lycoris") {
            return "lycoris".to_string();
        }
        if lowered.contains("vae") {
            return "vae".to_string();
        }
        if lowered.contains("embedding") || lowered.contains("textual_inversion") {
            return "embedding".to_string();
        }
        if lowered.contains("controlnet") {
            return "controlnet".to_string();
        }
        if lowered.contains("esrgan") || lowered.contains("upscal") {
            return "upscaler".to_string();
        }
        if lowered.contains("stable-diffusion") || lowered.contains("checkpoint") {
            return "checkpoint".to_string();
        }
    }
    "auto".to_string()
}

/// Scans all registered model directories in place without copying or deleting files.
/// Disconnected external drives mark models Unavailable while keeping SQLite records intact.
pub fn scan_all_directories(db: &Database, logger: &AppLogger) -> AppResult<ScanReport> {
    let dirs = db.list_model_directories()?;
    let mut report = ScanReport {
        directories_scanned: 0,
        directories_unavailable: 0,
        models_indexed: 0,
        pickle_warnings: 0,
        marked_unavailable: 0,
        errors: Vec::new(),
    };

    for dir in dirs {
        let root_path = Path::new(&dir.path);
        if !root_path.exists() || !root_path.is_dir() {
            report.directories_unavailable += 1;
            let _ = db.set_directory_availability(&dir.id, false, None);
            logger.warn(
                "scanner",
                format!(
                    "Model directory unavailable (preserved SQLite records): {}",
                    dir.path
                ),
            );
            continue;
        }

        report.directories_scanned += 1;
        let mut seen_paths: HashSet<String> = HashSet::new();

        for entry in WalkDir::new(root_path).follow_links(false).into_iter() {
            let entry = match entry {
                Ok(e) => e,
                Err(err) => {
                    report.errors.push(err.to_string());
                    continue;
                }
            };
            if !entry.file_type().is_file() {
                continue;
            }
            let file_path = entry.path();
            if !is_supported_model_ext(file_path) {
                continue;
            }

            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(err) => {
                    report.errors.push(format!("{}: {err}", file_path.display()));
                    continue;
                }
            };

            let file_size = meta.len();
            let file_name = file_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown")
                .to_string();
            let stem_name = file_path
                .file_stem()
                .and_then(|n| n.to_str())
                .unwrap_or(&file_name)
                .to_string();
            let path_str = file_path.to_string_lossy().to_string();
            seen_paths.insert(path_str.clone());

            let category_hint = infer_category_from_relative_dir(root_path, file_path, &dir.category);
            let inspection = inspect_model_file(file_path, &category_hint);
            if inspection.is_pickle_warning {
                report.pickle_warnings += 1;
            }

            let sha256 = if file_size <= AUTO_HASH_MAX_BYTES && !inspection.is_pickle_warning {
                compute_file_sha256(file_path).ok()
            } else {
                None
            };

            if let Err(err) = db.upsert_local_model(
                &dir.id,
                &stem_name,
                &file_name,
                &path_str,
                &inspection.model_type,
                &inspection.architecture,
                &inspection.format,
                file_size as i64,
                sha256.as_deref(),
                inspection.is_pickle_warning,
                inspection.tensor_count,
                inspection.metadata_summary.as_deref(),
                &inspection.classification_reason,
            ) {
                report.errors.push(err.message);
            } else {
                report.models_indexed += 1;
            }
        }

        let now = Utc::now().to_rfc3339();
        let _ = db.set_directory_availability(&dir.id, true, Some(&now));
        if let Ok(marked) = db.mark_missing_files_unavailable(&dir.id, &seen_paths) {
            report.marked_unavailable += marked;
        }
    }

    logger.info(
        "scanner",
        format!(
            "Scan complete: {} dirs scanned, {} unavailable, {} models indexed, {} pickle warnings, {} missing marked unavailable",
            report.directories_scanned,
            report.directories_unavailable,
            report.models_indexed,
            report.pickle_warnings,
            report.marked_unavailable
        ),
    );

    Ok(report)
}
