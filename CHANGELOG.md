# Changelog

## [0.1.0] — Milestone 1 (Foundation & Real Local Generation)
### Added
- Tauri 2 (Rust + Windows WebView2) desktop application scaffold with React, TypeScript, Vite, Tailwind CSS, Radix/shadcn-style primitives, Lucide Icons, Zustand, and TanStack Query.
- Minimalist dark workstation Design System (`#0D0F13` canvas, `#111318` sidebar, `#1B1E26` elevated panels, `#2A2E38` borders, `#8B7CF6` accent) with offline bundled `Inter` and `JetBrains Mono` fonts.
- 6-item collapsible navigation sidebar (`Create`, `Explore`, `Library`, `Gallery`, `Activity`, `Settings`) and compact bottom Hardware/Backend Telemetry Bar with `Unload Model / Free VRAM`.
- Strictly isolated browser preview mode (`src/lib/previewShim.ts`) with persistent `PREVIEW / MOCK MODE — NO LOCAL GPU OR BACKEND CONNECTED` banner.
- SQLite database (`rusqlite` bundled) with WAL mode, foreign keys, versioned migration v1, and `VACUUM INTO` backups.
- Win32 Credential Manager / DPAPI token storage abstraction for Civitai and Civitai Red API keys.
- Zero-model First-Run Onboarding flow with 3 setup paths and concise lawful-use / model-license notice.
- Dynamic `nvml.dll` hardware detector + `sysinfo` CPU/RAM/disk monitor + 6 execution profiles defaulting to `Balanced 8GB` for 8 GB NVIDIA GPUs.
- Unified `GenerationBackend` trait and WebUI Forge / Forge Neo `127.0.0.1` adapter with attach-first discovery, optional headless `--api --nowebui` managed launch inside a Windows Job Object, capability detection, real `txt2img`, live progress/cancel, and clean shutdown on exit.
- In-place local model directory scanner, binary `.safetensors` header parser, metadata-first architecture classifier, pickle format security warnings, and on-demand streaming SHA-256 hashing.
- Lossless A1111/Forge PNGInfo `tEXt` (`parameters`) embedding, optional JSON sidecar, and metadata-stripped copy export.
- Rotating redacted local logger and ZIP diagnostic bundle exporter.
- Complete documentation suite (`PROJECT_SPEC.md`, `DESIGN_SYSTEM.md`, `ARCHITECTURE.md`, `DEVELOPMENT_STATUS.md`, `API_CAPABILITIES.md`, `TESTING.md`, `KNOWN_LIMITATIONS.md`, `CHANGELOG.md`).
