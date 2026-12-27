use crate::error::{AppError, AppResult};
use crate::paths::sanitize_filename;
use chrono::Utc;
use png::{Decoder, Encoder};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{BufWriter, Cursor};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct SavedOutput {
    pub file_path: PathBuf,
    pub file_name: String,
    pub width: u32,
    pub height: u32,
    pub file_size_bytes: u64,
    pub sha256: String,
    pub sidecar_path: Option<PathBuf>,
}

/// Formats standard A1111 / Forge compatible PNGInfo parameters text.
#[allow(clippy::too_many_arguments)]
pub fn format_a1111_parameters(
    prompt: &str,
    negative_prompt: &str,
    steps: i32,
    sampler: &str,
    scheduler: &str,
    cfg_scale: f64,
    seed: i64,
    width: i32,
    height: i32,
    model_hash: Option<&str>,
    model_name: &str,
    vae_name: Option<&str>,
    clip_skip: Option<i32>,
    backend_version: Option<&str>,
) -> String {
    let mut lines = Vec::new();
    lines.push(prompt.trim().to_string());
    if !negative_prompt.trim().is_empty() {
        lines.push(format!("Negative prompt: {}", negative_prompt.trim()));
    }

    let mut kv = vec![
        format!("Steps: {steps}"),
        format!("Sampler: {sampler}"),
        format!("Schedule type: {scheduler}"),
        format!("CFG scale: {cfg_scale}"),
        format!("Seed: {seed}"),
        format!("Size: {width}x{height}"),
    ];
    if let Some(h) = model_hash.filter(|s| !s.is_empty()) {
        let short = if h.len() > 10 { &h[..10] } else { h };
        kv.push(format!("Model hash: {short}"));
    }
    kv.push(format!("Model: {model_name}"));
    if let Some(vae) = vae_name.filter(|s| !s.is_empty() && *s != "Automatic") {
        kv.push(format!("VAE: {vae}"));
    }
    if let Some(cs) = clip_skip {
        kv.push(format!("Clip skip: {cs}"));
    }
    if let Some(ver) = backend_version.filter(|s| !s.is_empty()) {
        kv.push(format!("Version: {ver}"));
    }
    kv.push("App: Aether Studio 0.1.0".to_string());

    lines.push(kv.join(", "));
    lines.join("\n")
}

/// Decodes raw PNG bytes from Forge, embeds standard A1111 `parameters` tEXt chunk,
/// saves cleanly to `outputs_dir`, and optionally writes a JSON sidecar.
pub fn write_png_with_metadata(
    raw_png: &[u8],
    outputs_dir: &Path,
    seed: i64,
    parameters_text: &str,
    sidecar_json: Option<&str>,
) -> AppResult<SavedOutput> {
    fs::create_dir_all(outputs_dir)
        .map_err(|e| AppError::io("Failed to create outputs directory", e))?;

    let date_folder = Utc::now().format("%Y-%m-%d").to_string();
    let day_dir = outputs_dir.join(date_folder);
    fs::create_dir_all(&day_dir)
        .map_err(|e| AppError::io("Failed to create output date folder", e))?;

    let stamp = Utc::now().format("%H%M%S_%3f");
    let raw_name = format!("aether_{stamp}_{seed}.png");
    let file_name = sanitize_filename(&raw_name);
    let file_path = day_dir.join(&file_name);

    let (encoded, width, height) = reencode_png(raw_png, Some(parameters_text))?;
    fs::write(&file_path, &encoded)
        .map_err(|e| AppError::io("Failed writing generated PNG to disk", e))?;

    let sha256 = hex::encode(Sha256::digest(&encoded));

    let sidecar_path = if let Some(json) = sidecar_json {
        let sidecar = file_path.with_extension("json");
        fs::write(&sidecar, json)
            .map_err(|e| AppError::io("Failed writing JSON metadata sidecar", e))?;
        Some(sidecar)
    } else {
        None
    };

    Ok(SavedOutput {
        file_path,
        file_name,
        width,
        height,
        file_size_bytes: encoded.len() as u64,
        sha256,
        sidecar_path,
    })
}

