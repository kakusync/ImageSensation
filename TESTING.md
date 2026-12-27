# Aether Studio — Testing Notes

## Verified Automated Results (Milestone 1)
- `npm run build` (`tsc --noEmit && vite build`): **PASSED** (0 TypeScript errors; bundled offline `@fontsource/inter` & `@fontsource/jetbrains-mono` into `dist/assets/`).
- `npm run test:frontend` (`vitest run`): **PASSED** (`4/4` tests in `src/lib/utils.test.ts`).
- `cargo test --manifest-path src-tauri/Cargo.toml`: **PASSED** (`8/8` Rust unit tests in `aether_studio_lib`).

## Automated Test Suites
- **Rust unit tests (`npm run test:rust`):**
  - `paths::tests` — filename sanitization and strict loopback URL enforcement
  - `logger::tests` — bearer token and Windows username redaction
  - `db::tests` — SQLite migration v1 and zero-model clean boot
  - `safetensors::tests` — synthetic SDXL `.safetensors` binary header parsing (independent of filename) and `.ckpt` pickle warning detection
  - `pnginfo::tests` — lossless A1111/Forge `parameters` `tEXt` chunk round-trip and metadata-stripping export
  - `backend::forge::tests` — CUDA/PyTorch OOM signature detection
- **Frontend tests (`npm run test:frontend`):**
  - `src/lib/utils.test.ts` — byte/MiB formatting, token estimate, SDXL/SD1.5 presets, heuristic VRAM warnings
- **Typecheck & bundle (`npm run build`):** `tsc --noEmit` + Vite production build

## Manual Local Verification Checklist (RTX 3080 + Forge / Forge Neo)
1. Launch `npm run tauri:dev` on Windows 11 x64 and confirm `0` bundled models + First-Run Onboarding appears.
2. Confirm `Settings > Performance & Hardware` detects RTX 3080 Laptop GPU (8 GB VRAM), CUDA version, FP16/BF16 native (no native FP8 Tensor Cores), CPU, RAM, and recommends `Balanced 8GB`.
3. Confirm bottom telemetry bar reports real NVML GPU %, VRAM used/total, and RAM (no fabricated values).
4. Start WebUI Forge or Forge Neo with `--api --nowebui --port 7860`, click `Connect`, verify flavor/capabilities populate cleanly, and confirm `Unload Model / Free VRAM` succeeds and drops VRAM usage.
5. Test managed launch with verified paths while Forge is closed; close Aether Studio and verify no orphan `python.exe` process remains holding VRAM.
6. Register an existing model folder in `Library`, run `Scan Folders`, confirm `.safetensors` architecture classification matches header metadata and `.ckpt` files show `Pickle risk`.
7. Test real `txt2img` generation at `1024×1024` (SDXL) and `512×512` (SD 1.5), live progress/cancel, output PNG saved to disk, restorable PNGInfo `parameters` chunk, and `Gallery` + `Save Copy` (with and without metadata stripping).
8. Test `Settings > Security & Credentials`: save a dummy test token, confirm `settings.json`/SQLite/logs contain zero token text, confirm Win32 Credential Manager holds `AetherStudio::civitai_api_token`, then remove it.
9. Test plain browser sandbox (`npm run dev` opened in Chrome/Edge) and verify persistent `PREVIEW / MOCK MODE — NO LOCAL GPU OR BACKEND CONNECTED` banner with `--` telemetry.
