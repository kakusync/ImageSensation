use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

const MAX_HEADER_BYTES: u64 = 128 * 1024 * 1024; // Safety cap to prevent OOM on malformed headers

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetensorsInspection {
    pub format: String,
    pub model_type: String,
    pub architecture: String,
    pub tensor_count: Option<i64>,
    pub metadata_summary: Option<String>,
    pub classification_reason: String,
    pub is_pickle_warning: bool,
}

#[derive(Debug, Deserialize)]
struct RawTensorInfo {
    #[allow(dead_code)]
    dtype: String,
    shape: Vec<i64>,
    #[allow(dead_code)]
    data_offsets: [u64; 2],
}

pub fn inspect_model_file(path: &Path, directory_category_hint: &str) -> SafetensorsInspection {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if matches!(ext.as_str(), "ckpt" | "pt" | "pth" | "bin" | "pkl") {
        return SafetensorsInspection {
            format: format!(".{ext}"),
            model_type: normalize_category_hint(directory_category_hint),
            architecture: "Unknown".to_string(),
            tensor_count: None,
            metadata_summary: Some(
                "Pickle-serialized weight format. Header inspection skipped; arbitrary code execution risk on load.".to_string(),
            ),
            classification_reason: "Pickle format (.ckpt/.pt/.bin) cannot be safely parsed without executing Python pickle; marked Unknown with security warning.".to_string(),
            is_pickle_warning: true,
        };
    }

    if ext == "safetensors" || ext == "sft" {
        return match parse_safetensors_header(path, directory_category_hint) {
            Ok(info) => info,
            Err(err) => SafetensorsInspection {
                format: format!(".{ext}"),
                model_type: normalize_category_hint(directory_category_hint),
                architecture: "Unknown".to_string(),
                tensor_count: None,
                metadata_summary: Some(format!("Header parse error: {}", err.message)),
                classification_reason: "Failed to read .safetensors header cleanly.".to_string(),
                is_pickle_warning: false,
            },
        };
    }

    SafetensorsInspection {
        format: if ext.is_empty() {
            "unknown".to_string()
        } else {
            format!(".{ext}")
        },
        model_type: "unknown".to_string(),
        architecture: "Unknown".to_string(),
        tensor_count: None,
        metadata_summary: None,
        classification_reason: "Unrecognized model file extension.".to_string(),
        is_pickle_warning: false,
    }
}

fn normalize_category_hint(hint: &str) -> String {
    match hint.to_ascii_lowercase().as_str() {
        "checkpoint" | "checkpoints" => "checkpoint".to_string(),
        "lora" | "loras" => "lora".to_string(),
        "lycoris" => "lycoris".to_string(),
        "vae" => "vae".to_string(),
        "embedding" | "embeddings" => "embedding".to_string(),
        "controlnet" => "controlnet".to_string(),
        "upscaler" | "upscalers" => "upscaler".to_string(),
        _ => "unknown".to_string(),
    }
}

fn parse_safetensors_header(
    path: &Path,
    directory_category_hint: &str,
) -> AppResult<SafetensorsInspection> {
    let mut file = File::open(path)
        .map_err(|e| AppError::io("Failed to open safetensors file", e))?;

    let mut len_buf = [0u8; 8];
    file.read_exact(&mut len_buf)
        .map_err(|e| AppError::io("Failed reading safetensors header length", e))?;
    let header_len = u64::from_le_bytes(len_buf);

    if header_len == 0 || header_len > MAX_HEADER_BYTES {
        return Err(AppError::invalid_input(
            "Invalid safetensors header",
            format!("Header size {header_len} bytes is out of safe bounds."),
        ));
    }

    let mut header_bytes = vec![0u8; header_len as usize];
    file.read_exact(&mut header_bytes)
        .map_err(|e| AppError::io("Failed reading safetensors JSON header", e))?;

    let root: serde_json::Map<String, serde_json::Value> =
        serde_json::from_slice(&header_bytes).map_err(|e| {
            AppError::invalid_input(
                "Malformed safetensors JSON header",
                format!("Could not decode header JSON: {e}"),
            )
        })?;

    let mut metadata: HashMap<String, String> = HashMap::new();
    let mut tensor_keys: Vec<String> = Vec::with_capacity(root.len());
    let mut first_shape_by_key: HashMap<String, Vec<i64>> = HashMap::new();

    for (k, v) in root {
        if k == "__metadata__" {
            if let Some(obj) = v.as_object() {
                for (mk, mv) in obj {
                    if let Some(s) = mv.as_str() {
                        metadata.insert(mk.clone(), s.to_string());
                    }
                }
            }
        } else {
            if let Ok(t) = serde_json::from_value::<RawTensorInfo>(v) {
                if k.contains("cross_attn")
                    || k.contains("cond_stage_model")
                    || k.contains("conditioner.embedders")
                    || k.contains("double_blocks")
                    || k.contains("single_blocks")
                    || k.contains("encoder.conv_in")
                    || k.contains("emb_params")
                    || k.contains("string_to_param")
                {
                    first_shape_by_key.insert(k.clone(), t.shape);
                }
            }
            tensor_keys.push(k);
        }
    }

    let tensor_count = tensor_keys.len() as i64;
    let (model_type, architecture, reason) = classify_from_header(
        &metadata,
        &tensor_keys,
        &first_shape_by_key,
        directory_category_hint,
    );

    let mut summary_parts = Vec::new();
    if let Some(base) = metadata
        .get("ss_base_model_version")
        .or_else(|| metadata.get("modelspec.architecture"))
    {
        summary_parts.push(format!("header={base}"));
    }
    if let Some(title) = metadata
        .get("ss_output_name")
        .or_else(|| metadata.get("modelspec.title"))
    {
        summary_parts.push(format!("title={title}"));
    }
    if let Some(pred) = metadata.get("modelspec.prediction_type") {
        summary_parts.push(format!("pred={pred}"));
    }
    let metadata_summary = if summary_parts.is_empty() {
        None
    } else {
        Some(summary_parts.join(" | "))
    };

    Ok(SafetensorsInspection {
        format: ".safetensors".to_string(),
        model_type,
        architecture,
        tensor_count: Some(tensor_count),
        metadata_summary,
        classification_reason: reason,
        is_pickle_warning: false,
    })
}

