# Aether Studio — Project Specification

- **Product Name:** Aether Studio
- **Platform:** Windows 11 x64 desktop application (Tauri 2 + Rust + WebView2)
- **Scope:** Single-user, private, personal, non-commercial, local-first, offline-capable after setup
- **Current Milestone:** Milestone 1 — Foundation & Real Local Generation (`P0`)

## Binding Directives Summary
1. No accounts, login gates, telemetry, external analytics, ads, subscriptions, or cloud generation.
2. Zero preinstalled or bundled checkpoints, LoRAs, VAEs, text encoders, or upscalers; zero auto-download at startup.
3. No silent prompt rewriting, hidden blacklists, cloud moderation, or extra application-level censorship for lawful local generation. Users are responsible for lawful use and complying with applicable model licenses.
4. No fabricated GPU telemetry, fake image generation, stock asset placeholders, or fake timers. Plain browser preview mode is strictly isolated in `src/lib/previewShim.ts` and displays `PREVIEW / MOCK MODE — NO LOCAL GPU OR BACKEND CONNECTED`.
5. Loopback-only (`127.0.0.1` / `localhost`) backend communication by default.
6. Non-intervention rule: never modifies NVIDIA drivers, GPU wattage/TGP, MUX switch, BIOS, or Windows power plans.
7. Reference workstation profile (`Balanced 8GB`: FP16, PyTorch SDPA, Batch Size 1 sequential, VAE tiling/slicing, lazy loading, bounded RAM cache) is selected dynamically from runtime NVML detection — never hardcoded to one machine.

## Milestone Roadmap
- **Milestone 1 (`P0`, Current):** Tauri 2 shell, dark design system, SQLite + migrations, Windows Credential Manager/DPAPI token storage, First-Run Onboarding, NVML hardware detection, `Balanced 8GB` profile, Forge/Forge Neo `127.0.0.1` adapter, `.safetensors` header parser, pickle warnings, local folder indexing, `Create` (`txt2img`), PNGInfo saving, and documentation suite.
- **Milestone 2 (`P0`, Pending):** Official Civitai / Civitai Red API client, cached thumbnails + blur-until-hover, download queue + SHA-256 verification, Smart Dependency Advisor, shared dependency pool, `Download & Prepare` and `Download & Use`.
- **Milestone 3 (`P1`, Pending):** `img2img`, Hires Fix / tiled upscaling, visual LoRA stack + compatibility tiers, persistent Queue + checkpoint grouping, Gallery compare + drag-and-drop PNGInfo recovery, OOM recovery modal, Storage Analyzer, `Ctrl+K` Command Palette, `.exe` installer + portable build verification.
- **Milestone 4 (`P2`, Pending):** Inpainting mask canvas, ControlNet / IP-Adapter, XYZ Plot, Dynamic Prompts, experimental `FLUX.1`, optional local prompt assistant, optional standalone FastAPI/Diffusers backend.
