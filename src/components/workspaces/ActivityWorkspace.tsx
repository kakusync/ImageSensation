import * as React from "react";
import { Activity, Download, ListOrdered, RefreshCw, ScrollText, Square } from "lucide-react";
import { Badge, Button, Panel } from "@/components/ui/primitives";
import { cn } from "@/lib/utils";
import type { GenerationProgress, LogEntry } from "@/types/aether";

interface ActivityWorkspaceProps {
  tab: "queue" | "downloads" | "logs";
  isGenerating: boolean;
  liveProgress: GenerationProgress | null;
  logs: LogEntry[];
  onTabChange: (t: "queue" | "downloads" | "logs") => void;
  onRefreshLogs: () => void;
  onCancelGeneration: () => void;
  onExportBundle: () => void;
}

export function ActivityWorkspace({
  tab,
  isGenerating,
  liveProgress,
  logs,
  onTabChange,
  onRefreshLogs,
  onCancelGeneration,
  onExportBundle,
}: ActivityWorkspaceProps) {
  const [levelFilter, setLevelFilter] = React.useState<"ALL" | "INFO" | "WARN" | "ERROR">("ALL");

  const filteredLogs = React.useMemo(() => {
    if (levelFilter === "ALL") return logs;
    return logs.filter((l) => l.level === levelFilter);
  }, [logs, levelFilter]);

  return (
    <div className="flex h-full min-h-0 flex-col overflow-hidden">
      <header className="flex shrink-0 items-center justify-between border-b border-border bg-sidebar/50 px-5 py-3">
        <div className="flex items-center gap-4">
          <div className="flex items-center gap-2">
            <Activity className="h-4 w-4 text-accent" />
            <h1 className="text-sm font-semibold text-text-primary">Activity</h1>
          </div>
          <div className="flex items-center gap-1 rounded-md border border-border bg-surface-input p-0.5">
            {(
              [
                { id: "queue", label: "Generation Queue", icon: ListOrdered, badge: isGenerating ? 1 : 0 },
                { id: "downloads", label: "Downloads", icon: Download, badge: 0 },
                { id: "logs", label: "Backend Logs", icon: ScrollText, badge: 0 },
              ] as const
            ).map((item) => {
              const Icon = item.icon;
              const active = tab === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onTabChange(item.id)}
                  className={cn(
                    "flex items-center gap-1.5 rounded px-2.5 py-1 text-[11px] font-medium transition-colors",
                    active
                      ? "bg-surface-elevated text-text-primary"
                      : "text-text-secondary hover:text-text-primary",
                  )}
                >
                  <Icon className="h-3.5 w-3.5" />
                  <span>{item.label}</span>
                  {item.badge > 0 && (
                    <Badge tone="accent" className="px-1 py-0 font-mono">
                      {item.badge}
                    </Badge>
                  )}
                </button>
              );
            })}
          </div>
        </div>
        {tab === "logs" && (
          <div className="flex items-center gap-2">
            <Button variant="ghost" size="sm" onClick={onRefreshLogs}>
              <RefreshCw className="h-3.5 w-3.5" />
              <span>Refresh</span>
            </Button>
            <Button variant="secondary" size="sm" onClick={onExportBundle}>
              Export Diagnostic Bundle
            </Button>
          </div>
        )}
      </header>

      <div className="flex-1 overflow-y-auto p-5">
        {tab === "queue" && (
          <div className="mx-auto max-w-3xl space-y-4">
            {isGenerating ? (
              <Panel className="space-y-3 p-4">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <Badge tone="accent">Running</Badge>
                    <span className="text-xs font-medium text-text-primary">
                      Active txt2img generation
                      {liveProgress && liveProgress.batchCount > 1
                        ? ` (${liveProgress.batchIndex + 1}/${liveProgress.batchCount})`
                        : ""}
                    </span>
                  </div>
                  <Button variant="danger" size="sm" onClick={onCancelGeneration}>
                    <Square className="h-3 w-3 fill-current" />
                    <span>Cancel</span>
                  </Button>
                </div>
                <div className="h-2 w-full overflow-hidden rounded-full bg-surface-input">
                  <div
                    className="h-full bg-accent transition-[width] duration-200"
                    style={{
                      width: `${Math.max(2, Math.min(100, Math.round((liveProgress?.progress ?? 0) * 100)))}%`,
                    }}
                  />
                </div>
                <div className="flex justify-between font-mono text-[11px] text-text-muted">
                  <span>
                    {liveProgress?.samplingStep !== null &&
                    liveProgress?.samplingStep !== undefined &&
                    liveProgress?.samplingSteps
                      ? `Step ${liveProgress.samplingStep} / ${liveProgress.samplingSteps}`
                      : `${Math.round((liveProgress?.progress ?? 0) * 100)}%`}
                  </span>
                  <span>
                    {liveProgress?.iterationsPerSec
                      ? `${liveProgress.iterationsPerSec.toFixed(2)} it/s`
                      : "-- it/s"}
                  </span>
                </div>
              </Panel>
            ) : (
              <Panel className="p-8 text-center">
                <div className="text-sm font-medium text-text-primary">
                  Generation queue is idle
                </div>
                <p className="mx-auto mt-1.5 max-w-md text-xs text-text-secondary">
                  Active txt2img jobs appear here live. Persistent multi-job queue snapshots and checkpoint-grouped scheduling are planned for Milestone 3.
                </p>
              </Panel>
            )}
          </div>
        )}

        {tab === "downloads" && (
          <div className="mx-auto max-w-3xl">
            <Panel className="p-8 text-center">
              <div className="flex items-center justify-center gap-2">
                <span className="text-sm font-medium text-text-primary">No active downloads</span>
                <Badge tone="info">Milestone 2</Badge>
              </div>
              <p className="mx-auto mt-1.5 max-w-md text-xs text-text-secondary">
                The SHA-256 verified download manager (`.part` files, byte-range resume detection, disk-space checks, and dependency resolution) is scheduled for Milestone 2.
              </p>
            </Panel>
          </div>
        )}

        {tab === "logs" && (
          <div className="space-y-3">
            <div className="flex items-center gap-1.5">
              {(["ALL", "INFO", "WARN", "ERROR"] as const).map((lvl) => (
                <button
                  key={lvl}
                  type="button"
                  onClick={() => setLevelFilter(lvl)}
                  className={cn(
                    "rounded border px-2.5 py-1 font-mono text-[10.5px] transition-colors",
                    levelFilter === lvl
                      ? "border-accent-border bg-accent-subtle text-accent-hover"
                      : "border-border bg-surface text-text-secondary hover:text-text-primary",
                  )}
                >
                  {lvl}
                </button>
              ))}
              <span className="ml-auto text-[10.5px] text-text-muted">
                Rotating local logs with automatic token &amp; username redaction
              </span>
            </div>

            <Panel className="overflow-hidden">
              <div className="max-h-[calc(100vh-230px)] overflow-auto bg-canvas p-3 font-mono text-[11px] leading-relaxed">
                {filteredLogs.length === 0 ? (
                  <div className="py-6 text-center text-text-muted">No matching log entries.</div>
                ) : (
                  filteredLogs.map((entry, idx) => (
                    <div key={idx} className="flex gap-2 border-b border-border/40 py-1 last:border-0">
                      <span className="shrink-0 text-text-muted">
                        {entry.timestamp.slice(11, 23)}
                      </span>
                      <span
                        className={cn(
                          "w-11 shrink-0 font-semibold",
                          entry.level === "ERROR"
                            ? "text-status-error"
                            : entry.level === "WARN"
                              ? "text-status-warning"
                              : "text-status-info",
                        )}
                      >
                        {entry.level}
                      </span>
                      <span className="w-24 shrink-0 truncate text-text-secondary">
                        [{entry.source}]
                      </span>
                      <span className="min-w-0 flex-1 whitespace-pre-wrap break-words text-text-primary">
                        {entry.message}
                      </span>
                    </div>
                  ))
                )}
              </div>
            </Panel>
          </div>
        )}
      </div>
    </div>
  );
}
