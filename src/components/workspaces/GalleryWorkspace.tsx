import * as React from "react";
import {
  Copy,
  FolderOpen,
  Images,
  RotateCcw,
  Save,
  Trash2,
} from "lucide-react";
import { Badge, Button, Panel, Switch } from "@/components/ui/primitives";
import { ipc, resolveLocalImageUrl } from "@/lib/ipc";
import { cn, formatDurationMs } from "@/lib/utils";
import type { GenerationRecord } from "@/types/aether";

interface GalleryWorkspaceProps {
  generations: GenerationRecord[];
  defaultStripMetadata: boolean;
  onReuse: (gen: GenerationRecord) => void;
  onDelete: (generationId: string, deleteFile: boolean) => void;
  onNotify: (level: "info" | "success" | "warning", text: string) => void;
  onError: (err: unknown) => void;
}

export function GalleryWorkspace({
  generations,
  defaultStripMetadata,
  onReuse,
  onDelete,
  onNotify,
  onError,
}: GalleryWorkspaceProps) {
  const [selectedId, setSelectedId] = React.useState<string | null>(
    generations[0]?.id ?? null,
  );
  const [stripOnExport, setStripOnExport] = React.useState(defaultStripMetadata);

  const selected = React.useMemo(() => {
    if (generations.length === 0) return null;
    return generations.find((g) => g.id === selectedId) ?? generations[0];
  }, [generations, selectedId]);

  const handleSaveCopy = async (gen: GenerationRecord) => {
    try {
      const target = await ipc.pickSavePath(gen.fileName, [
        { name: "PNG Image", extensions: ["png"] },
      ]);
      if (!target) return;
      await ipc.exportGenerationCopy(gen.imageId, target, stripOnExport);
      onNotify(
        "success",
        stripOnExport ? "Exported metadata-stripped PNG copy." : "Exported PNG copy with PNGInfo.",
      );
    } catch (err) {
      onError(err);
    }
  };

  return (
    <div className="flex h-full min-h-0 flex-col overflow-hidden">
      <header className="flex shrink-0 items-center justify-between border-b border-border bg-sidebar/50 px-5 py-3">
        <div>
          <h1 className="text-sm font-semibold text-text-primary">
            Gallery{" "}
            <span className="ml-1.5 font-mono text-xs font-normal text-text-muted">
              ({generations.length})
            </span>
          </h1>
          <p className="text-[11px] text-text-secondary">
            Real generated outputs stored on disk and indexed in SQLite (no image binaries stored inside SQLite).
          </p>
        </div>
        <span className="text-[10.5px] text-text-muted">
          Before/after compare &amp; drag-and-drop PNGInfo recovery arrive in Milestone 3.
        </span>
      </header>

      {generations.length === 0 ? (
        <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 text-center">
          <div className="flex h-11 w-11 items-center justify-center rounded-lg border border-border bg-surface text-text-muted">
            <Images className="h-5 w-5" />
          </div>
          <div className="text-sm font-medium text-text-primary">No saved generations yet</div>
          <p className="max-w-sm text-xs text-text-secondary">
            Images generated in Create are saved as PNG files with embedded A1111/Forge PNGInfo chunks and listed here.
          </p>
        </div>
      ) : (
        <div className="flex min-h-0 flex-1 overflow-hidden">
          {/* Grid */}
          <div className="flex-1 overflow-y-auto p-4">
            <div className="grid grid-cols-[repeat(auto-fill,minmax(170px,1fr))] gap-3">
              {generations.map((g) => {
                const url = resolveLocalImageUrl(g.filePath);
                const active = selected?.id === g.id;
                return (
                  <button
                    key={g.id}
                    type="button"
                    onClick={() => setSelectedId(g.id)}
                    className={cn(
                      "group overflow-hidden rounded-lg border bg-surface text-left transition-colors",
                      active
                        ? "border-accent ring-1 ring-accent"
                        : "border-border hover:border-border-active",
                    )}
                  >
                    <div className="aspect-square w-full overflow-hidden bg-canvas">
                      {url && g.fileExists ? (
                        <img
                          src={url}
                          alt={g.fileName}
                          loading="lazy"
                          className="h-full w-full object-cover"
                        />
                      ) : (
                        <div className="flex h-full items-center justify-center text-[11px] text-text-muted">
                          File missing
                        </div>
                      )}
                    </div>
                    <div className="p-2">
                      <div className="truncate font-mono text-[10.5px] text-text-primary">
                        {g.fileName}
                      </div>
                      <div className="mt-0.5 flex items-center justify-between font-mono text-[10px] text-text-muted">
                        <span>
                          {g.width}×{g.height}
                        </span>
                        <span>{g.seed}</span>
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Inspector Drawer */}
          {selected && (
            <aside className="flex w-[340px] shrink-0 flex-col border-l border-border bg-surface">
              <div className="flex-1 space-y-3 overflow-y-auto p-4">
                <div className="overflow-hidden rounded-lg border border-border bg-canvas">
                  {resolveLocalImageUrl(selected.filePath) && selected.fileExists ? (
                    <img
                      src={resolveLocalImageUrl(selected.filePath)!}
                      alt={selected.fileName}
                      className="max-h-64 w-full object-contain"
                    />
                  ) : (
                    <div className="flex h-40 items-center justify-center text-xs text-text-muted">
                      File missing on disk
                    </div>
                  )}
                </div>

                <div className="space-y-1">
                  <div className="font-mono text-xs font-medium text-text-primary break-all">
                    {selected.fileName}
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    <Badge tone="neutral" className="font-mono">
                      {selected.width}×{selected.height}
                    </Badge>
                    <Badge tone="accent">{selected.architecture}</Badge>
                    <Badge tone="neutral" className="font-mono">
                      {formatDurationMs(selected.generationTimeMs)}
                    </Badge>
                  </div>
                </div>

                <Panel className="space-y-2 p-3 text-[11px]">
                  <div className="grid grid-cols-2 gap-2 font-mono">
                    <div>
                      <div className="font-sans text-[10px] text-text-muted">Sampler</div>
                      <div className="truncate text-text-primary">{selected.sampler}</div>
                    </div>
                    <div>
                      <div className="font-sans text-[10px] text-text-muted">Scheduler</div>
                      <div className="truncate text-text-primary">{selected.scheduler}</div>
                    </div>
                    <div>
                      <div className="font-sans text-[10px] text-text-muted">Steps / CFG</div>
                      <div className="text-text-primary">
                        {selected.steps} / {selected.cfgScale}
                      </div>
                    </div>
                    <div>
                      <div className="font-sans text-[10px] text-text-muted">Seed</div>
                      <div className="text-text-primary">{selected.seed}</div>
                    </div>
                  </div>
                  <div>
                    <div className="text-[10px] text-text-muted">Checkpoint</div>
                    <div className="truncate font-mono text-text-primary">
                      {selected.checkpointName}
                    </div>
                  </div>
                </Panel>

                <div className="space-y-1">
                  <div className="text-[10.5px] font-medium text-text-secondary">
                    Embedded PNGInfo (`parameters` chunk)
                  </div>
                  <pre className="max-h-40 overflow-auto whitespace-pre-wrap rounded-md border border-border bg-canvas p-2.5 font-mono text-[10px] text-text-secondary">
                    {selected.pnginfoText || "(empty)"}
                  </pre>
                </div>

                <div className="flex items-center justify-between rounded-md border border-border bg-surface-elevated/50 px-3 py-2 text-[11px]">
                  <span className="text-text-secondary">Strip metadata on export</span>
                  <Switch
                    checked={stripOnExport}
                    onCheckedChange={setStripOnExport}
                  />
                </div>
              </div>

              <div className="space-y-2 border-t border-border p-3">
                <div className="grid grid-cols-2 gap-2">
                  <Button variant="default" size="sm" onClick={() => onReuse(selected)}>
                    <RotateCcw className="h-3.5 w-3.5" />
                    <span>Reuse Settings</span>
                  </Button>
                  <Button
                    variant="secondary"
                    size="sm"
                    disabled={!selected.fileExists}
                    onClick={() => handleSaveCopy(selected)}
                  >
                    <Save className="h-3.5 w-3.5" />
                    <span>Save Copy</span>
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={async () => {
                      await navigator.clipboard.writeText(String(selected.seed)).catch(() => {});
                      onNotify("info", `Copied seed ${selected.seed}.`);
                    }}
                  >
                    <Copy className="h-3.5 w-3.5" />
                    <span>Copy Seed</span>
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={!selected.fileExists}
                    onClick={() => ipc.openInExplorer(selected.filePath).catch(onError)}
                  >
                    <FolderOpen className="h-3.5 w-3.5" />
                    <span>Open Folder</span>
                  </Button>
                </div>
                <Button
                  variant="danger"
                  size="sm"
                  className="w-full"
                  onClick={() => onDelete(selected.id, true)}
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  <span>Delete Output &amp; Record</span>
                </Button>
              </div>
            </aside>
          )}
        </div>
      )}
    </div>
  );
}