fn classify_from_header(
    metadata: &HashMap<String, String>,
    keys: &[String],
    shapes: &HashMap<String, Vec<i64>>,
    category_hint: &str,
) -> (String, String, String) {
    let has_key = |needle: &str| keys.iter().any(|k| k.contains(needle));

    // Check explicit embedded metadata first (never filenames!)
    let meta_arch = metadata
        .get("modelspec.architecture")
        .or_else(|| metadata.get("ss_base_model_version"))
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let meta_sd_model = metadata
        .get("ss_sd_model_name")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let meta_network_module = metadata
        .get("ss_network_module")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let is_lora_keys = has_key("lora_up")
        || has_key("lora_down")
        || has_key(".lora_A.")
        || has_key(".lora_B.");
    let is_lycoris_keys = has_key("hada_w1") || has_key("lokr_w1") || has_key("diff_b");

    // 1. Model Type from tensor structure
    let model_type = if is_lycoris_keys || meta_network_module.contains("lycoris") {
        "lycoris".to_string()
    } else if is_lora_keys || meta_network_module.contains("lora") {
        "lora".to_string()
    } else if has_key("model.diffusion_model.")
        || has_key("double_blocks.")
        || has_key("single_blocks.")
    {
        if has_key("control_model.") || meta_arch.contains("controlnet") {
            "controlnet".to_string()
        } else {
            "checkpoint".to_string()
        }
    } else if (has_key("encoder.conv_in.") && has_key("decoder.conv_out."))
        && !has_key("model.diffusion_model.")
    {
        "vae".to_string()
    } else if has_key("string_to_param") || has_key("emb_params") || keys.len() <= 4 {
        if normalize_category_hint(category_hint) == "embedding" || has_key("emb_params") {
            "embedding".to_string()
        } else {
            "unknown".to_string()
        }
    } else if has_key("control_model.") {
        "controlnet".to_string()
    } else {
        normalize_category_hint(category_hint)
    };

    // 2. Architecture strictly from embedded metadata & tensor shapes
    let mut architecture = "Unknown".to_string();
    let mut reason = "Insufficient header metadata or distinctive tensor shapes to confirm architecture.".to_string();

    if has_key("double_blocks.") && has_key("single_blocks.") {
        architecture = "FLUX".to_string();
        reason = "Detected FLUX double_blocks/single_blocks transformer tensors.".to_string();
    } else if meta_arch.contains("flux") {
        architecture = "FLUX".to_string();
        reason = format!("Embedded header metadata reports architecture '{meta_arch}'.");
    } else if meta_arch.contains("pony") || meta_sd_model.contains("pony") {
        architecture = "Pony".to_string();
        reason = "Embedded safetensors metadata indicates Pony SDXL variant.".to_string();
    } else if meta_arch.contains("illustrious") || meta_sd_model.contains("illustrious") {
        architecture = "Illustrious".to_string();
        reason = "Embedded safetensors metadata indicates Illustrious SDXL variant.".to_string();
    } else if meta_arch.contains("sdxl") || meta_arch.contains("xl") {
        architecture = "SDXL".to_string();
        reason = format!("Embedded header metadata reports '{meta_arch}'.");
    } else if meta_arch.contains("sd_v1") || meta_arch.contains("sd1") || meta_arch.contains("v1-5")
    {
        architecture = "SD 1.5".to_string();
        reason = format!("Embedded header metadata reports '{meta_arch}'.");
    } else if has_key("conditioner.embedders.1.") {
        architecture = "SDXL".to_string();
        reason = "Detected dual text encoder tensors (conditioner.embedders.1) characteristic of SDXL checkpoints.".to_string();
    } else if has_key("cond_stage_model.transformer.text_model.") {
        // Inspect CLIP hidden dimension if present (768 = SD 1.5, 1024 = SD 2.x)
        let mut detected = None;
        for (k, shape) in shapes {
            if k.contains("cond_stage_model")
                && k.contains("token_embedding.weight")
                && shape.len() == 2
            {
                detected = match shape[1] {
                    768 => Some((
                        "SD 1.5",
                        "CLIP token_embedding width 768 indicates SD 1.5 architecture.",
                    )),
                    1024 => Some((
                        "Unknown",
                        "CLIP token_embedding width 1024 detected (likely SD 2.x; not labeled SD 1.5).",
                    )),
                    _ => None,
                };
                break;
            }
        }
        if let Some((arch, why)) = detected {
            architecture = arch.to_string();
            reason = why.to_string();
        }
    } else if is_lora_keys || is_lycoris_keys {
        // Check LoRA cross-attn dim or te1/te2 keys
        if has_key("lora_te2_") || has_key("te2_text_model") {
            architecture = "SDXL".to_string();
            reason = "Detected dual text-encoder (te2) LoRA tensors characteristic of SDXL.".to_string();
        } else if has_key("lora_te_") {
            // Check SDXL vs SD1.5 cross-attn projection shape if captured
            let mut is_2048 = false;
            let mut is_768 = false;
            for (k, shape) in shapes {
                if k.contains("attn2") && k.contains("to_k") && k.contains("lora_down") {
                    if let Some(&in_dim) = shape.get(1) {
                        if in_dim == 2048 {
                            is_2048 = true;
                        } else if in_dim == 768 {
                            is_768 = true;
                        }
                    }
                }
            }
            if is_2048 {
                architecture = "SDXL".to_string();
                reason = "LoRA cross-attention input dimension 2048 indicates SDXL.".to_string();
            } else if is_768 {
                architecture = "SD 1.5".to_string();
                reason = "LoRA cross-attention input dimension 768 indicates SD 1.5.".to_string();
            }
        }
    } else if model_type == "vae" {
        reason = "Detected VAE encoder/decoder tensor layout; standalone VAEs are cross-variant so architecture stays Unknown unless metadata specifies it.".to_string();
    }

    (model_type, architecture, reason)
}

