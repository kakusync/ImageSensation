import * as React from "react";
import {
  AlertTriangle,
  FolderOpen,
  FolderPlus,
  Hash,
  Loader2,
  RefreshCw,
  Search,
  Trash2,
} from "lucide-react";
import { Badge, Button, Input, Panel, Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/primitives";
import { formatBytes } from "@/lib/utils";
import type { LocalModelRecord, ModelDirectory, ScanReport } from "@/types/aether";

interface LibraryWorkspaceProps {
  directories: ModelDirectory[];
  models: LocalModelRecord[];
  isScanning: boolean;
  hashingId: string | null;
  lastScanReport: ScanReport | null;
  onAddDirectory: () => void;
  onRemoveDirectory: (id: string) => void;
  onScan: () => void;
  onComputeHash: (modelId: string) => void;
  onOpenPath: (path: string) => void;
}

const MODEL_TYPES = ["all", "checkpoint", "lora", "lycoris", "vae", "embedding", "controlnet", "upscaler", "unknown"];
const ARCHS = ["all", "SD 1.5", "SDXL", "Pony", "Illustrious", "FLUX", "Unknown"];

export function LibraryWorkspace({
  directories,
  models,
  isScanning,
  hashingId,
  lastScanReport,
  onAddDirectory,
  onRemoveDirectory,
  onScan,
  onComputeHash,
  onOpenPath,
}: LibraryWorkspaceProps) {
  const [query, setQuery] = React.useState("");
  const [typeFilter, setTypeFilter] = React.useState("all");
  const [archFilter, setArchFilter] = React.useState("all");

  const filtered = React.useMemo(() => {
    const q = query.trim().toLowerCase();
    return models.filter((m) => {
      if (typeFilter !== "all" && m.modelType !== typeFilter) return false;
      if (archFilter !== "all" && m.architecture !== archFilter) return false;
      if (!q) return true;
      return (
        m.name.toLowerCase().includes(q) ||
        m.fileName.toLowerCase().includes(q) ||
        m.architecture.toLowerCase().includes(q) ||
        (m.sha256 ?? "").toLowerCase().includes(q)
      );
    });
  }, [models, query, typeFilter, archFilter]);

  return (
    <div className="flex h-full min-h-0 flex-col overflow-hidden">
      {/* Header */}
      <header className="flex shrink-0 flex-wrap items-center justify-between gap-3 border-b border-border bg-sidebar/50 px-5 py-3">
        <div>
          <h1 className="text-sm font-semibold text-text-primary">Local Model Library</h1>
          <p className="text-[11px] text-text-secondary">
            In-place indexing via <span className="font-mono">.safetensors</span> header inspection. External drives stay preserved as <span className="font-medium">Unavailable</span> when disconnected.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button variant="secondary" size="sm" onClick={onAddDirectory}>
            <FolderPlus className="h-3.5 w-3.5" />
            <span>Add Folder</span>
          </Button>
          <Button
            variant="default"
            size="sm"
            disabled={isScanning || directories.length === 0}
            onClick={onScan}
          >
            {isScanning ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <RefreshCw className="h-3.5 w-3.5" />
            )}
            <span>Scan Folders</span>
          </Button>
        </div>
      </header>

      <div className="flex-1 space-y-4 overflow-y-auto p-5">
        {/* Registered Directories */}
        <Panel className="p-3.5">
          <div className="mb-2.5 flex items-center justify-between">
            <h2 className="text-xs font-semibold text-text-primary">
              Indexed Directories ({directories.length})
            </h2>
            {lastScanReport && (
              <span className="font-mono text-[10.5px] text-text-muted">
                Last scan: {lastScanReport.modelsIndexed} indexed · {lastScanReport.pickleWarnings} pickle warnings · {lastScanReport.directoriesUnavailable} unavailable dirs
              </span>
            )}
          </div>

          {directories.length === 0 ? (
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-md border border-dashed border-border bg-canvas/50 px-4 py-4">
              <div className="text-xs text-text-secondary">
                No model folders registered yet. Add an existing WebUI Forge / SD models folder to index in place without copying.
              </div>
              <Button size="sm" variant="secondary" onClick={onAddDirectory}>
                <FolderPlus className="h-3.5 w-3.5" />
                <span>Select Folder</span>
              </Button>
            </div>
          ) : (
            <div className="space-y-1.5">
              {directories.map((dir) => (
                <div
                  key={dir.id}
                  className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-border bg-surface-elevated/50 px-3 py-2 text-xs"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="font-medium text-text-primary">{dir.label}</span>
                      <Badge tone={dir.isAvailable ? "success" : "warning"}>
                        {dir.isAvailable ? "Available" : "Unavailable"}
                      </Badge>
                      <Badge tone="neutral">{dir.modelCount} assets</Badge>
                    </div>
                    <div className="mt-0.5 truncate font-mono text-[10.5px] text-text-muted">
                      {dir.path}
                    </div>
                  </div>
                  <div className="flex items-center gap-1">
                    <Button
                      variant="ghost"
                      size="iconSm"
                      disabled={!dir.isAvailable}
                      onClick={() => onOpenPath(dir.path)}
                      title="Open folder in File Explorer"
                      aria-label="Open folder"
                    >
                      <FolderOpen className="h-3.5 w-3.5" />
                    </Button>
                    <Button
                      variant="ghost"
                      size="iconSm"
                      onClick={() => onRemoveDirectory(dir.id)}
                      title="Stop indexing this folder (files on disk are untouched)"
                      aria-label="Remove directory registration"
                    >
                      <Trash2 className="h-3.5 w-3.5 text-status-error" />
                    </Button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </Panel>

        {/* Filters */}
        <div className="flex flex-wrap items-center gap-2">
          <div className="relative min-w-[220px] flex-1">
            <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-text-muted" />
            <Input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search models, filenames, architecture, or SHA-256..."
              className="pl-8"
            />
          </div>
          <select
            value={typeFilter}
            onChange={(e) => setTypeFilter(e.target.value)}
            aria-label="Filter by model type"
            className="h-8 rounded-md border border-border bg-surface-input px-2.5 text-xs text-text-primary focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-accent"
          >
            {MODEL_TYPES.map((t) => (
              <option key={t} value={t} className="bg-surface-elevated">
                {t === "all" ? "All types" : t}
              </option>
            ))}
          </select>
          <select
            value={archFilter}
            onChange={(e) => setArchFilter(e.target.value)}
            aria-label="Filter by architecture"
            className="h-8 rounded-md border border-border bg-surface-input px-2.5 text-xs text-text-primary focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-accent"
          >
            {ARCHS.map((a) => (
              <option key={a} value={a} className="bg-surface-elevated">
                {a === "all" ? "All architectures" : a}
              </option>
            ))}
          </select>
        </div>

        {/* Model Table */}
        <Panel className="overflow-hidden">
          {filtered.length === 0 ? (
            <div className="px-6 py-12 text-center text-xs text-text-muted">
              {models.length === 0
                ? "0 models indexed. Add a local folder and click Scan Folders to inspect headers."
                : "No indexed models match your current filters."}
            </div>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-border bg-surface-elevated/70 text-[10.5px] uppercase tracking-wider text-text-muted">
                  <tr>
                    <th className="px-3.5 py-2 font-medium">Asset</th>
                    <th className="px-3 py-2 font-medium">Type</th>
                    <th className="px-3 py-2 font-medium">Architecture</th>
                    <th className="px-3 py-2 font-medium">Format</th>
                    <th className="px-3 py-2 font-medium">Size</th>
                    <th className="px-3 py-2 font-medium">SHA-256</th>
                    <th className="px-3 py-2 font-medium text-right">Actions</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border">
                  {filtered.map((m) => (
                    <tr
                      key={m.id}
                      className="transition-colors hover:bg-surface-elevated/40"
                    >
                      <td className="max-w-[320px] px-3.5 py-2.5">
                        <div className="flex items-center gap-2">
                          <span className="truncate font-mono text-[11.5px] font-medium text-text-primary">
                            {m.name}
                          </span>
                          {!m.isAvailable && (
                            <Badge tone="warning">Unavailable</Badge>
                          )}
                          {m.isPickleWarning && (
                            <Tooltip delayDuration={150}>
                              <TooltipTrigger asChild>
                                <span>
                                  <Badge tone="error">
                                    <AlertTriangle className="h-2.5 w-2.5" />
                                    Pickle risk
                                  </Badge>
                                </span>
                              </TooltipTrigger>
                              <TooltipContent>
                                {m.classificationReason} Prefer .safetensors files to avoid arbitrary code execution risks.
                              </TooltipContent>
                            </Tooltip>
                          )}
                        </div>
                        <div className="mt-0.5 truncate font-mono text-[10px] text-text-muted">
                          {m.filePath}
                        </div>
                      </td>
                      <td className="px-3 py-2.5">
                        <Badge tone="neutral">{m.modelType}</Badge>
                      </td>
                      <td className="px-3 py-2.5">
                        <Tooltip delayDuration={150}>
                          <TooltipTrigger asChild>
                            <span>
                              <Badge tone={m.architecture === "Unknown" ? "neutral" : "accent"}>
                                {m.architecture}
                              </Badge>
                            </span>
                          </TooltipTrigger>
                          <TooltipContent>{m.classificationReason}</TooltipContent>
                        </Tooltip>
                      </td>
                      <td className="px-3 py-2.5 font-mono text-[11px] text-text-secondary">
                        {m.format}
                      </td>
                      <td className="px-3 py-2.5 font-mono text-[11px] text-text-secondary">
                        {formatBytes(m.fileSizeBytes)}
                      </td>
                      <td className="px-3 py-2.5 font-mono text-[10.5px] text-text-muted">
                        {m.sha256 ? (
                          <span title={m.sha256}>{m.sha256.slice(0, 12)}…</span>
                        ) : (
                          <Button
                            variant="ghost"
                            size="sm"
                            className="h-6 px-2 text-[10px]"
                            disabled={!m.isAvailable || hashingId === m.id}
                            onClick={() => onComputeHash(m.id)}
                          >
                            {hashingId === m.id ? (
                              <Loader2 className="h-3 w-3 animate-spin" />
                            ) : (
                              <Hash className="h-3 w-3" />
                            )}
                            <span>Hash</span>
                          </Button>
                        )}
                      </td>
                      <td className="px-3 py-2.5 text-right">
                        <Button
                          variant="ghost"
                          size="iconSm"
                          disabled={!m.isAvailable}
                          onClick={() => onOpenPath(m.filePath)}
                          title="Show in File Explorer"
                          aria-label="Show file in File Explorer"
                        >
                          <FolderOpen className="h-3.5 w-3.5" />
                        </Button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </Panel>

        <p className="text-[10.5px] text-text-muted">
          Smart Dependency Advisor (missing VAE/encoder downloads) is planned for Milestone 2; Storage Analyzer cleanup tooling is planned for Milestone 3.
        </p>
      </div>
    </div>
  );
}
