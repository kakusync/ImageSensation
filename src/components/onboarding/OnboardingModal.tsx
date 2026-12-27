import { Compass, Cpu, FolderOpen, Plug, ShieldCheck } from "lucide-react";
import { Badge, Button, Dialog, DialogContent } from "@/components/ui/primitives";
import { formatMib } from "@/lib/utils";
import type { HardwareSnapshot } from "@/types/aether";

interface OnboardingModalProps {
  open: boolean;
  hardware: HardwareSnapshot | undefined;
  lawfulUseNotice: string;
  onConfigureForge: () => void;
  onImportModels: () => void;
  onOpenExplore: () => void;
  onSkipToCreate: () => void;
}

export function OnboardingModal({
  open,
  hardware,
  lawfulUseNotice,
  onConfigureForge,
  onImportModels,
  onOpenExplore,
  onSkipToCreate,
}: OnboardingModalProps) {
  return (
    <Dialog open={open} onOpenChange={(next) => !next && onSkipToCreate()}>
      <DialogContent className="max-w-2xl border-border bg-surface-elevated p-6">
        <div className="space-y-5">
          <div className="space-y-1.5 pr-6">
            <div className="flex items-center gap-2">
              <div className="flex h-7 w-7 items-center justify-center rounded-md border border-accent-border bg-accent-subtle font-mono text-xs font-bold text-accent">
                A
              </div>
              <h2 className="text-lg font-semibold text-text-primary">
                Welcome to Aether Studio
              </h2>
              <Badge tone="neutral">0 models installed</Badge>
            </div>
            <p className="text-xs leading-relaxed text-text-secondary">
              Private, local-first AI image generation workstation for Windows 11. No models are bundled and nothing is downloaded automatically at startup.
            </p>
          </div>

          {/* Detected hardware summary */}
          <div className="rounded-lg border border-border bg-surface p-3">
            <div className="flex items-center gap-2 text-[11px] font-medium text-text-primary">
              <Cpu className="h-3.5 w-3.5 text-accent" />
              <span>Detected Hardware &amp; Default Profile</span>
            </div>
            <div className="mt-2 grid gap-2 text-[11px] sm:grid-cols-3">
              <div>
                <div className="text-text-muted">GPU</div>
                <div className="truncate font-mono text-text-primary">
                  {hardware?.gpuName ?? "Unavailable"}
                </div>
              </div>
              <div>
                <div className="text-text-muted">VRAM (Total / Free)</div>
                <div className="font-mono text-text-primary">
                  {hardware?.vramTotalMib
                    ? `${formatMib(hardware.vramTotalMib)} / ${formatMib(hardware.vramFreeMib)}`
                    : "--"}
                </div>
              </div>
              <div>
                <div className="text-text-muted">Recommended Profile</div>
                <div className="font-mono text-accent-hover">
                  {hardware?.recommendedProfile === "balanced_8gb"
                    ? "Balanced 8GB"
                    : hardware?.recommendedProfile ?? "Balanced 8GB"}
                </div>
              </div>
            </div>
            <p className="mt-2 text-[10.5px] text-text-muted">
              {hardware?.recommendedReason}
            </p>
          </div>

          {/* 3 required first-run paths */}
          <div className="grid gap-3 sm:grid-cols-3">
            <button
              type="button"
              onClick={onConfigureForge}
              className="flex flex-col items-start gap-2 rounded-lg border border-border bg-surface p-3.5 text-left transition-colors hover:border-accent-border hover:bg-[#191D26]"
            >
              <div className="flex h-8 w-8 items-center justify-center rounded-md bg-accent-subtle text-accent">
                <Plug className="h-4 w-4" />
              </div>
              <div className="text-xs font-semibold text-text-primary">
                1. Connect Forge
              </div>
              <p className="text-[11px] leading-snug text-text-secondary">
                Attach to WebUI Forge / Forge Neo on 127.0.0.1 or configure headless launch.
              </p>
            </button>

            <button
              type="button"
              onClick={onImportModels}
              className="flex flex-col items-start gap-2 rounded-lg border border-border bg-surface p-3.5 text-left transition-colors hover:border-accent-border hover:bg-[#191D26]"
            >
              <div className="flex h-8 w-8 items-center justify-center rounded-md bg-status-info/10 text-status-info">
                <FolderOpen className="h-4 w-4" />
              </div>
              <div className="text-xs font-semibold text-text-primary">
                2. Import Local Folders
              </div>
              <p className="text-[11px] leading-snug text-text-secondary">
                Index existing checkpoints, LoRAs, and VAEs in place without copying files.
              </p>
            </button>

            <button
              type="button"
              onClick={onOpenExplore}
              className="flex flex-col items-start gap-2 rounded-lg border border-border bg-surface p-3.5 text-left transition-colors hover:border-accent-border hover:bg-[#191D26]"
            >
              <div className="flex h-8 w-8 items-center justify-center rounded-md bg-status-success/10 text-status-success">
                <Compass className="h-4 w-4" />
              </div>
              <div className="text-xs font-semibold text-text-primary">
                3. Browse Explore
              </div>
              <p className="text-[11px] leading-snug text-text-secondary">
                Civitai API browsing &amp; downloads arrive in Milestone 2; prepare token anytime.
              </p>
            </button>
          </div>

          <div className="flex items-center justify-between gap-3 border-t border-border pt-3">
            <div className="flex items-center gap-1.5 text-[10.5px] text-text-muted">
              <ShieldCheck className="h-3.5 w-3.5 shrink-0 text-text-secondary" />
              <span>{lawfulUseNotice}</span>
            </div>
            <Button variant="ghost" size="sm" onClick={onSkipToCreate}>
              Enter Create
            </Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
}
