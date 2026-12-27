use crate::error::{AppError, AppResult};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[cfg(test)]
pub const CURRENT_SCHEMA_VERSION: i32 = 1;

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub onboarding_completed: bool,
    pub forge_url: String,
    pub managed_launch_enabled: bool,
    pub forge_dir: String,
    pub forge_python_path: String,
    pub forge_script_path: String,
    pub forge_extra_args: String,
    pub execution_profile: String,
    pub models_root_dir: String,
    pub outputs_dir: String,
    pub save_json_sidecar: bool,
    pub strip_metadata_on_export: bool,
    pub sidebar_collapsed: bool,
    pub privacy_blur_default: bool,
}

impl AppSettings {
    pub fn default_with_paths(models_root_dir: String, outputs_dir: String) -> Self {
        Self {
            onboarding_completed: false,
            forge_url: "http://127.0.0.1:7860".to_string(),
            managed_launch_enabled: false,
            forge_dir: String::new(),
            forge_python_path: String::new(),
            forge_script_path: String::new(),
            forge_extra_args: String::new(),
            execution_profile: "balanced_8gb".to_string(),
            models_root_dir,
            outputs_dir,
            save_json_sidecar: false,
            strip_metadata_on_export: false,
            sidebar_collapsed: false,
            privacy_blur_default: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDirectory {
    pub id: String,
    pub path: String,
    pub label: String,
    pub category: String,
    pub in_place: bool,
    pub is_available: bool,
    pub last_scanned_at: Option<String>,
    pub model_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalModelRecord {
    pub id: String,
    pub directory_id: Option<String>,
    pub name: String,
    pub file_name: String,
    pub file_path: String,
    pub model_type: String,
    pub architecture: String,
    pub format: String,
    pub file_size_bytes: i64,
    pub sha256: Option<String>,
    pub is_pickle_warning: bool,
    pub is_available: bool,
    pub tensor_count: Option<i64>,
    pub metadata_summary: Option<String>,
    pub classification_reason: String,
    pub last_seen_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerationRecord {
    pub id: String,
    pub created_at: String,
    pub prompt: String,
    pub negative_prompt: String,
    pub checkpoint_name: String,
    pub checkpoint_hash: Option<String>,
    pub architecture: String,
    pub vae_name: Option<String>,
    pub sampler: String,
    pub scheduler: String,
    pub steps: i32,
    pub cfg_scale: f64,
    pub seed: i64,
    pub width: i32,
    pub height: i32,
    pub clip_skip: Option<i32>,
    pub batch_index: i32,
    pub batch_count: i32,
    pub execution_profile: String,
    pub backend_name: String,
    pub backend_version: Option<String>,
    pub generation_time_ms: i64,
    pub image_id: String,
    pub file_path: String,
    pub file_name: String,
    pub pnginfo_text: String,
    pub file_exists: bool,
}

impl Database {
    pub fn open(db_path: &Path) -> AppResult<Self> {
        let conn = Connection::open(db_path)
            .map_err(|e| AppError::db("Failed to open SQLite database", e))?;

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(|e| AppError::db("Failed to configure SQLite pragmas", e))?;

        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.run_migrations()?;
        Ok(db)
    }

    pub fn schema_version(&self) -> AppResult<i32> {
        let conn = self.lock()?;
        let v: Option<i32> = conn
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |r| r.get(0))
            .optional()
            .map_err(|e| AppError::db("Failed to read schema version", e))?
            .flatten();
        Ok(v.unwrap_or(0))
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, Connection>> {
        self.conn.lock().map_err(|_| {
            AppError::new(
                "DATABASE_LOCK_ERROR",
                "Database temporarily locked",
                "Could not acquire SQLite connection lock.",
                true,
                vec!["Retry the operation."],
            )
        })
    }

    fn run_migrations(&self) -> AppResult<()> {
        let mut conn = self.lock()?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                applied_at TEXT NOT NULL
            );",
        )
        .map_err(|e| AppError::db("Failed to initialize schema_migrations table", e))?;

        let applied: i32 = conn
            .query_row("SELECT COALESCE(MAX(version), 0) FROM schema_migrations", [], |r| {
                r.get(0)
            })
            .map_err(|e| AppError::db("Failed to check migration state", e))?;

        if applied < 1 {
            let tx = conn
                .transaction()
                .map_err(|e| AppError::db("Failed to start migration v1 transaction", e))?;

            // Complete relational schema aligned with Directive 03.1 (zero image binaries stored in SQLite)
            tx.execute_batch(
                "
                CREATE TABLE IF NOT EXISTS settings (
                    key TEXT PRIMARY KEY,
                    value_json TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS model_directories (
                    id TEXT PRIMARY KEY,
                    path TEXT NOT NULL UNIQUE,
                    label TEXT NOT NULL,
                    category TEXT NOT NULL DEFAULT 'auto',
                    in_place INTEGER NOT NULL DEFAULT 1,
                    is_available INTEGER NOT NULL DEFAULT 1,
                    last_scanned_at TEXT
                );

                CREATE TABLE IF NOT EXISTS models (
                    id TEXT PRIMARY KEY,
                    directory_id TEXT REFERENCES model_directories(id) ON DELETE SET NULL,
                    name TEXT NOT NULL,
                    source TEXT NOT NULL DEFAULT 'local',
                    model_type TEXT NOT NULL DEFAULT 'unknown',
                    architecture TEXT NOT NULL DEFAULT 'Unknown',
                    external_civitai_id INTEGER,
                    description_sanitized TEXT,
                    is_available INTEGER NOT NULL DEFAULT 1,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS model_versions (
                    id TEXT PRIMARY KEY,
                    model_id TEXT NOT NULL REFERENCES models(id) ON DELETE CASCADE,
                    version_name TEXT NOT NULL,
                    external_version_id INTEGER,
                    air_urn TEXT,
                    base_model TEXT,
                    trained_words_json TEXT,
                    recommended_params_json TEXT,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS model_files (
                    id TEXT PRIMARY KEY,
                    model_id TEXT NOT NULL REFERENCES models(id) ON DELETE CASCADE,
                    model_version_id TEXT REFERENCES model_versions(id) ON DELETE SET NULL,
                    file_name TEXT NOT NULL,
                    file_path TEXT NOT NULL UNIQUE,
                    format TEXT NOT NULL,
                    file_size_bytes INTEGER NOT NULL,
                    sha256 TEXT,
                    is_pickle_warning INTEGER NOT NULL DEFAULT 0,
                    is_available INTEGER NOT NULL DEFAULT 1,
                    tensor_count INTEGER,
                    metadata_summary TEXT,
                    classification_reason TEXT NOT NULL,
                    last_seen_at TEXT NOT NULL
                );

                CREATE INDEX IF NOT EXISTS idx_model_files_sha256 ON model_files(sha256);
                CREATE INDEX IF NOT EXISTS idx_models_type_arch ON models(model_type, architecture);

                CREATE TABLE IF NOT EXISTS dependencies (
                    id TEXT PRIMARY KEY,
                    parent_model_id TEXT NOT NULL REFERENCES models(id) ON DELETE CASCADE,
                    dependency_model_id TEXT REFERENCES models(id) ON DELETE SET NULL,
                    dependency_name TEXT NOT NULL,
                    dependency_type TEXT NOT NULL,
                    status TEXT NOT NULL DEFAULT 'unknown',
                    expected_size_bytes INTEGER,
                    verified_source_url TEXT,
                    notes TEXT
                );

                CREATE TABLE IF NOT EXISTS generations (
                    id TEXT PRIMARY KEY,
                    created_at TEXT NOT NULL,
                    prompt TEXT NOT NULL,
                    negative_prompt TEXT NOT NULL DEFAULT '',
                    checkpoint_name TEXT NOT NULL,
                    checkpoint_hash TEXT,
                    architecture TEXT NOT NULL DEFAULT 'Unknown',
                    vae_name TEXT,
                    sampler TEXT NOT NULL,
                    scheduler TEXT NOT NULL,
                    steps INTEGER NOT NULL,
                    cfg_scale REAL NOT NULL,
                    seed INTEGER NOT NULL,
                    width INTEGER NOT NULL,
                    height INTEGER NOT NULL,
                    clip_skip INTEGER,
                    batch_index INTEGER NOT NULL DEFAULT 0,
                    batch_count INTEGER NOT NULL DEFAULT 1,
                    execution_profile TEXT NOT NULL,
                    backend_name TEXT NOT NULL,
                    backend_version TEXT,
                    generation_time_ms INTEGER NOT NULL
                );

                CREATE TABLE IF NOT EXISTS generation_resources (
                    id TEXT PRIMARY KEY,
                    generation_id TEXT NOT NULL REFERENCES generations(id) ON DELETE CASCADE,
                    model_id TEXT REFERENCES models(id) ON DELETE SET NULL,
                    resource_name TEXT NOT NULL,
                    resource_type TEXT NOT NULL,
                    resource_hash TEXT,
                    weight REAL
                );

                CREATE TABLE IF NOT EXISTS images (
                    id TEXT PRIMARY KEY,
                    generation_id TEXT REFERENCES generations(id) ON DELETE SET NULL,
                    file_path TEXT NOT NULL UNIQUE,
                    file_name TEXT NOT NULL,
                    width INTEGER NOT NULL,
                    height INTEGER NOT NULL,
                    file_size_bytes INTEGER NOT NULL,
                    sha256 TEXT,
                    pnginfo_text TEXT NOT NULL DEFAULT '',
                    sidecar_path TEXT,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS downloads (
                    id TEXT PRIMARY KEY,
                    source_url TEXT NOT NULL,
                    target_path TEXT NOT NULL,
                    temp_part_path TEXT,
                    model_type TEXT NOT NULL,
                    expected_sha256 TEXT,
                    expected_bytes INTEGER,
                    downloaded_bytes INTEGER NOT NULL DEFAULT 0,
                    state TEXT NOT NULL,
                    supports_range INTEGER NOT NULL DEFAULT 0,
                    error_message TEXT,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS queue_jobs (
                    id TEXT PRIMARY KEY,
                    snapshot_json TEXT NOT NULL,
                    checkpoint_name TEXT NOT NULL,
                    status TEXT NOT NULL,
                    priority INTEGER NOT NULL DEFAULT 0,
                    error_message TEXT,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS presets (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    architecture TEXT,
                    params_json TEXT NOT NULL,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS collections (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL UNIQUE,
                    description TEXT,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS tags (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL UNIQUE
                );

                CREATE TABLE IF NOT EXISTS favorites (
                    id TEXT PRIMARY KEY,
                    entity_type TEXT NOT NULL,
                    entity_id TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    UNIQUE(entity_type, entity_id)
                );
                ",
            )
            .map_err(|e| AppError::db("Failed to apply schema migration v1", e))?;

            tx.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                params![1, "initial_aether_studio_schema", Utc::now().to_rfc3339()],
            )
            .map_err(|e| AppError::db("Failed to record schema migration v1", e))?;

            tx.commit()
                .map_err(|e| AppError::db("Failed to commit migration v1", e))?;
        }

        Ok(())
    }

    pub fn load_settings(
        &self,
        default_models_dir: &str,
        default_outputs_dir: &str,
    ) -> AppResult<AppSettings> {
        let conn = self.lock()?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'app_settings'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| AppError::db("Failed to read app settings", e))?;

        match raw {
            Some(json) => {
                let mut parsed: AppSettings = serde_json::from_str(&json).unwrap_or_else(|_| {
                    AppSettings::default_with_paths(
                        default_models_dir.to_string(),
                        default_outputs_dir.to_string(),
                    )
                });
                if parsed.models_root_dir.is_empty() {
                    parsed.models_root_dir = default_models_dir.to_string();
                }
                if parsed.outputs_dir.is_empty() {
                    parsed.outputs_dir = default_outputs_dir.to_string();
                }
                Ok(parsed)
            }
            None => Ok(AppSettings::default_with_paths(
                default_models_dir.to_string(),
                default_outputs_dir.to_string(),
            )),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> AppResult<()> {
        let json = serde_json::to_string(settings).map_err(|e| {
            AppError::invalid_input("Settings serialization failed", e.to_string())
        })?;
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO settings (key, value_json, updated_at)
             VALUES ('app_settings', ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
            params![json, Utc::now().to_rfc3339()],
        )
        .map_err(|e| AppError::db("Failed to save app settings", e))?;
        Ok(())
    }

    pub fn create_backup(&self, backups_dir: &Path) -> AppResult<String> {
        std::fs::create_dir_all(backups_dir)
            .map_err(|e| AppError::io("Failed to create backups directory", e))?;
        let stamp = Utc::now().format("%Y%m%d_%H%M%S");
        let target = backups_dir.join(format!("aether_studio_backup_{stamp}.sqlite"));
        let target_str = target.to_string_lossy().replace('\'', "''");
        let conn = self.lock()?;
        conn.execute_batch(&format!("VACUUM INTO '{target_str}';"))
            .map_err(|e| AppError::db("Failed to create SQLite backup", e))?;
        Ok(target.to_string_lossy().to_string())
    }

    pub fn list_model_directories(&self) -> AppResult<Vec<ModelDirectory>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT d.id, d.path, d.label, d.category, d.in_place, d.is_available, d.last_scanned_at,
                        (SELECT COUNT(*) FROM models m WHERE m.directory_id = d.id) AS model_count
                 FROM model_directories d
                 ORDER BY d.label COLLATE NOCASE ASC",
            )
            .map_err(|e| AppError::db("Failed to prepare directories query", e))?;

        let rows = stmt
            .query_map([], |r| {
                Ok(ModelDirectory {
                    id: r.get(0)?,
                    path: r.get(1)?,
                    label: r.get(2)?,
                    category: r.get(3)?,
                    in_place: r.get::<_, i32>(4)? != 0,
                    is_available: r.get::<_, i32>(5)? != 0,
                    last_scanned_at: r.get(6)?,
                    model_count: r.get(7)?,
                })
            })
            .map_err(|e| AppError::db("Failed to query model directories", e))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| AppError::db("Failed reading directory row", e))?);
        }
        Ok(out)
    }

    pub fn add_model_directory(
        &self,
        path: &str,
        label: &str,
        category: &str,
    ) -> AppResult<ModelDirectory> {
        let id = Uuid::new_v4().to_string();
        let conn = self.lock()?;
        let available = Path::new(path).exists();
        conn.execute(
            "INSERT INTO model_directories (id, path, label, category, in_place, is_available, last_scanned_at)
             VALUES (?1, ?2, ?3, ?4, 1, ?5, NULL)
             ON CONFLICT(path) DO UPDATE SET label = excluded.label, category = excluded.category, is_available = excluded.is_available",
            params![id, path, label, category, if available { 1 } else { 0 }],
        )
        .map_err(|e| AppError::db("Failed to save model directory", e))?;

        let row = conn
            .query_row(
                "SELECT id, path, label, category, in_place, is_available, last_scanned_at
                 FROM model_directories WHERE path = ?1",
                params![path],
                |r| {
                    Ok(ModelDirectory {
                        id: r.get(0)?,
                        path: r.get(1)?,
                        label: r.get(2)?,
                        category: r.get(3)?,
                        in_place: r.get::<_, i32>(4)? != 0,
                        is_available: r.get::<_, i32>(5)? != 0,
                        last_scanned_at: r.get(6)?,
                        model_count: 0,
                    })
                },
            )
            .map_err(|e| AppError::db("Failed to load added model directory", e))?;

        Ok(row)
    }

    pub fn remove_model_directory(&self, directory_id: &str) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM model_directories WHERE id = ?1",
            params![directory_id],
        )
        .map_err(|e| AppError::db("Failed to remove model directory", e))?;
        Ok(())
    }

    pub fn set_directory_availability(
        &self,
        directory_id: &str,
        available: bool,
        scanned_at: Option<&str>,
    ) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE model_directories SET is_available = ?1, last_scanned_at = COALESCE(?2, last_scanned_at) WHERE id = ?3",
            params![if available { 1 } else { 0 }, scanned_at, directory_id],
        )
        .map_err(|e| AppError::db("Failed to update directory availability", e))?;

        if !available {
            // Preserve records when external drive disconnects; mark Unavailable only.
            conn.execute(
                "UPDATE models SET is_available = 0, updated_at = ?1 WHERE directory_id = ?2",
                params![Utc::now().to_rfc3339(), directory_id],
            )
            .map_err(|e| AppError::db("Failed to mark models unavailable", e))?;
            conn.execute(
                "UPDATE model_files SET is_available = 0 WHERE model_id IN (SELECT id FROM models WHERE directory_id = ?1)",
                params![directory_id],
            )
            .map_err(|e| AppError::db("Failed to mark model files unavailable", e))?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_local_model(
        &self,
        directory_id: &str,
        name: &str,
        file_name: &str,
        file_path: &str,
        model_type: &str,
        architecture: &str,
        format: &str,
        file_size_bytes: i64,
        sha256: Option<&str>,
        is_pickle_warning: bool,
        tensor_count: Option<i64>,
        metadata_summary: Option<&str>,
        classification_reason: &str,
    ) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.lock()?;

        let existing: Option<(String, String)> = conn
            .query_row(
                "SELECT mf.id, mf.model_id FROM model_files mf WHERE mf.file_path = ?1",
                params![file_path],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| AppError::db("Failed checking existing model file", e))?;

        if let Some((file_id, model_id)) = existing {
            conn.execute(
                "UPDATE models
                 SET directory_id = ?1, name = ?2, model_type = ?3, architecture = ?4, is_available = 1, updated_at = ?5
                 WHERE id = ?6",
                params![directory_id, name, model_type, architecture, now, model_id],
            )
            .map_err(|e| AppError::db("Failed updating model record", e))?;

            conn.execute(
                "UPDATE model_files
                 SET file_name = ?1, format = ?2, file_size_bytes = ?3, sha256 = COALESCE(?4, sha256),
                     is_pickle_warning = ?5, is_available = 1, tensor_count = ?6, metadata_summary = ?7,
                     classification_reason = ?8, last_seen_at = ?9
                 WHERE id = ?10",
                params![
                    file_name,
                    format,
                    file_size_bytes,
                    sha256,
                    if is_pickle_warning { 1 } else { 0 },
                    tensor_count,
                    metadata_summary,
                    classification_reason,
                    now,
                    file_id
                ],
            )
            .map_err(|e| AppError::db("Failed updating model_files record", e))?;
        } else {
            let model_id = Uuid::new_v4().to_string();
            let file_id = Uuid::new_v4().to_string();
            conn.execute(
                "INSERT INTO models (id, directory_id, name, source, model_type, architecture, is_available, created_at, updated_at)
                 VALUES (?1, ?2, ?3, 'local', ?4, ?5, 1, ?6, ?6)",
                params![model_id, directory_id, name, model_type, architecture, now],
            )
            .map_err(|e| AppError::db("Failed inserting model record", e))?;

            conn.execute(
                "INSERT INTO model_files (id, model_id, file_name, file_path, format, file_size_bytes, sha256, is_pickle_warning, is_available, tensor_count, metadata_summary, classification_reason, last_seen_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?9, ?10, ?11, ?12)",
                params![
                    file_id,
                    model_id,
                    file_name,
                    file_path,
                    format,
                    file_size_bytes,
                    sha256,
                    if is_pickle_warning { 1 } else { 0 },
                    tensor_count,
                    metadata_summary,
                    classification_reason,
                    now
                ],
            )
            .map_err(|e| AppError::db("Failed inserting model_files record", e))?;
        }
        Ok(())
    }

    pub fn mark_missing_files_unavailable(
        &self,
        directory_id: &str,
        seen_paths: &std::collections::HashSet<String>,
    ) -> AppResult<usize> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT mf.id, mf.model_id, mf.file_path
                 FROM model_files mf
                 JOIN models m ON m.id = mf.model_id
                 WHERE m.directory_id = ?1",
            )
            .map_err(|e| AppError::db("Failed querying files for availability check", e))?;

        let rows: Vec<(String, String, String)> = stmt
            .query_map(params![directory_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| AppError::db("Failed reading file rows", e))?
            .collect::<Result<_, _>>()
            .map_err(|e| AppError::db("Failed collecting file rows", e))?;
        drop(stmt);

        let now = Utc::now().to_rfc3339();
        let mut marked = 0usize;
        for (file_id, model_id, path) in rows {
            if !seen_paths.contains(&path) {
                conn.execute("UPDATE model_files SET is_available = 0 WHERE id = ?1", params![file_id])
                    .map_err(|e| AppError::db("Failed marking file unavailable", e))?;
                conn.execute(
                    "UPDATE models SET is_available = 0, updated_at = ?1 WHERE id = ?2",
                    params![now, model_id],
                )
                .map_err(|e| AppError::db("Failed marking model unavailable", e))?;
                marked += 1;
            }
        }
        Ok(marked)
    }

    pub fn update_model_sha256(&self, model_id: &str, sha256: &str) -> AppResult<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE model_files SET sha256 = ?1 WHERE model_id = ?2",
            params![sha256, model_id],
        )
        .map_err(|e| AppError::db("Failed updating model SHA-256", e))?;
        Ok(())
    }

