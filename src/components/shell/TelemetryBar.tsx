import { Loader2, Trash2 } from "lucide-react";
import { cn, formatMib } from "@/lib/utils";
import type { BackendHealth, GenerationProgress, HardwareSnapshot } from "@/types/aether";
import { Button, Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/primitives";

interface TelemetryBarProps {
  health: BackendHealth | undefined;
  hardware: HardwareSnapshot | undefined;
  progress: GenerationProgress | null;
  architecture: string;
  isUnloading: boolean;
  onUnloadModel: () => void;
  onOpenBackendSettings: () => void;
}

export function TelemetryBar({
  health,
  hardware,
  progress,
  architecture,
  isUnloading,
  onUnloadModel,
  onOpenBackendSettings,
}: TelemetryBarProps) {
  const connected = !!health?.connected;
  const gpuPct = hardware?.gpuUtilizationPct;
  const vramUsed = hardware?.vramUsedMib;
  const vramTotal = hardware?.vramTotalMib;
  const ramUsed = hardware?.ramUsedMib;
  const ramTotal = hardware?.ramTotalMib;
  const itPerSec = progress?.active ? progress.iterationsPerSec : null;

  const activeCkpt = health?.activeCheckpoint
    ? health.activeCheckpoint.replace(/\s*\[[a-f0-9]+\]$/i, "")
    : null;

  const canUnload = connected && !!activeCkpt && !isUnloading;

  return (
    <footer className="flex h-8 shrink-0 items-center justify-between gap-3 border-t border-border bg-sidebar px-3 text-[11px] text-text-secondary">
      {/* Left: Backend status & active model */}
      <div className="flex min-w-0 items-center gap-3">
        <button
          type="button"
          onClick={onOpenBackendSettings}
          className="flex shrink-0 items-center gap-1.5 rounded px-1 py-0.5 hover:bg-surface-elevated focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-accent"
        >
          <span
            className={cn(
              "h-2 w-2 rounded-full",
              connected ? "bg-status-success" : "bg-text-muted",
            )}
          />
          <span className="font-medium text-text-primary">
            {connected ? health?.flavor || "Forge" : "Offline"}
          </span>
        </button>

        <span className="h-3.5 w-px bg-border" />

        <div className="flex min-w-0 items-center gap-1.5 truncate">
          <span className="text-text-muted">Model:</span>
          <span className="truncate font-mono text-text-primary">
            {activeCkpt ?? "None loaded"}
          </span>
          {activeCkpt && (
            <span className="shrink-0 rounded border border-border bg-surface-elevated px-1 py-0 font-mono text-[10px] text-text-secondary">
              {architecture}
            </span>
          )}
        </div>
      </div>

      {/* Right: Real NVML / backend telemetry + Free VRAM */}
      <div className="flex shrink-0 items-center gap-3 font-mono text-[10.5px]">
        <div className="flex items-center gap-1">
          <span className="text-text-muted">GPU</span>
          <span className="text-text-primary">
            {gpuPct !== null && gpuPct !== undefined ? `${gpuPct}%` : "--"}
          </span>
        </div>

        <div className="flex items-center gap-1">
          <span className="text-text-muted">VRAM</span>
          <span className="text-text-primary">
            {vramTotal !== null && vramTotal !== undefined
              ? `${formatMib(vramUsed)} / ${formatMib(vramTotal)}`
              : "--"}
          </span>
        </div>

        <div className="hidden items-center gap-1 md:flex">
          <span className="text-text-muted">RAM</span>
          <span className="text-text-primary">
            {ramTotal && ramTotal > 0 ? `${formatMib(ramUsed)} / ${formatMib(ramTotal)}` : "--"}
          </span>
        </div>

        <div className="hidden items-center gap-1 sm:flex">
          <span className="text-text-muted">Speed</span>
          <span className="text-text-primary">
            {itPerSec !== null && itPerSec !== undefined ? `${itPerSec.toFixed(2)} it/s` : "--"}
          </span>
        </div>

        <span className="h-3.5 w-px bg-border" />

        <Tooltip delayDuration={200}>
          <TooltipTrigger asChild>
            <span>
              <Button
                variant="outline"
                size="sm"
                className="h-6 px-2 font-sans text-[10.5px]"
                disabled={!canUnload}
                onClick={onUnloadModel}
              >
                {isUnloading ? (
                  <Loader2 className="h-3 w-3 animate-spin" />
                ) : (
                  <Trash2 className="h-3 w-3" />
                )}
                <span>Unload Model / Free VRAM</span>
              </Button>
            </span>
          </TooltipTrigger>
          <TooltipContent side="top">
            {connected
              ? activeCkpt
                ? "Calls /sdapi/v1/unload-checkpoint to release the loaded checkpoint from VRAM."
                : "No checkpoint is currently loaded in Forge VRAM."
              : "Connect a local Forge backend to unload models from VRAM."}
          </TooltipContent>
        </Tooltip>
      </div>
    </footer>
  );
}
