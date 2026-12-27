use crate::error::{AppError, AppResult};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

const MAX_MEMORY_LOGS: usize = 1000;
const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;
const MAX_ROTATED_FILES: usize = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub timestamp: String,
    pub level: String,
    pub source: String,
    pub message: String,
}

#[derive(Clone)]
pub struct AppLogger {
    inner: Arc<Mutex<LoggerInner>>,
}

struct LoggerInner {
    log_path: PathBuf,
    entries: VecDeque<LogEntry>,
    username: Option<String>,
}

impl AppLogger {
    pub fn new(logs_dir: &Path) -> AppResult<Self> {
        fs::create_dir_all(logs_dir)
            .map_err(|e| AppError::io("Failed to create logs directory", e))?;
        let log_path = logs_dir.join("aether-studio.log");
        let username = std::env::var("USERNAME")
            .ok()
            .filter(|u| u.len() >= 2);

        Ok(Self {
            inner: Arc::new(Mutex::new(LoggerInner {
                log_path,
                entries: VecDeque::with_capacity(MAX_MEMORY_LOGS),
                username,
            })),
        })
    }

    pub fn redact(&self, input: &str) -> String {
        let username = self
            .inner
            .lock()
            .ok()
            .and_then(|g| g.username.clone());
        redact_sensitive(input, username.as_deref())
    }

    pub fn log(&self, level: &str, source: &str, message: impl AsRef<str>) {
        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        let sanitized = redact_sensitive(message.as_ref(), guard.username.as_deref());
        let entry = LogEntry {
            timestamp: Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            level: level.to_uppercase(),
            source: source.to_string(),
            message: sanitized,
        };

        let line = format!(
            "[{}] [{}] [{}] {}\n",
            entry.timestamp, entry.level, entry.source, entry.message
        );

        if guard.entries.len() >= MAX_MEMORY_LOGS {
            guard.entries.pop_front();
        }
        guard.entries.push_back(entry);

        if let Ok(meta) = fs::metadata(&guard.log_path) {
            if meta.len() >= MAX_LOG_BYTES {
                rotate_logs(&guard.log_path);
            }
        }

        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&guard.log_path)
        {
            let _ = file.write_all(line.as_bytes());
        }
    }

    pub fn info(&self, source: &str, message: impl AsRef<str>) {
        self.log("INFO", source, message);
    }

    pub fn warn(&self, source: &str, message: impl AsRef<str>) {
        self.log("WARN", source, message);
    }

    pub fn error(&self, source: &str, message: impl AsRef<str>) {
        self.log("ERROR", source, message);
    }

    pub fn recent(&self, limit: usize) -> Vec<LogEntry> {
        let Ok(guard) = self.inner.lock() else {
            return Vec::new();
        };
        let count = limit.min(guard.entries.len());
        guard
            .entries
            .iter()
            .skip(guard.entries.len() - count)
            .cloned()
            .collect()
    }

    pub fn export_bundle(
        &self,
        destination_zip: &Path,
        diagnostics_json: &str,
        hardware_json: &str,
        settings_summary_json: &str,
    ) -> AppResult<String> {
        let file = fs::File::create(destination_zip)
            .map_err(|e| AppError::io("Failed to create diagnostic bundle file", e))?;
        let mut zip = ZipWriter::new(file);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

        let logs_text = {
            let guard = self.inner.lock().map_err(|_| {
                AppError::invalid_input("Logger unavailable", "Failed to acquire log buffer lock.")
            })?;
            guard
                .entries
                .iter()
                .map(|e| format!("[{}] [{}] [{}] {}", e.timestamp, e.level, e.source, e.message))
                .collect::<Vec<_>>()
                .join("\n")
        };

        for (name, content) in [
            ("logs_recent_redacted.txt", logs_text.as_str()),
            ("backend_diagnostics.json", diagnostics_json),
            ("hardware_snapshot.json", hardware_json),
            ("settings_redacted.json", settings_summary_json),
        ] {
            zip.start_file(name, opts)
                .map_err(|e| AppError::invalid_input("Zip error", e.to_string()))?;
            let safe = self.redact(content);
            zip.write_all(safe.as_bytes())
                .map_err(|e| AppError::io("Failed writing diagnostic bundle entry", e))?;
        }

        zip.finish()
            .map_err(|e| AppError::invalid_input("Zip finalize error", e.to_string()))?;

        Ok(destination_zip.to_string_lossy().to_string())
    }
}

fn rotate_logs(base_path: &Path) {
    for idx in (1..=MAX_ROTATED_FILES).rev() {
        let src = if idx == 1 {
            base_path.to_path_buf()
        } else {
            base_path.with_extension(format!("log.{}", idx - 1))
        };
        let dst = base_path.with_extension(format!("log.{idx}"));
        if src.exists() {
            let _ = fs::rename(&src, &dst);
        }
    }
}

/// Redacts bearer tokens, API key query/header values, and Windows usernames from logs.
pub fn redact_sensitive(input: &str, username: Option<&str>) -> String {
    let mut out = input.to_string();

    // Redact Bearer tokens
    if let Some(pos) = out.to_ascii_lowercase().find("bearer ") {
        let start = pos + 7;
        let end = out[start..]
            .find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ',')
            .map(|i| start + i)
            .unwrap_or(out.len());
        if end > start {
            out.replace_range(start..end, "[REDACTED_TOKEN]");
        }
    }

    // Redact key=value patterns for token / api_key / authorization
    for key in ["token=", "api_key=", "apikey=", "authorization="] {
        let lower = out.to_ascii_lowercase();
        if let Some(pos) = lower.find(key) {
            let start = pos + key.len();
            let end = out[start..]
                .find(|c: char| c == '&' || c.is_whitespace() || c == '"' || c == '\'')
                .map(|i| start + i)
                .unwrap_or(out.len());
            if end > start {
                out.replace_range(start..end, "[REDACTED]");
            }
        }
    }

    // Redact Windows user profile path segment
    if let Some(user) = username {
        if !user.is_empty() && !user.eq_ignore_ascii_case("user") {
            let needle_bs = format!("\\Users\\{user}\\");
            let needle_fs = format!("/Users/{user}/");
            out = replace_case_insensitive(&out, &needle_bs, "\\Users\\[REDACTED_USER]\\");
            out = replace_case_insensitive(&out, &needle_fs, "/Users/[REDACTED_USER]/");
        }
    }

    out
}

fn replace_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    let lower_hay = haystack.to_ascii_lowercase();
    let lower_needle = needle.to_ascii_lowercase();
    let mut result = String::with_capacity(haystack.len());
    let mut idx = 0;
    while let Some(found) = lower_hay[idx..].find(&lower_needle) {
        let abs = idx + found;
        result.push_str(&haystack[idx..abs]);
        result.push_str(replacement);
        idx = abs + needle.len();
    }
    result.push_str(&haystack[idx..]);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_tokens_and_usernames() {
        let raw = r#"Authorization: Bearer secret123456 C:\Users\JaneDoe\AppData\Local\AetherStudio"#;
        let red = redact_sensitive(raw, Some("JaneDoe"));
        assert!(!red.contains("secret123456"));
        assert!(!red.contains("JaneDoe"));
        assert!(red.contains("[REDACTED_TOKEN]"));
        assert!(red.contains("[REDACTED_USER]"));
    }
}
