# Aether Studio — Architecture

## Process & Security Boundaries
Aether Studio uses **Tauri 2** (Rust core + Windows WebView2) with strict least-privilege separation:
- The React renderer has **no** unrestricted filesystem access, **no** shell execution, and **no** direct credential access (`src-tauri/capabilities/default.json` grants only window & dialog permissions).
- All local file previews use Tauri's scoped `asset:` protocol restricted exclusively to the configured `outputs` directory.
- All backend HTTP requests are validated to loopback (`127.0.0.1`, `localhost`, `[::1]`) with `reqwest::Client::no_proxy()`.
- Civitai API tokens are written directly from Rust to **Windows Credential Manager / DPAPI** (`CredWriteW` / `CredReadW` / `CredDeleteW`) and never written to `settings.json`, SQLite, frontend state, URLs, or logs.

## Module Layout

### Rust Core (`src-tauri/src/`)
- `lib.rs` — Tauri bootstrap, scoped asset protocol setup, IPC handler registration, clean `RunEvent::Exit` child-process termination.
- `commands.rs` — Typed IPC command layer bridging UI to core services.
- `error.rs` — Structured `AppError` payload (`code`, `title`, `message`, `workPreserved`, `recoveryActions`, `details`).
- `paths.rs` — App directory init, filename sanitization, path traversal guard, loopback URL validation.
- `logger.rs` — Rotating local logger (`5 MB` × `3` rotated files) + in-memory ring buffer + token/username redaction + redacted diagnostic ZIP bundle export.
- `credentials.rs` — Win32 Credential Manager abstraction (`windows-sys`), returning only masked last-4 hints to the UI.
- `db.rs` — Bundled SQLite with WAL mode, `PRAGMA foreign_keys = ON`, versioned migrations (`schema_migrations`), `VACUUM INTO` backups. Full relational schema (`models`, `model_versions`, `model_files`, `dependencies`, `generations`, `generation_resources`, `images`, `downloads`, `queue_jobs`, `presets`, `collections`, `tags`, `favorites`, `settings`, `model_directories`). Zero image binaries stored in SQLite.
- `hardware.rs` — Runtime dynamic loader for `nvml.dll` via `libloading` + `sysinfo` CPU/RAM/disk monitoring + 6 execution profiles (`automatic`, `balanced_8gb`, `maximum_performance`, `low_vram`, `maximum_quality`, `custom`).
- `safetensors.rs` — Binary `.safetensors` header parser (`u64` LE length + capped JSON header parse), tensor/metadata architecture classifier (`SD 1.5`, `SDXL`, `Pony`, `Illustrious`, `FLUX`, `Unknown`), pickle format detector (`.ckpt`/`.pt`/`.bin`/`.pkl`), streaming SHA-256 hasher.
- `scanner.rs` — In-place directory scanner marking disconnected drives/missing files `Unavailable` without purging SQLite records.
- `pnginfo.rs` — Lossless PNG re-encoder embedding standard A1111/Forge `tEXt` `parameters` chunk, optional JSON sidecar, and metadata-stripped copy export.
- `backend/mod.rs` — Unified `GenerationBackend` trait contract.
- `backend/forge.rs` — WebUI Forge / Forge Neo `127.0.0.1` adapter (probe running instance -> optional headless `--api --nowebui` launch in a Windows Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` -> dynamic capability inspection -> `txt2img` -> progress/it/s -> interrupt -> unload checkpoint -> OOM detection -> clean shutdown).

### Frontend (`src/`)
- `lib/ipc.ts` — Typed Tauri IPC wrapper and `IS_PREVIEW_MODE` gate.
- `lib/previewShim.ts` — Strictly isolated browser sandbox fallback returning honest disconnected / unavailable states.
- `store/useAetherStore.ts` — Zustand client state (active workspace, draft params, undo/redo, session prompt history, errors, notices).
- `components/shell/` — `PreviewBanner`, `Sidebar`, `TelemetryBar`, `ErrorBanner`.
- `components/onboarding/OnboardingModal.tsx` — Zero-model First-Run setup choices.
- `components/create/` — `CreateWorkspace` & syntax-highlighted `PromptEditor`.
- `components/workspaces/` — `ExploreWorkspace`, `LibraryWorkspace`, `GalleryWorkspace`, `ActivityWorkspace`, `SettingsWorkspace`.
