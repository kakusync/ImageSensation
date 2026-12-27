import { AlertTriangle } from "lucide-react";
import { IS_PREVIEW_MODE } from "@/lib/ipc";

export function PreviewBanner() {
  if (!IS_PREVIEW_MODE) return null;
  return (
    <div
      role="alert"
      className="flex h-8 shrink-0 items-center justify-center gap-2 border-b border-status-warning/50 bg-[#2A2008] px-3 text-[11px] font-semibold tracking-wide text-status-warning"
    >
      <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
      <span>PREVIEW / MOCK MODE — NO LOCAL GPU OR BACKEND CONNECTED</span>
      <span className="hidden font-normal text-status-warning/80 sm:inline">
        (Browser sandbox only. No telemetry or image generation is simulated.)
      </span>
    </div>
  );
}
