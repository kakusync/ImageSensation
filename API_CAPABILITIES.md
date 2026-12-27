# Aether Studio — API Capabilities

## Generation Backend: WebUI Forge / Forge Neo (`/sdapi/v1/`)
All requests strictly target loopback (`127.0.0.1` / `localhost` / `[::1]`) with proxy disabled.

| Endpoint | Purpose | Verification Method |
|---|---|---|
| `GET /sdapi/v1/options` | Health probe, latency, active checkpoint & VAE | Probed on connect & health polling |
| `GET /openapi.json` | Runtime route verification & flavor detection (`Forge` vs `Forge Neo`) | Inspected once on connect |
| `GET /sdapi/v1/cmd-flags` | Active backend flags readout | Optional probe on connect |
| `GET /sdapi/v1/samplers` | Dynamic sampler list | Populates `Create` Sampler selector |
| `GET /sdapi/v1/schedulers` | Dynamic scheduler list (Forge / Forge Neo) | Populates `Create` Scheduler selector |
| `GET /sdapi/v1/sd-models` | Exposed checkpoints list | Populates `Create` Checkpoint selector |
| `GET /sdapi/v1/loras` | Exposed LoRAs (contract ready for M3 UI) | `list_loras()` adapter method |
| `GET /sdapi/v1/sd-vae` | Exposed VAEs | Populates `Create` Advanced VAE selector |
| `POST /sdapi/v1/refresh-checkpoints` / `refresh-loras` / `refresh-vae` | Refresh backend model index | Triggered via Refresh button |
| `POST /sdapi/v1/options` | On-demand checkpoint switch (`sd_model_checkpoint`) | Only invoked on explicit load/generate |
| `POST /sdapi/v1/unload-checkpoint` | Release VRAM | Triggered by `Unload Model / Free VRAM` button |
| `POST /sdapi/v1/txt2img` | Real image generation (`batch_size = 1`, sequential `batch_count`) | Main `Create` workflow |
| `GET /sdapi/v1/progress?skip_current_image=false` | Real progress, step count, ETA, live preview | Polled every 450 ms during generation |
| `POST /sdapi/v1/interrupt` | Cancel active generation | `Cancel Generation` button |
| `GET /sdapi/v1/memory` | Optional backend VRAM/RAM readout | Capability-checked on connect |
| `POST /sdapi/v1/server-kill` | Graceful managed-server exit | Called on disconnect when supported |
| `GET /controlnet/version` | Capability check only (UI deferred to M4) | Never exposes UI unless confirmed |
| `GET /adetailer/v1/ad_model` | Capability check only (UI deferred to M4) | Never exposes UI unless confirmed |

## Civitai / Civitai Red API (Milestone 2 — Pending)
- Not called in Milestone 1.
- Credential Manager slots (`civitai_api_token`, `civitai_red_api_token`) are ready for Milestone 2.