/// Inspects a `.safetensors` header to check whether VAE weights are baked inside a checkpoint.
/// Returns `None` for non-safetensors files or unreadable headers.
pub fn has_baked_vae(path: &Path) -> Option<bool> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if ext != "safetensors" && ext != "sft" {
        return None;
    }
    let mut file = File::open(path).ok()?;
    let mut len_buf = [0u8; 8];
    file.read_exact(&mut len_buf).ok()?;
    let header_len = u64::from_le_bytes(len_buf);
    if header_len == 0 || header_len > MAX_HEADER_BYTES {
        return None;
    }
    let mut header_bytes = vec![0u8; header_len as usize];
    file.read_exact(&mut header_bytes).ok()?;
    let root: serde_json::Map<String, serde_json::Value> =
        serde_json::from_slice(&header_bytes).ok()?;
    let has_vae = root
        .keys()
        .any(|k| k.starts_with("first_stage_model.") || k.starts_with("vae."));
    Some(has_vae)
}

/// Computes streaming SHA-256 hex digest without loading the whole file into memory.
pub fn compute_file_sha256(path: &Path) -> AppResult<String> {
    let file =
        File::open(path).map_err(|e| AppError::io("Failed opening file for SHA-256 hashing", e))?;
    let mut reader = BufReader::with_capacity(4 * 1024 * 1024, file);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 4 * 1024 * 1024];

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| AppError::io("Failed reading file during SHA-256 hashing", e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }

    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parses_synthetic_sdxl_header_without_relying_on_filename() {
        let header = serde_json::json!({
            "__metadata__": { "modelspec.architecture": "stable-diffusion-xl-v1-base" },
            "model.diffusion_model.input_blocks.0.0.weight": { "dtype": "F16", "shape": [320, 4, 3, 3], "data_offsets": [0, 23040] },
            "conditioner.embedders.1.model.token_embedding.weight": { "dtype": "F16", "shape": [49408, 1280], "data_offsets": [23040, 126489600] }
        });
        let raw = serde_json::to_vec(&header).unwrap();
        let tmp = std::env::temp_dir().join("unrelated_name_1234.safetensors");
        let mut f = File::create(&tmp).unwrap();
        f.write_all(&(raw.len() as u64).to_le_bytes()).unwrap();
        f.write_all(&raw).unwrap();
        drop(f);

        let info = inspect_model_file(&tmp, "auto");
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(info.model_type, "checkpoint");
        assert_eq!(info.architecture, "SDXL");
        assert!(!info.is_pickle_warning);
    }

    #[test]
    fn flags_pickle_files_safely() {
        let tmp = std::env::temp_dir().join("some_model.ckpt");
        let info = inspect_model_file(&tmp, "checkpoints");
        assert!(info.is_pickle_warning);
        assert_eq!(info.architecture, "Unknown");
    }
}
