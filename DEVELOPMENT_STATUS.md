# Aether Studio — Development Status

Status tags follow Directive 12.1 strictly:
`Implemented and tested` | `Implemented, locally unverified` | `Partially implemented` | `Experimental` | `Pending` | `Unsupported`

## Milestone 1 Feature Matrix

| Feature / Directive | Status | Notes |
|---|---|---|
| Tauri 2 + React + TypeScript + Vite + Tailwind scaffold | Implemented and tested | `tsc --noEmit`, `vite build`, and debug `cargo build` compiled cleanly. |
| Dark Workstation Design System (`#0D0F13`, `#8B7CF6`, offline Inter + JetBrains Mono) | Implemented, locally unverified | Tokens configured in `tailwind.config.ts` and `src/index.css`. |
| 6-item collapsible Sidebar + Bottom Telemetry Bar | Implemented, locally unverified | `Create`, `Explore`, `Library`, `Gallery`, `Activity`, `Settings`. |
| Isolated Preview Banner (`PREVIEW / MOCK MODE`) | Implemented, locally unverified | Strictly isolated in `src/lib/previewShim.ts`; zero fake telemetry or images. |
| SQLite database + versioned migration v1 + backups | Implemented and tested | 15 relational tables; zero image binaries stored in SQLite. Migration v1 & zero-model boot verified via `cargo test`. |
| Windows Credential Manager / DPAPI token storage | Implemented, locally unverified | Win32 `CredWriteW`/`CredReadW`/`CredDeleteW` via `windows-sys`. |
| Zero-model First-Run Onboarding (3 paths) | Implemented, locally unverified | Forge setup, in-place folder import, Explore readiness. |
| NVML runtime hardware detection + `Balanced 8GB` profile | Implemented, locally unverified | Dynamic `nvml.dll` loader + `sysinfo`; never alters driver/MUX/BIOS. |
| Generation Backend Adapter contract + Forge / Forge Neo `127.0.0.1` adapter | Implemented, locally unverified | Attach-first -> optional `--api --nowebui` in Job Object -> live checks. |
| Real `txt2img` generation, live progress, cancel, `Unload Model / Free VRAM` | Implemented, locally unverified | Requires local WebUI Forge / Forge Neo running to verify end-to-end. |
| Local model folder indexing (in-place) + disconnected drive preservation | Implemented, locally unverified | Never copies files or purges records when drive disconnects. |
| `.safetensors` binary header parser + architecture classifier + pickle warnings | Implemented and tested | Metadata & tensor-shape first; flags `.ckpt`/`.pt`/`.bin` safely. Header parsing & pickle flag unit tests passed. |
| PNGInfo `tEXt` (`parameters`) embedding + strip-on-export + JSON sidecar | Implemented and tested | Lossless `png` crate round-trip & metadata-strip unit tests passed. |
| Rotating redacted logs + Diagnostic Bundle ZIP export | Implemented and tested | Token & Windows username redaction verified via `cargo test`; ZIP export unverified in GUI. |
| `Explore` (Civitai / Civitai Red API, search, detail drawer) | Pending | Scheduled for Milestone 2. |
| Download Manager, SHA-256 verification, `Download & Prepare` / `Download & Use` | Pending | Scheduled for Milestone 2. |
| Intelligent Dependency Advisor + shared dependency pool | Pending | Scheduled for Milestone 2. |
| `img2img`, Hires Fix / tiled upscaling, LoRA Stack, persistent Queue | Pending | Scheduled for Milestone 3. |
| Gallery before/after compare, drag-and-drop PNGInfo recovery, Storage Analyzer, `Ctrl+K`, OOM modal | Pending | Scheduled for Milestone 3. |
| Windows `.exe` installer & portable build verification | Pending | NSIS config prepared in `tauri.conf.json`; full bundle verification in M3 / after local test. |
| Inpainting, ControlNet UI, XYZ Plot, Dynamic Prompts, `FLUX.1`, Ollama, Diffusers backend | Pending | Scheduled for Milestone 4 (`Experimental`). |
