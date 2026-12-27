use crate::db::{Database, LocalModelRecord};
use crate::error::AppResult;
use crate::safetensors::has_baked_vae;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyAdviceItem {
    pub key: String,
    pub parent_model_name: String,
    pub dependency_name: String,
    pub dependency_type: String, // "vae" | "text_encoder" | "config"
    pub status: String,          // "included" | "required" | "recommended" | "optional" | "unknown"
    pub already_in_pool: bool,
    pub shared_pool_path: String,
    pub reason: String,
    pub expected_size_bytes: Option<u64>,
    pub verified_source_url: Option<String>,
    pub expected_sha256: Option<String>,
    pub ref_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyReport {
    pub model_name: String,
    pub architecture: String,
    pub baked_vae_detected: Option<bool>,
    pub items: Vec<DependencyAdviceItem>,
}

/// Inspects a checkpoint's header & architecture against the shared dependency pool
/// (`<models_root>/vae`, `<models_root>/text_encoders`, and all indexed library assets).
/// NEVER downloads companion weights automatically — surfaces verified metadata for explicit user approval.
pub fn analyze_checkpoint_dependencies(
    db: &Database,
    models_root: &Path,
    model_name: &str,
    architecture: &str,
    file_path: Option<&Path>,
) -> AppResult<DependencyReport> {
    let local_models = db.list_local_models()?;
    let baked_vae = file_path.and_then(has_baked_vae);

    let find_in_pool = |needles: &[&str], dep_type: &str| -> Option<LocalModelRecord> {
        local_models.into_iter().find(|m| {
            m.is_available
                && (m.model_type == dep_type || dep_type == "text_encoder" && m.model_type == "unknown")
                && needles.iter().any(|n| m.file_name.to_ascii_lowercase().contains(n))
        })
    };

    // Wait: borrow local_models cleanly instead of moving in closure
    let all_models = db.list_local_models()?;
    let find_pool = |needles: &[&str], dep_types: &[&str]| -> bool {
        all_models.iter().any(|m| {
            m.is_available
                && dep_types.iter().any(|t| m.model_type.eq_ignore_ascii_case(t))
                && needles
                    .iter()
                    .any(|n| m.file_name.to_ascii_lowercase().contains(n))
        }) || needles.iter().any(|n| {
            for sub in ["vae", "text_encoders"] {
                let d = models_root.join(sub);
                if let Ok(rd) = std::fs::read_dir(d) {
                    for entry in rd.flatten() {
                        if let Some(name) = entry.file_name().to_str() {
                            if name.to_ascii_lowercase().contains(n) {
                                return true;
                            }
                        }
                    }
                }
            }
            false
        })
    };
    let _ = find_in_pool;

    let mut items = Vec::new();
    let shared_vae_dir = models_root.join("vae");
    let shared_te_dir = models_root.join("text_encoders");

    match architecture {
        "SDXL" | "Pony" | "Illustrious" => {
            if baked_vae == Some(true) {
                items.push(DependencyAdviceItem {
                    key: "sdxl_vae_baked".into(),
                    parent_model_name: model_name.into(),
                    dependency_name: "Baked-in VAE".into(),
                    dependency_type: "vae".into(),
                    status: "included".into(),
                    already_in_pool: true,
                    shared_pool_path: shared_vae_dir.to_string_lossy().to_string(),
                    reason: "Detected `first_stage_model.*` VAE tensors embedded directly inside this checkpoint header.".into(),
                    expected_size_bytes: None,
                    verified_source_url: None,
                    expected_sha256: None,
                    ref_count: 1,
                });
            }
            let has_sdxl_vae = find_pool(&["sdxl_vae", "sdxl-vae", "sdxl_fp16"], &["vae"]);
            items.push(DependencyAdviceItem {
                key: "sdxl_vae_fp16".into(),
                parent_model_name: model_name.into(),
                dependency_name: "sdxl_vae.safetensors".into(),
                dependency_type: "vae".into(),
                status: if baked_vae == Some(false) {
                    if has_sdxl_vae { "included" } else { "required" }
                } else {
                    if has_sdxl_vae { "included" } else { "recommended" }
                }
                .into(),
                already_in_pool: has_sdxl_vae,
                shared_pool_path: shared_vae_dir.join("sdxl_vae.safetensors").to_string_lossy().to_string(),
                reason: if baked_vae == Some(false) {
                    "No VAE tensors detected in header; an external SDXL VAE is required for proper decoding without NaN/washed-out outputs.".into()
                } else {
                    "Shared SDXL FP16-safe VAE reduces NaN artifacts and avoids redundant copies across checkpoints.".into()
                },
                expected_size_bytes: Some(334_641_164),
                verified_source_url: Some(
                    "https://huggingface.co/stabilityai/sdxl-vae/resolve/main/sdxl_vae.safetensors".into(),
                ),
                expected_sha256: None,
                ref_count: count_arch_models(&all_models, &["SDXL", "Pony", "Illustrious"]),
            });
        }
        "SD 1.5" => {
            if baked_vae == Some(true) {
                items.push(DependencyAdviceItem {
                    key: "sd15_vae_baked".into(),
                    parent_model_name: model_name.into(),
                    dependency_name: "Baked-in VAE".into(),
                    dependency_type: "vae".into(),
                    status: "included".into(),
                    already_in_pool: true,
                    shared_pool_path: shared_vae_dir.to_string_lossy().to_string(),
                    reason: "Detected `first_stage_model.*` VAE tensors embedded inside this SD 1.5 checkpoint.".into(),
                    expected_size_bytes: None,
                    verified_source_url: None,
                    expected_sha256: None,
                    ref_count: 1,
                });
            }
            let has_sd15_vae = find_pool(&["vae-ft-mse", "ft-mse", "sd15_vae"], &["vae"]);
            items.push(DependencyAdviceItem {
                key: "sd15_vae_ft_mse".into(),
                parent_model_name: model_name.into(),
                dependency_name: "vae-ft-mse-840000-ema-pruned.safetensors".into(),
                dependency_type: "vae".into(),
                status: if baked_vae == Some(false) {
                    if has_sd15_vae { "included" } else { "required" }
                } else {
                    if has_sd15_vae { "included" } else { "optional" }
                }
                .into(),
                already_in_pool: has_sd15_vae,
                shared_pool_path: shared_vae_dir
                    .join("vae-ft-mse-840000-ema-pruned.safetensors")
                    .to_string_lossy()
                    .to_string(),
                reason: "Standard Stability AI SD 1.5 MSE-tuned VAE stored in the shared pool for sharper eyes/hands on checkpoints without a tuned baked VAE.".into(),
                expected_size_bytes: Some(334_641_162),
                verified_source_url: Some(
                    "https://huggingface.co/stabilityai/sd-vae-ft-mse-original/resolve/main/vae-ft-mse-840000-ema-pruned.safetensors".into(),
                ),
                expected_sha256: None,
                ref_count: count_arch_models(&all_models, &["SD 1.5"]),
            });
        }
        "FLUX" => {
            let has_ae = find_pool(&["ae.safetensors", "flux_vae"], &["vae"]);
            let has_clip_l = find_pool(&["clip_l"], &["text_encoder", "unknown"]);
            let has_t5 = find_pool(&["t5xxl"], &["text_encoder", "unknown"]);
            let flux_refs = count_arch_models(&all_models, &["FLUX"]);

            items.push(DependencyAdviceItem {
                key: "flux_ae".into(),
                parent_model_name: model_name.into(),
                dependency_name: "ae.safetensors".into(),
                dependency_type: "vae".into(),
                status: if has_ae { "included" } else { "required" }.into(),
                already_in_pool: has_ae,
                shared_pool_path: shared_vae_dir.join("ae.safetensors").to_string_lossy().to_string(),
                reason: "FLUX.1 autoencoder (VAE) required for latent decoding. Note: FLUX.1 is experimental on 8 GB VRAM (Milestone 4).".into(),
                expected_size_bytes: Some(335_304_388),
                verified_source_url: None, // Gated upstream repo — require user-supplied or verified mirror, never bypass license gates!
                expected_sha256: None,
                ref_count: flux_refs,
            });
            items.push(DependencyAdviceItem {
                key: "flux_clip_l".into(),
                parent_model_name: model_name.into(),
                dependency_name: "clip_l.safetensors".into(),
                dependency_type: "text_encoder".into(),
                status: if has_clip_l { "included" } else { "required" }.into(),
                already_in_pool: has_clip_l,
                shared_pool_path: shared_te_dir.join("clip_l.safetensors").to_string_lossy().to_string(),
                reason: "CLIP-L text encoder required alongside FLUX.1 UNet weights.".into(),
                expected_size_bytes: Some(246_144_152),
                verified_source_url: Some(
                    "https://huggingface.co/comfyanonymous/flux_text_encoders/resolve/main/clip_l.safetensors".into(),
                ),
                expected_sha256: None,
                ref_count: flux_refs,
            });
            items.push(DependencyAdviceItem {
                key: "flux_t5xxl_fp8".into(),
                parent_model_name: model_name.into(),
                dependency_name: "t5xxl_fp8_e4m3fn.safetensors".into(),
                dependency_type: "text_encoder".into(),
                status: if has_t5 { "included" } else { "required" }.into(),
                already_in_pool: has_t5,
                shared_pool_path: shared_te_dir
                    .join("t5xxl_fp8_e4m3fn.safetensors")
                    .to_string_lossy()
                    .to_string(),
                reason: "FP8-quantized T5-XXL text encoder (CPU/RAM offload strongly recommended on 8 GB GPUs — ~4.9 GB download).".into(),
                expected_size_bytes: Some(4_893_927_744),
                verified_source_url: Some(
                    "https://huggingface.co/comfyanonymous/flux_text_encoders/resolve/main/t5xxl_fp8_e4m3fn.safetensors".into(),
                ),
                expected_sha256: None,
                ref_count: flux_refs,
            });
        }
        _ => {
            items.push(DependencyAdviceItem {
                key: "unknown_arch".into(),
                parent_model_name: model_name.into(),
                dependency_name: "Architecture metadata incomplete".into(),
                dependency_type: "config".into(),
                status: "unknown".into(),
                already_in_pool: false,
                shared_pool_path: shared_vae_dir.to_string_lossy().to_string(),
                reason: "Could not confirm checkpoint architecture from .safetensors header alone; verify whether an external VAE or text encoder is required on the model page.".into(),
                expected_size_bytes: None,
                verified_source_url: None,
                expected_sha256: None,
                ref_count: 0,
            });
        }
    }

    Ok(DependencyReport {
        model_name: model_name.to_string(),
        architecture: architecture.to_string(),
        baked_vae_detected: baked_vae,
        items,
    })
}

fn count_arch_models(models: &[LocalModelRecord], archs: &[&str]) -> usize {
    models
        .iter()
        .filter(|m| {
            m.model_type == "checkpoint" && archs.iter().any(|a| m.architecture.eq_ignore_ascii_case(a))
        })
        .count()
}
