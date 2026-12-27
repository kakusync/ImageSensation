mod backend;
mod commands;
mod credentials;
mod db;
mod error;
mod hardware;
mod logger;
mod paths;
mod pnginfo;
mod safetensors;
mod scanner;

use backend::forge::ForgeAdapter;
use commands::AppState;
use db::Database;
use hardware::HardwareMonitor;
use logger::AppLogger;
use paths::AppPaths;
use std::path::PathBuf;
use tauri::{Manager, RunEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_root = app
                .path()
                .app_local_data_dir()
                .unwrap_or_else(|_| PathBuf::from(".aether-studio-data"));

            let paths = AppPaths::initialize(data_root)
                .expect("Failed to initialize Aether Studio directories");
            let logger =
                AppLogger::new(&paths.logs_dir).expect("Failed to initialize rotating logger");
            let db =
                Database::open(&paths.db_path).expect("Failed to open SQLite database & migrate");
            let hardware = HardwareMonitor::new();
            let backend = ForgeAdapter::new(logger.clone());

            let settings = db
                .load_settings(
                    &paths.default_models_dir.to_string_lossy(),
                    &paths.default_outputs_dir.to_string_lossy(),
                )
                .unwrap_or_else(|_| {
                    db::AppSettings::default_with_paths(
                        paths.default_models_dir.to_string_lossy().to_string(),
                        paths.default_outputs_dir.to_string_lossy().to_string(),
                    )
                });

            // Auto-select recommended profile on first unconfigured boot if none set yet
            let hw_snap = hardware.snapshot(Some(&paths.default_outputs_dir));
            if !settings.onboarding_completed && settings.execution_profile == "balanced_8gb" {
                if hw_snap.nvml_available {
                    logger.info(
                        "hardware",
                        format!(
                            "Detected GPU: {} ({} MiB VRAM, CUDA {}, native FP8={}). Recommended profile: {}",
                            hw_snap.gpu_name.as_deref().unwrap_or("Unknown"),
                            hw_snap.vram_total_mib.unwrap_or(0),
                            hw_snap.cuda_driver_version.as_deref().unwrap_or("n/a"),
                            hw_snap
                                .native_fp8_tensor_cores
                                .map(|b| if b { "yes" } else { "no" })
                                .unwrap_or("unknown"),
                            hw_snap.recommended_profile
                        ),
                    );
                } else {
                    logger.warn("hardware", format!("NVML unavailable: {}", hw_snap.nvml_status));
                }
            }

            // Restrict asset protocol strictly to configured outputs directory
            let _ = app
                .asset_protocol_scope()
                .allow_directory(&paths.default_outputs_dir, true);
            if !settings.outputs_dir.is_empty() {
                let configured_out = PathBuf::from(&settings.outputs_dir);
                let _ = std::fs::create_dir_all(&configured_out);
                let _ = app
                    .asset_protocol_scope()
                    .allow_directory(&configured_out, true);
            }

            logger.info(
                "app",
                format!(
                    "Aether Studio v{} started (SQLite schema v{}, models={})",
                    env!("CARGO_PKG_VERSION"),
                    db.schema_version().unwrap_or(0),
                    db.model_count().unwrap_or(0)
                ),
            );

            app.manage(AppState {
                paths,
                db,
                logger,
                hardware,
                backend,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap_info,
            commands::save_settings,
            commands::get_hardware_snapshot,
            commands::list_execution_profiles,
            commands::get_credential_status,
            commands::set_credential,
            commands::delete_credential,
            commands::create_database_backup,
            commands::backend_connect,
            commands::backend_disconnect,
            commands::backend_health_check,
            commands::backend_get_capabilities,
            commands::backend_list_models,
            commands::backend_list_loras,
            commands::backend_list_vaes,
            commands::backend_refresh_models,
            commands::backend_load_model,
            commands::backend_unload_model,
            commands::backend_get_progress,
            commands::backend_cancel,
            commands::backend_get_memory_usage,
            commands::backend_get_diagnostics,
            commands::generate_txt2img,
            commands::list_model_directories,
            commands::add_model_directory,
            commands::remove_model_directory,
            commands::scan_model_directories,
            commands::list_local_models,
            commands::compute_model_sha256,
            commands::list_generations,
            commands::delete_generation,
            commands::export_generation_copy,
            commands::open_in_explorer,
            commands::get_logs,
            commands::export_diagnostic_bundle,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Aether Studio");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<AppState>() {
                state.backend.shutdown_managed_sync();
            }
        }
    });
}