/// Copies an existing PNG to `destination`, optionally stripping all tEXt/iTXt/zTXt metadata chunks.
pub fn export_png_copy(source: &Path, destination: &Path, strip_metadata: bool) -> AppResult<()> {
    if !strip_metadata {
        fs::copy(source, destination)
            .map_err(|e| AppError::io("Failed copying image file", e))?;
        return Ok(());
    }

    let raw = fs::read(source).map_err(|e| AppError::io("Failed reading source PNG", e))?;
    let (clean, _, _) = reencode_png(&raw, None)?;
    fs::write(destination, clean)
        .map_err(|e| AppError::io("Failed writing stripped PNG copy", e))?;
    Ok(())
}

fn reencode_png(raw_png: &[u8], parameters_text: Option<&str>) -> AppResult<(Vec<u8>, u32, u32)> {
    let decoder = Decoder::new(Cursor::new(raw_png));
    let mut reader = decoder
        .read_info()
        .map_err(|e| AppError::invalid_input("Invalid PNG image", format!("Decode failed: {e}")))?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| AppError::invalid_input("Invalid PNG frame", format!("Read failed: {e}")))?;
    let bytes = &buf[..info.buffer_size()];

    let mut out = Vec::with_capacity(raw_png.len() + 512);
    {
        let writer = BufWriter::new(&mut out);
        let mut encoder = Encoder::new(writer, info.width, info.height);
        encoder.set_color(info.color_type);
        encoder.set_depth(info.bit_depth);

        if let Some(params) = parameters_text {
            encoder
                .add_text_chunk("parameters".to_string(), params.to_string())
                .map_err(|e| {
                    AppError::invalid_input(
                        "PNGInfo encoding failed",
                        format!("Could not embed parameters chunk: {e}"),
                    )
                })?;
        }

        let mut png_writer = encoder
            .write_header()
            .map_err(|e| AppError::invalid_input("PNG header write failed", e.to_string()))?;
        png_writer
            .write_image_data(bytes)
            .map_err(|e| AppError::invalid_input("PNG pixel write failed", e.to_string()))?;
    }

    Ok((out, info.width, info.height))
}

#[allow(dead_code)]
pub fn read_pnginfo_parameters(path: &Path) -> AppResult<Option<String>> {
    let file = File::open(path).map_err(|e| AppError::io("Failed opening PNG file", e))?;
    let decoder = Decoder::new(file);
    let reader = decoder
        .read_info()
        .map_err(|e| AppError::invalid_input("PNG decode failed", e.to_string()))?;
    let info = reader.info();
    for chunk in &info.uncompressed_latin1_text {
        if chunk.keyword.eq_ignore_ascii_case("parameters") {
            return Ok(Some(chunk.text.clone()));
        }
    }
    for chunk in &info.utf8_text {
        if chunk.keyword.eq_ignore_ascii_case("parameters") {
            if let Ok(text) = chunk.get_text() {
                return Ok(Some(text));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_pnginfo_and_strips_cleanly() {
        let mut raw = Vec::new();
        {
            let mut enc = Encoder::new(BufWriter::new(&mut raw), 2, 2);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255])
                .unwrap();
        }
        let params = format_a1111_parameters(
            "a quiet studio desk",
            "blurry",
            25,
            "DPM++ 2M",
            "Karras",
            6.0,
            42,
            1024,
            1024,
            Some("abcdef123456"),
            "test.safetensors",
            None,
            Some(2),
            Some("Forge"),
        );
        let (with_meta, w, h) = reencode_png(&raw, Some(&params)).unwrap();
        assert_eq!((w, h), (2, 2));

        let tmp = std::env::temp_dir().join("aether_pnginfo_test.png");
        fs::write(&tmp, &with_meta).unwrap();
        let read_back = read_pnginfo_parameters(&tmp).unwrap().unwrap();
        assert!(read_back.contains("a quiet studio desk"));
        assert!(read_back.contains("Seed: 42"));

        let stripped_path = std::env::temp_dir().join("aether_pnginfo_stripped.png");
        export_png_copy(&tmp, &stripped_path, true).unwrap();
        assert!(read_pnginfo_parameters(&stripped_path).unwrap().is_none());

        let _ = fs::remove_file(&tmp);
        let _ = fs::remove_file(&stripped_path);
    }
}
