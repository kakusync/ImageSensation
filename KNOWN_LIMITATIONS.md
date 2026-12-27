# Aether Studio — Known Limitations (Milestone 1)

1. **Milestone 1 scope boundary:** Civitai / Civitai Red browsing (`Explore`), SHA-256 download manager, Smart Dependency Advisor, `img2img`, Hires Fix, LoRA Stack UI, persistent multi-job Queue, Gallery comparison, drag-and-drop PNGInfo restoration, Storage Analyzer, OOM recovery modal, `Ctrl+K` Command Palette, Inpainting, ControlNet, FLUX.1, Ollama, and Diffusers backend are intentionally deferred to Milestones 2–4.
2. **Backend dependency:** Actual image generation requires a locally installed WebUI Forge or Forge Neo running on `127.0.0.1` (either started manually or launched via verified Managed Launch paths).
3. **Approximate token counter:** The Prompt Editor shows an approximate client-side token count (`~tok`), not the exact CLIP BPE tokenizer output.
4. **On-demand SHA-256 for large files:** During directory scans, full SHA-256 hashing runs automatically only for files ≤ 150 MB to keep scans responsive; larger checkpoints can be hashed on demand in `Library`.
5. **External drive hashing:** Disconnected external drives preserve SQLite records as `Unavailable`, but hashing/opening files requires reconnecting the drive.
6. **Non-Windows platforms:** Windows Credential Manager (`windows-sys`) and `nvml.dll` loading are Windows-only; non-Windows builds fall back to `Unavailable` status cleanly.
7. **Heuristic VRAM estimates:** Pre-run VRAM badges in `Create` are conservative estimates, not guaranteed memory limits. Always leave headroom for Windows DWM (~0.6–1.2 GB).
8. **Forge Neo CLI variability:** Depending on the exact Forge Neo commit/build, certain routes (`/sdapi/v1/unload-checkpoint`, `/sdapi/v1/server-kill`, `/sdapi/v1/memory`) may behave differently; runtime capability checks handle missing endpoints gracefully.
9. **Stock WebUI Forge Pydantic v2 `/sdapi/v1/sd-models` HTTP 500:** Verified locally against `C:\Users\Administrator\Desktop\ai\forge` — Forge's `/sdapi/v1/sd-models` throws `ResponseValidationError: Field required: 'config'`. Aether Studio works around this automatically without modifying Forge by falling back to `/sdapi/v1/options` plus indexed `Library` checkpoints.
