import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "--";
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const value = bytes / Math.pow(1024, i);
  return `${value >= 10 || i === 0 ? value.toFixed(1) : value.toFixed(2)} ${units[i]}`;
}

export function formatMib(mib: number | null | undefined): string {
  if (mib === null || mib === undefined || !Number.isFinite(mib)) return "--";
  if (mib >= 1024) return `${(mib / 1024).toFixed(1)} GB`;
  return `${Math.round(mib)} MB`;
}

export function formatDurationMs(ms: number): string {
  if (!Number.isFinite(ms) || ms < 0) return "--";
  if (ms < 1000) return `${Math.round(ms)} ms`;
  return `${(ms / 1000).toFixed(1)} s`;
}

/** Rough client-side CLIP token estimate (~0.75 words/token + punctuation). */
export function estimateTokenCount(text: string): number {
  const trimmed = text.trim();
  if (!trimmed) return 0;
  const parts = trimmed.match(/[\w]+|[^\s\w]/g);
  return parts ? parts.length : 0;
}

export interface AspectPreset {
  label: string;
  ratio: string;
  width: number;
  height: number;
}

export const SDXL_ASPECT_PRESETS: AspectPreset[] = [
  { label: "1:1", ratio: "1:1", width: 1024, height: 1024 },
  { label: "2:3", ratio: "2:3", width: 832, height: 1216 },
  { label: "3:2", ratio: "3:2", width: 1216, height: 832 },
  { label: "3:4", ratio: "3:4", width: 896, height: 1152 },
  { label: "4:3", ratio: "4:3", width: 1152, height: 896 },
  { label: "9:16", ratio: "9:16", width: 768, height: 1344 },
  { label: "16:9", ratio: "16:9", width: 1344, height: 768 },
  { label: "21:9", ratio: "21:9", width: 1536, height: 640 },
];

export const SD15_ASPECT_PRESETS: AspectPreset[] = [
  { label: "1:1", ratio: "1:1", width: 512, height: 512 },
  { label: "2:3", ratio: "2:3", width: 512, height: 768 },
  { label: "3:2", ratio: "3:2", width: 768, height: 512 },
  { label: "3:4", ratio: "3:4", width: 576, height: 768 },
  { label: "4:3", ratio: "4:3", width: 768, height: 576 },
  { label: "9:16", ratio: "9:16", width: 512, height: 912 },
  { label: "16:9", ratio: "16:9", width: 912, height: 512 },
];

/**
 * Heuristic VRAM estimator (explicitly labeled as an estimate, never a guarantee).
 * Uses real free VRAM from NVML when available.
 */
export function estimateVramWarning(params: {
  architecture: string;
  width: number;
  height: number;
  vramFreeMib: number | null | undefined;
  vramTotalMib: number | null | undefined;
}): { level: "ok" | "warn" | "high" | "unknown"; label: string; detail: string } {
  const { architecture, width, height, vramFreeMib, vramTotalMib } = params;
  const megapixels = (width * height) / 1_000_000;
  const isSdxlFamily =
    architecture === "SDXL" || architecture === "Pony" || architecture === "Illustrious";
  const isFlux = architecture === "FLUX";

  // Conservative rough estimates (GiB) including model weights + latent + activation + VAE decode headroom
  const estimatedGib = isFlux
    ? 9.5 + megapixels * 1.4
    : isSdxlFamily
      ? 5.4 + megapixels * 1.25
      : 2.3 + megapixels * 1.0;

  if (vramTotalMib === null || vramTotalMib === undefined) {
    return {
      level: "unknown",
      label: `~${estimatedGib.toFixed(1)} GB est.`,
      detail: "Heuristic estimate only — NVML VRAM readout unavailable.",
    };
  }

  const budgetGib = (vramFreeMib ?? vramTotalMib * 0.85) / 1024;
  if (isFlux && vramTotalMib <= 9000) {
    return {
      level: "high",
      label: `~${estimatedGib.toFixed(1)} GB est.`,
      detail: "FLUX.1 requires FP8/NF4 + T5 offload on 8 GB GPUs (experimental, Milestone 4).",
    };
  }
  if (estimatedGib > budgetGib * 0.95) {
    return {
      level: "high",
      label: `~${estimatedGib.toFixed(1)} GB est.`,
      detail: `Heuristic estimate approaches or exceeds ${budgetGib.toFixed(1)} GB free VRAM. Keep VAE tiling enabled or use Low VRAM profile.`,
    };
  }
  if (estimatedGib > budgetGib * 0.78) {
    return {
      level: "warn",
      label: `~${estimatedGib.toFixed(1)} GB est.`,
      detail: `Moderate headroom against ${budgetGib.toFixed(1)} GB free VRAM (Windows DWM uses ~0.6–1.2 GB).`,
    };
  }
  return {
    level: "ok",
    label: `~${estimatedGib.toFixed(1)} GB est.`,
    detail: `Heuristic estimate fits comfortably in ${budgetGib.toFixed(1)} GB currently free VRAM.`,
  };
}