    pub fn list_local_models(&self) -> AppResult<Vec<LocalModelRecord>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT m.id, m.directory_id, m.name, mf.file_name, mf.file_path, m.model_type,
                        m.architecture, mf.format, mf.file_size_bytes, mf.sha256,
                        mf.is_pickle_warning, m.is_available, mf.tensor_count,
                        mf.metadata_summary, mf.classification_reason, mf.last_seen_at
                 FROM models m
                 JOIN model_files mf ON mf.model_id = m.id
                 ORDER BY m.model_type ASC, m.name COLLATE NOCASE ASC",
            )
            .map_err(|e| AppError::db("Failed preparing local models query", e))?;

        let rows = stmt
            .query_map([], |r| {
                Ok(LocalModelRecord {
                    id: r.get(0)?,
                    directory_id: r.get(1)?,
                    name: r.get(2)?,
                    file_name: r.get(3)?,
                    file_path: r.get(4)?,
                    model_type: r.get(5)?,
                    architecture: r.get(6)?,
                    format: r.get(7)?,
                    file_size_bytes: r.get(8)?,
                    sha256: r.get(9)?,
                    is_pickle_warning: r.get::<_, i32>(10)? != 0,
                    is_available: r.get::<_, i32>(11)? != 0,
                    tensor_count: r.get(12)?,
                    metadata_summary: r.get(13)?,
                    classification_reason: r.get(14)?,
                    last_seen_at: r.get(15)?,
                })
            })
            .map_err(|e| AppError::db("Failed querying local models", e))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| AppError::db("Failed reading model row", e))?);
        }
        Ok(out)
    }

    pub fn get_local_model_path(&self, model_id: &str) -> AppResult<Option<String>> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT file_path FROM model_files WHERE model_id = ?1 LIMIT 1",
            params![model_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| AppError::db("Failed looking up model path", e))
    }

    pub fn record_generation(
        &self,
        rec: &GenerationRecord,
        file_size_bytes: i64,
        sha256: Option<&str>,
        sidecar_path: Option<&str>,
    ) -> AppResult<()> {
        let mut conn = self.lock()?;
        let tx = conn
            .transaction()
            .map_err(|e| AppError::db("Failed starting generation insert transaction", e))?;

        tx.execute(
            "INSERT INTO generations (
                id, created_at, prompt, negative_prompt, checkpoint_name, checkpoint_hash,
                architecture, vae_name, sampler, scheduler, steps, cfg_scale, seed,
                width, height, clip_skip, batch_index, batch_count, execution_profile,
                backend_name, backend_version, generation_time_ms
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22
             )",
            params![
                rec.id,
                rec.created_at,
                rec.prompt,
                rec.negative_prompt,
                rec.checkpoint_name,
                rec.checkpoint_hash,
                rec.architecture,
                rec.vae_name,
                rec.sampler,
                rec.scheduler,
                rec.steps,
                rec.cfg_scale,
                rec.seed,
                rec.width,
                rec.height,
                rec.clip_skip,
                rec.batch_index,
                rec.batch_count,
                rec.execution_profile,
                rec.backend_name,
                rec.backend_version,
                rec.generation_time_ms
            ],
        )
        .map_err(|e| AppError::db("Failed inserting generation row", e))?;

        tx.execute(
            "INSERT INTO generation_resources (id, generation_id, model_id, resource_name, resource_type, resource_hash, weight)
             VALUES (?1, ?2, NULL, ?3, 'checkpoint', ?4, 1.0)",
            params![
                Uuid::new_v4().to_string(),
                rec.id,
                rec.checkpoint_name,
                rec.checkpoint_hash
            ],
        )
        .map_err(|e| AppError::db("Failed inserting generation_resources row", e))?;

        tx.execute(
            "INSERT INTO images (
                id, generation_id, file_path, file_name, width, height, file_size_bytes,
                sha256, pnginfo_text, sidecar_path, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                rec.image_id,
                rec.id,
                rec.file_path,
                rec.file_name,
                rec.width,
                rec.height,
                file_size_bytes,
                sha256,
                rec.pnginfo_text,
                sidecar_path,
                rec.created_at
            ],
        )
        .map_err(|e| AppError::db("Failed inserting image row", e))?;

        tx.commit()
            .map_err(|e| AppError::db("Failed committing generation insert", e))?;
        Ok(())
    }

    pub fn list_generations(&self, limit: usize) -> AppResult<Vec<GenerationRecord>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT g.id, g.created_at, g.prompt, g.negative_prompt, g.checkpoint_name,
                        g.checkpoint_hash, g.architecture, g.vae_name, g.sampler, g.scheduler,
                        g.steps, g.cfg_scale, g.seed, g.width, g.height, g.clip_skip,
                        g.batch_index, g.batch_count, g.execution_profile, g.backend_name,
                        g.backend_version, g.generation_time_ms,
                        i.id, i.file_path, i.file_name, i.pnginfo_text
                 FROM generations g
                 JOIN images i ON i.generation_id = g.id
                 ORDER BY g.created_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| AppError::db("Failed preparing generations query", e))?;

        let rows = stmt
            .query_map(params![limit as i64], |r| {
                let file_path: String = r.get(23)?;
                let exists = Path::new(&file_path).exists();
                Ok(GenerationRecord {
                    id: r.get(0)?,
                    created_at: r.get(1)?,
                    prompt: r.get(2)?,
                    negative_prompt: r.get(3)?,
                    checkpoint_name: r.get(4)?,
                    checkpoint_hash: r.get(5)?,
                    architecture: r.get(6)?,
                    vae_name: r.get(7)?,
                    sampler: r.get(8)?,
                    scheduler: r.get(9)?,
                    steps: r.get(10)?,
                    cfg_scale: r.get(11)?,
                    seed: r.get(12)?,
                    width: r.get(13)?,
                    height: r.get(14)?,
                    clip_skip: r.get(15)?,
                    batch_index: r.get(16)?,
                    batch_count: r.get(17)?,
                    execution_profile: r.get(18)?,
                    backend_name: r.get(19)?,
                    backend_version: r.get(20)?,
                    generation_time_ms: r.get(21)?,
                    image_id: r.get(22)?,
                    file_path,
                    file_name: r.get(24)?,
                    pnginfo_text: r.get(25)?,
                    file_exists: exists,
                })
            })
            .map_err(|e| AppError::db("Failed querying generations", e))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| AppError::db("Failed reading generation row", e))?);
        }
        Ok(out)
    }

    pub fn get_image_path(&self, image_id: &str) -> AppResult<Option<String>> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT file_path FROM images WHERE id = ?1",
            params![image_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| AppError::db("Failed looking up image path", e))
    }

    pub fn delete_generation(&self, generation_id: &str) -> AppResult<Option<String>> {
        let mut conn = self.lock()?;
        let tx = conn
            .transaction()
            .map_err(|e| AppError::db("Failed starting delete transaction", e))?;

        let path: Option<String> = tx
            .query_row(
                "SELECT file_path FROM images WHERE generation_id = ?1 LIMIT 1",
                params![generation_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| AppError::db("Failed finding image to delete", e))?;

        tx.execute(
            "DELETE FROM images WHERE generation_id = ?1",
            params![generation_id],
        )
        .map_err(|e| AppError::db("Failed deleting image row", e))?;
        tx.execute(
            "DELETE FROM generations WHERE id = ?1",
            params![generation_id],
        )
        .map_err(|e| AppError::db("Failed deleting generation row", e))?;

        tx.commit()
            .map_err(|e| AppError::db("Failed committing delete transaction", e))?;
        Ok(path)
    }

    pub fn model_count(&self) -> AppResult<i64> {
        let conn = self.lock()?;
        conn.query_row("SELECT COUNT(*) FROM models", [], |r| r.get(0))
            .map_err(|e| AppError::db("Failed counting models", e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_and_preserves_zero_models() {
        let tmp = std::env::temp_dir().join(format!("aether_test_{}.sqlite", Uuid::new_v4()));
        let db = Database::open(&tmp).expect("open db");
        assert_eq!(db.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        assert_eq!(db.model_count().unwrap(), 0);
        let _ = std::fs::remove_file(&tmp);
    }
}
