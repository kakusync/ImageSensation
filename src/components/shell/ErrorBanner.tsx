import { AlertCircle, CheckCircle2, X } from "lucide-react";
import type { AppErrorPayload } from "@/types/aether";
import { Button } from "@/components/ui/primitives";

interface ErrorBannerProps {
  error: AppErrorPayload | null;
  onDismiss: () => void;
  onOpenSettings?: () => void;
  onOpenLogs?: () => void;
}

export function ErrorBanner({ error, onDismiss, onOpenSettings, onOpenLogs }: ErrorBannerProps) {
  if (!error) return null;

  return (
    <div
      role="alert"
      className="mx-4 mt-3 shrink-0 rounded-lg border border-status-error/45 bg-[#201316] p-3 text-xs text-text-primary"
    >
      <div className="flex items-start justify-between gap-3">
        <div className="flex items-start gap-2.5">
          <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-status-error" />
          <div className="space-y-1.5">
            <div className="flex flex-wrap items-center gap-2">
              <span className="font-semibold text-status-error">{error.title}</span>
              <span className="rounded bg-surface-input px-1.5 py-0.5 font-mono text-[10px] text-text-muted">
                {error.code}
              </span>
              {error.workPreserved && (
                <span className="inline-flex items-center gap-1 text-[10.5px] text-status-success">
                  <CheckCircle2 className="h-3 w-3" />
                  Work &amp; settings preserved
                </span>
              )}
            </div>
            <p className="text-text-secondary leading-relaxed">{error.message}</p>
            {error.recoveryActions.length > 0 && (
              <ul className="list-disc space-y-0.5 pl-4 text-[11px] text-text-secondary">
                {error.recoveryActions.map((act, i) => (
                  <li key={i}>{act}</li>
                ))}
              </ul>
            )}
            {error.details && (
              <pre className="mt-1.5 max-h-24 overflow-auto rounded border border-border bg-canvas p-2 font-mono text-[10px] text-text-muted">
                {error.details}
              </pre>
            )}
            <div className="flex flex-wrap items-center gap-2 pt-1">
              {onOpenSettings && error.code.includes("BACKEND") && (
                <Button size="sm" variant="secondary" onClick={onOpenSettings}>
                  Open Backend Settings
                </Button>
              )}
              {onOpenLogs && (
                <Button size="sm" variant="ghost" onClick={onOpenLogs}>
                  View Backend Logs
                </Button>
              )}
            </div>
          </div>
        </div>
        <button
          type="button"
          onClick={onDismiss}
          aria-label="Dismiss error"
          className="rounded p-1 text-text-muted hover:bg-surface-elevated hover:text-text-primary"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
    </div>
  );
}
