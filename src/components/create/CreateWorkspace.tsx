import * as React from "react";
import * as Accordion from "@radix-ui/react-accordion";
import * as Popover from "@radix-ui/react-popover";
import {
  AlertTriangle,
  ArrowLeftRight,
  ChevronDown,
  Copy,
  Dices,
  FolderOpen,
  Lock,
  Maximize2,
  Minimize2,
  RefreshCw,
  RotateCcw,
  Save,
  Search,
  Sparkles,
  Square,
  Unlock,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { PromptEditor } from "@/components/create/PromptEditor";
import {
  Badge,
  Button,
  Input,
  Label,
  Slider,
  Switch,
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/primitives";
import {
  cn,
  estimateVramWarning,
  formatBytes,
  formatDurationMs,
  SD15_ASPECT_PRESETS,
  SDXL_ASPECT_PRESETS,
} from "@/lib/utils";
import { ipc, resolveLocalImageUrl } from "@/lib/ipc";
import type {
  BackendCapabilities,
  BackendHealth,
  BackendModelItem,
  BackendVaeItem,
  GenerationProgress,
  GenerationRecord,
  HardwareSnapshot,
  LocalModelRecord,
} from "@/types/aether";
import type { PromptDraft } from "@/store/useAetherStore";

interface CreateWorkspaceProps {
  draft: PromptDraft;
  health: BackendHealth | undefined;
  capabilities: BackendCapabilities | undefined;
  hardware: HardwareSnapshot | undefined;
  backendModels: BackendModelItem[];
  backendVaes: BackendVaeItem[];
  localModels: LocalModelRecord[];
  generations: GenerationRecord[];
  selectedGenerationId: string | null;
  isGenerating: boolean;
  liveProgress: GenerationProgress | null;
  promptHistory: string[];
  canUndo: boolean;
  canRedo: boolean;
  stripMetadataOnExport: boolean;
  onUpdateDraft: (patch: Partial<PromptDraft>) => void;
  onPromptChange: (next: string) => void;
  onUndo: () => void;
  onRedo: () => void;
  onSelectHistory: (p: string) => void;
  onGenerate: () => void;
  onCancel: () => void;
  onRefreshModels: () => void;
  onSelectGeneration: (id: string) => void;
  onReuseGeneration: (gen: GenerationRecord) => void;
  onOpenBackendSettings: () => void;
  onOpenLibrary: () => void;
  onNotify: (level: "info" | "success" | "warning", text: string) => void;
  onError: (err: unknown) => void;
}

const DEFAULT_SAMPLERS = ["DPM++ 2M", "Euler a", "Euler", "DPM++ SDE", "DDIM"];
const DEFAULT_SCHEDULERS = ["Karras", "Automatic", "Exponential", "SGM Uniform", "Simple"];

export function CreateWorkspace({
  draft,
  health,
  capabilities,
  hardware,
  backendModels,
  backendVaes,
  localModels,
  generations,
  selectedGenerationId,
  isGenerating,
  liveProgress,
  promptHistory,
  canUndo,
  canRedo,
  stripMetadataOnExport,
  onUpdateDraft,
  onPromptChange,
  onUndo,
  onRedo,
  onSelectHistory,
  onGenerate,
  onCancel,
  onRefreshModels,
  onSelectGeneration,
  onReuseGeneration,
  onOpenBackendSettings,
  onOpenLibrary,
  onNotify,
  onError,
}: CreateWorkspaceProps) {
  const [ckptOpen, setCkptOpen] = React.useState(false);
  const [ckptQuery, setCkptQuery] = React.useState("");
  const [zoom, setZoom] = React.useState<"fit" | number>("fit");
  const [pan, setPan] = React.useState({ x: 0, y: 0 });
  const [dragging, setDragging] = React.useState<{ sx: number; sy: number; ox: number; oy: number } | null>(null);
  const [isFullscreen, setIsFullscreen] = React.useState(false);
  const previewContainerRef = React.useRef<HTMLDivElement>(null);

  const connected = !!health?.connected;

  // Match local metadata by filename/title so architecture & pickle warnings stay metadata-first
  const checkpointOptions = React.useMemo(() => {
    const localCheckpoints = localModels.filter((m) => m.modelType === "checkpoint" || m.modelType === "unknown");
    const byName = new Map<string, LocalModelRecord>();
    for (const m of localCheckpoints) {
      byName.set(m.fileName.toLowerCase(), m);
      byName.set(m.name.toLowerCase(), m);
    }

    const items: Array<{
      key: string;
      title: string;
      label: string;
      architecture: string;
      sizeBytes: number | null;
      isPickle: boolean;
      isLoaded: boolean;
      fromBackend: boolean;
    }> = [];

    const activeTitle = health?.activeCheckpoint ?? "";
    for (const bm of backendModels) {
      const baseName = bm.modelName.split(/[\\/]/).pop() ?? bm.modelName;
      const matched =
        byName.get(baseName.toLowerCase()) ??
        byName.get((bm.filename ?? "").split(/[\\/]/).pop()?.toLowerCase() ?? "");
      items.push({
        key: bm.title,
        title: bm.title,
        label: baseName,
        architecture: matched?.architecture ?? bm.architectureHint ?? "Unknown",
        sizeBytes: matched?.fileSizeBytes ?? null,
        isPickle:
          matched?.isPickleWarning ??
          /\.(ckpt|pt|pth|bin)$/i.test(bm.filename ?? bm.title),
        isLoaded: activeTitle === bm.title,
        fromBackend: true,
      });
    }

    // Merge any indexed local checkpoints not already returned by Forge
    // (covers offline browsing and Forge builds where /sdapi/v1/sd-models hits Pydantic v2 HTTP 500)
    const seenLabels = new Set(
      items.flatMap((i) => [i.title.toLowerCase(), i.label.toLowerCase()]),
    );
    for (const m of localModels.filter((x) => x.modelType === "checkpoint")) {
      if (
        seenLabels.has(m.fileName.toLowerCase()) ||
        seenLabels.has(m.name.toLowerCase())
      ) {
        continue;
      }
      items.push({
        key: m.id,
        title: m.fileName,
        label: m.name,
        architecture: m.architecture,
        sizeBytes: m.fileSizeBytes,
        isPickle: m.isPickleWarning,
        isLoaded: activeTitle === m.fileName,
        fromBackend: false,
      });
    }

    const q = ckptQuery.trim().toLowerCase();
    return q ? items.filter((i) => i.label.toLowerCase().includes(q) || i.architecture.toLowerCase().includes(q)) : items;
  }, [backendModels, localModels, health?.activeCheckpoint, ckptQuery]);

  const samplers =
    capabilities && capabilities.samplers.length > 0 ? capabilities.samplers : DEFAULT_SAMPLERS;
  const schedulers =
    capabilities && capabilities.schedulers.length > 0
      ? capabilities.schedulers
      : DEFAULT_SCHEDULERS;

  const isSd15 = draft.checkpointArchitecture === "SD 1.5";
  const aspectPresets = isSd15 ? SD15_ASPECT_PRESETS : SDXL_ASPECT_PRESETS;

  const vramEstimate = estimateVramWarning({
    architecture: draft.checkpointArchitecture,
    width: draft.width,
    height: draft.height,
    vramFreeMib: hardware?.vramFreeMib,
    vramTotalMib: hardware?.vramTotalMib,
  });

  const selectedGen = React.useMemo(() => {
    if (!generations.length) return null;
    if (!selectedGenerationId) return generations[0];
    return generations.find((g) => g.id === selectedGenerationId) ?? generations[0];
  }, [generations, selectedGenerationId]);

  const selectedImgUrl = selectedGen ? resolveLocalImageUrl(selectedGen.filePath) : null;
  const livePreviewUrl = isGenerating ? liveProgress?.currentImageBase64 ?? null : null;
  const displayUrl = livePreviewUrl ?? selectedImgUrl;

  // Fullscreen shortcut `F` when not typing in an input/textarea
  React.useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      if (e.key === "f" || e.key === "F") {
        e.preventDefault();
        setIsFullscreen((prev) => !prev);
      } else if (e.key === "Escape" && isFullscreen) {
        setIsFullscreen(false);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [isFullscreen]);

  const handleDimensionChange = (field: "width" | "height", nextVal: number) => {
    const clamped = Math.max(256, Math.min(2048, Math.round(nextVal / 8) * 8));
    if (draft.aspectLocked && draft.width > 0 && draft.height > 0) {
      const ratio = draft.width / draft.height;
      if (field === "width") {
        const h = Math.max(256, Math.min(2048, Math.round(clamped / ratio / 8) * 8));
        onUpdateDraft({ width: clamped, height: h });
        return;
      }
      const w = Math.max(256, Math.min(2048, Math.round((clamped * ratio) / 8) * 8));
      onUpdateDraft({ width: w, height: clamped });
      return;
    }
    onUpdateDraft({ [field]: clamped });
  };

  const handleSaveCopy = async () => {
    if (!selectedGen) return;
    try {
      const target = await ipc.pickSavePath(selectedGen.fileName, [
        { name: "PNG Image", extensions: ["png"] },
      ]);
      if (!target) return;
      await ipc.exportGenerationCopy(selectedGen.imageId, target, stripMetadataOnExport);
      onNotify(
        "success",
        stripMetadataOnExport
          ? "Saved metadata-stripped PNG copy."
          : "Saved PNG copy with embedded PNGInfo.",
      );
    } catch (err) {
      onError(err);
    }
  };

  const handleCopySeed = async () => {
    if (!selectedGen) return;
    try {
      await navigator.clipboard.writeText(String(selectedGen.seed));
      onNotify("info", `Copied seed ${selectedGen.seed}.`);
    } catch {
      onNotify("warning", `Seed: ${selectedGen.seed}`);
    }
  };

  const handleOpenFolder = async () => {
    if (!selectedGen) return;
    try {
      await ipc.openInExplorer(selectedGen.filePath);
    } catch (err) {
      onError(err);
    }
  };

  const activeCkptLabel = draft.checkpointTitle
    ? draft.checkpointTitle.replace(/\s*\[[a-f0-9]+\]$/i, "").split(/[\\/]/).pop()
    : health?.activeCheckpoint
      ? health.activeCheckpoint.replace(/\s*\[[a-f0-9]+\]$/i, "").split(/[\\/]/).pop()
      : null;

  return (
    <div className="flex h-full min-h-0 w-full overflow-hidden">
      {/* Left Generation Controls Column */}
      {!isFullscreen && (
        <section
          aria-label="Generation controls"
          className="flex h-full w-[370px] shrink-0 flex-col border-r border-border bg-surface"
        >
          <div className="flex-1 space-y-4 overflow-y-auto p-3.5">
            {/* Checkpoint Selector (Never auto-loads into VRAM on inspect!) */}
            <div className="space-y-1.5">
              <div className="flex items-center justify-between">
                <Label>Checkpoint</Label>
                <div className="flex items-center gap-1">
                  <Badge tone="neutral" className="font-mono">
                    {draft.checkpointArchitecture}
                  </Badge>
                  {connected && (
                    <Button
                      variant="ghost"
                      size="iconSm"
                      className="h-6 w-6"
                      onClick={onRefreshModels}
                      title="Refresh models from Forge"
                      aria-label="Refresh models"
                    >
                      <RefreshCw className="h-3 w-3" />
                    </Button>
                  )}
                </div>
              </div>

              <Popover.Root open={ckptOpen} onOpenChange={setCkptOpen}>
                <Popover.Trigger asChild>
                  <button
                    type="button"
                    className="flex h-9 w-full items-center justify-between gap-2 rounded-md border border-border bg-surface-input px-2.5 text-left text-xs text-text-primary transition-colors hover:border-border-active focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-accent"
                  >
                    <span className="truncate font-mono text-[11.5px]">
                      {activeCkptLabel ?? "No checkpoint selected"}
                    </span>
                    <ChevronDown className="h-3.5 w-3.5 shrink-0 text-text-muted" />
                  </button>
                </Popover.Trigger>
                <Popover.Portal>
                  <Popover.Content
                    align="start"
                    sideOffset={4}
                    className="z-50 w-[342px] rounded-lg border border-border bg-surface-elevated p-2 shadow-2xl"
                  >
                    <div className="relative mb-2">
                      <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-text-muted" />
                      <Input
                        value={ckptQuery}
                        onChange={(e) => setCkptQuery(e.target.value)}
                        placeholder="Search checkpoints..."
                        className="pl-8"
                        autoFocus
                      />
                    </div>
                    <div className="mb-1.5 px-1 text-[10px] text-text-muted">
                      Browsing never loads weights into VRAM. Weights load only on Generate.
                    </div>
                    <div className="max-h-60 space-y-1 overflow-y-auto">
                      {checkpointOptions.length === 0 ? (
                        <div className="space-y-2 px-2 py-5 text-center text-[11px] text-text-muted">
                          <div>No checkpoints indexed or exposed by Forge yet.</div>
                          <div className="flex justify-center gap-2">
                            <Button size="sm" variant="secondary" onClick={onOpenLibrary}>
                              Import Folders
                            </Button>
                            {!connected && (
                              <Button size="sm" variant="outline" onClick={onOpenBackendSettings}>
                                Connect Forge
                              </Button>
                            )}
                          </div>
                        </div>
                      ) : (
                        checkpointOptions.map((item) => {
                          const selected = draft.checkpointTitle === item.title;
                          return (
                            <button
                              key={item.key}
                              type="button"
                              onClick={() => {
                                onUpdateDraft({
                                  checkpointTitle: item.title,
                                  checkpointArchitecture:
                                    item.architecture !== "Unknown"
                                      ? item.architecture
                                      : draft.checkpointArchitecture,
                                });
                                setCkptOpen(false);
                              }}
                              className={cn(
                                "flex w-full items-start justify-between gap-2 rounded-md border px-2.5 py-2 text-left transition-colors",
                                selected
                                  ? "border-accent-border bg-accent-subtle"
                                  : "border-transparent hover:border-border hover:bg-surface",
                              )}
                            >
                              <div className="min-w-0">
                                <div className="truncate font-mono text-[11px] font-medium text-text-primary">
                                  {item.label}
                                </div>
                                <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[10px] text-text-muted">
                                  <span>{item.architecture}</span>
                                  {item.sizeBytes !== null && (
                                    <span>· {formatBytes(item.sizeBytes)}</span>
                                  )}
                                  {!item.fromBackend && <span>· Local only</span>}
                                </div>
                              </div>
                              <div className="flex shrink-0 flex-col items-end gap-1">
                                {item.isLoaded && <Badge tone="success">Loaded</Badge>}
                                {item.isPickle && (
                                  <Badge tone="warning">
                                    <AlertTriangle className="h-2.5 w-2.5" />
                                    Pickle
                                  </Badge>
                                )}
                              </div>
                            </button>
                          );
                        })
                      )}
                    </div>
                  </Popover.Content>
                </Popover.Portal>
              </Popover.Root>
            </div>

            {/* Positive Prompt */}
            <PromptEditor
              id="positive-prompt"
              label="Positive Prompt"
              value={draft.prompt}
              onChange={onPromptChange}
              placeholder="Describe the scene, lighting, framing, style... Supports (weight:1.2)"
              minRows={4}
              maxRows={10}
              history={promptHistory}
              canUndo={canUndo}
              canRedo={canRedo}
              onUndo={onUndo}
              onRedo={onRedo}
              onSelectHistory={onSelectHistory}
            />

            {/* Collapsible Negative Prompt */}
            <Accordion.Root type="multiple" defaultValue={[]}>
              <Accordion.Item
                value="negative"
                className="rounded-md border border-border bg-surface-elevated/40"
              >
                <Accordion.Header>
                  <Accordion.Trigger className="group flex w-full items-center justify-between px-2.5 py-2 text-[11px] font-medium text-text-secondary hover:text-text-primary">
                    <span>
                      Negative Prompt{" "}
                      {draft.negativePrompt.trim() && (
                        <span className="ml-1 font-mono text-[10px] text-accent">
                          ({draft.negativePrompt.trim().length} ch)
                        </span>
                      )}
                    </span>
                    <ChevronDown className="h-3.5 w-3.5 text-text-muted transition-transform duration-150 group-data-[state=open]:rotate-180" />
                  </Accordion.Trigger>
                </Accordion.Header>
                <Accordion.Content className="px-2.5 pb-2.5">
                  <PromptEditor
                    id="negative-prompt"
                    label="Exclude"
                    value={draft.negativePrompt}
                    onChange={(next) => onUpdateDraft({ negativePrompt: next })}
                    placeholder="Elements to avoid..."
                    minRows={2}
                    maxRows={6}
                  />
                </Accordion.Content>
              </Accordion.Item>
            </Accordion.Root>

            {/* Architecture-Aware Resolution Presets */}
            <div className="space-y-2">
              <div className="flex items-center justify-between">
                <Label>
                  Aspect &amp; Resolution{" "}
                  <span className="font-normal text-text-muted">
                    ({isSd15 ? "SD 1.5" : "SDXL"} defaults)
                  </span>
                </Label>
                <Tooltip delayDuration={150}>
                  <TooltipTrigger asChild>
                    <span>
                      <Badge
                        tone={
                          vramEstimate.level === "high"
                            ? "error"
                            : vramEstimate.level === "warn"
                              ? "warning"
                              : vramEstimate.level === "ok"
                                ? "success"
                                : "neutral"
                        }
                        className="font-mono"
                      >
                        {vramEstimate.label}
                      </Badge>
                    </span>
                  </TooltipTrigger>
                  <TooltipContent>{vramEstimate.detail}</TooltipContent>
                </Tooltip>
              </div>

              <div className="grid grid-cols-4 gap-1.5">
                {aspectPresets.map((p) => {
                  const active = draft.width === p.width && draft.height === p.height;
                  return (
                    <button
                      key={p.label}
                      type="button"
                      onClick={() => onUpdateDraft({ width: p.width, height: p.height })}
                      className={cn(
                        "flex flex-col items-center rounded-md border py-1 text-center transition-colors",
                        active
                          ? "border-accent-border bg-accent-subtle text-text-primary"
                          : "border-border bg-surface-input text-text-secondary hover:border-border-active hover:text-text-primary",
                      )}
                    >
                      <span className="text-[11px] font-medium">{p.label}</span>
                      <span className="font-mono text-[9px] text-text-muted">
                        {p.width}×{p.height}
                      </span>
                    </button>
                  );
                })}
              </div>

              <div className="flex items-center gap-1.5">
                <div className="flex-1 space-y-1">
                  <span className="text-[10px] text-text-muted">Width</span>
                  <Input
                    type="number"
                    min={256}
                    max={2048}
                    step={8}
                    className="font-mono"
                    value={draft.width}
                    onChange={(e) => handleDimensionChange("width", Number(e.target.value) || 512)}
                  />
                </div>
                <Button
                  type="button"
                  variant="ghost"
                  size="iconSm"
                  className="mt-4"
                  onClick={() => onUpdateDraft({ aspectLocked: !draft.aspectLocked })}
                  title={draft.aspectLocked ? "Unlock aspect ratio" : "Lock aspect ratio"}
                  aria-label="Toggle aspect lock"
                >
                  {draft.aspectLocked ? (
                    <Lock className="h-3.5 w-3.5 text-accent" />
                  ) : (
                    <Unlock className="h-3.5 w-3.5 text-text-muted" />
                  )}
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="iconSm"
                  className="mt-4"
                  onClick={() => onUpdateDraft({ width: draft.height, height: draft.width })}
                  title="Swap width and height"
                  aria-label="Swap dimensions"
                >
                  <ArrowLeftRight className="h-3.5 w-3.5" />
                </Button>
                <div className="flex-1 space-y-1">
                  <span className="text-[10px] text-text-muted">Height</span>
                  <Input
                    type="number"
                    min={256}
                    max={2048}
                    step={8}
                    className="font-mono"
                    value={draft.height}
                    onChange={(e) => handleDimensionChange("height", Number(e.target.value) || 512)}
                  />
                </div>
              </div>
            </div>

            {/* Core Sampling Parameters */}
            <div className="grid grid-cols-2 gap-2.5">
              <div className="space-y-1">
                <Label htmlFor="sampler-select">Sampler</Label>
                <select
                  id="sampler-select"
                  value={draft.sampler}
                  onChange={(e) => onUpdateDraft({ sampler: e.target.value })}
                  className="h-8 w-full rounded-md border border-border bg-surface-input px-2 text-xs text-text-primary focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-accent"
                >
                  {samplers.map((s) => (
                    <option key={s} value={s} className="bg-surface-elevated">
                      {s}
                    </option>
                  ))}
                </select>
              </div>
              <div className="space-y-1">
                <Label htmlFor="scheduler-select">Scheduler</Label>
                <select
                  id="scheduler-select"
                  value={draft.scheduler}
                  onChange={(e) => onUpdateDraft({ scheduler: e.target.value })}
                  className="h-8 w-full rounded-md border border-border bg-surface-input px-2 text-xs text-text-primary focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-accent"
                >
                  {schedulers.map((s) => (
                    <option key={s} value={s} className="bg-surface-elevated">
                      {s}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <Label>Steps</Label>
                  <span className="font-mono text-[11px] text-text-primary">{draft.steps}</span>
                </div>
                <Slider
                  min={1}
                  max={80}
                  step={1}
                  value={[draft.steps]}
                  onValueChange={([v]) => onUpdateDraft({ steps: v })}
                />
              </div>
              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <Label>CFG Scale</Label>
                  <span className="font-mono text-[11px] text-text-primary">
                    {draft.cfgScale.toFixed(1)}
                  </span>
                </div>
                <Slider
                  min={1}
                  max={20}
                  step={0.5}
                  value={[draft.cfgScale]}
                  onValueChange={([v]) => onUpdateDraft({ cfgScale: v })}
                />
              </div>
            </div>

            {/* Seed & Sequential Batch Count */}
            <div className="grid grid-cols-[1fr_92px] gap-2.5">
              <div className="space-y-1">
                <Label htmlFor="seed-input">Seed (-1 random)</Label>
                <div className="flex items-center gap-1">
                  <Input
                    id="seed-input"
                    type="number"
                    className="font-mono"
                    value={draft.seed}
                    onChange={(e) => onUpdateDraft({ seed: Number(e.target.value) })}
                  />
                  <Button
                    type="button"
                    variant="outline"
                    size="icon"
                    title="Randomize seed (-1)"
                    aria-label="Randomize seed"
                    onClick={() => onUpdateDraft({ seed: -1 })}
                  >
                    <Dices className="h-3.5 w-3.5" />
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    size="icon"
                    disabled={!selectedGen}
                    title="Reuse last generated seed"
                    aria-label="Reuse last seed"
                    onClick={() => selectedGen && onUpdateDraft({ seed: selectedGen.seed })}
                  >
                    <RotateCcw className="h-3.5 w-3.5" />
                  </Button>
                </div>
              </div>
              <div className="space-y-1">
                <Label htmlFor="batch-count" title="Batch Size is locked to 1 under Balanced 8GB; runs sequentially">
                  Count (Seq)
                </Label>
                <Input
                  id="batch-count"
                  type="number"
                  min={1}
                  max={16}
                  className="font-mono"
                  value={draft.batchCount}
                  onChange={(e) =>
                    onUpdateDraft({
                      batchCount: Math.max(1, Math.min(16, Number(e.target.value) || 1)),
                    })
                  }
                />
              </div>
            </div>

            {/* Collapsible Advanced Accordion */}
            <Accordion.Root type="multiple" defaultValue={[]}>
              <Accordion.Item
                value="advanced"
                className="rounded-md border border-border bg-surface-elevated/40"
              >
                <Accordion.Header>
                  <Accordion.Trigger className="group flex w-full items-center justify-between px-2.5 py-2 text-[11px] font-medium text-text-secondary hover:text-text-primary">
                    <span>Advanced (VAE, CLIP Skip)</span>
                    <ChevronDown className="h-3.5 w-3.5 text-text-muted transition-transform duration-150 group-data-[state=open]:rotate-180" />
                  </Accordion.Trigger>
                </Accordion.Header>
                <Accordion.Content className="space-y-3 px-2.5 pb-3 pt-1">
                  <div className="space-y-1">
                    <Label htmlFor="vae-override">VAE Override</Label>
                    <select
                      id="vae-override"
                      value={draft.vaeName ?? ""}
                      onChange={(e) =>
                        onUpdateDraft({ vaeName: e.target.value || null })
                      }
                      className="h-8 w-full rounded-md border border-border bg-surface-input px-2 text-xs text-text-primary focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-accent"
                    >
                      <option value="" className="bg-surface-elevated">
                        Automatic (checkpoint default)
                      </option>
                      {backendVaes.map((v) => (
                        <option key={v.modelName} value={v.modelName} className="bg-surface-elevated">
                          {v.modelName}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between">
                      <Label>CLIP Skip (blank = model default)</Label>
                      <span className="font-mono text-[11px] text-text-primary">
                        {draft.clipSkip ?? "Auto"}
                      </span>
                    </div>
                    <div className="flex items-center gap-1.5">
                      {[null, 1, 2, 3, 4].map((v) => (
                        <button
                          key={String(v)}
                          type="button"
                          onClick={() => onUpdateDraft({ clipSkip: v })}
                          className={cn(
                            "flex-1 rounded border py-1 font-mono text-[10.5px] transition-colors",
                            draft.clipSkip === v
                              ? "border-accent-border bg-accent-subtle text-accent-hover"
                              : "border-border bg-surface-input text-text-secondary hover:border-border-active",
                          )}
                        >
                          {v === null ? "Auto" : v}
                        </button>
                      ))}
                    </div>
                  </div>

                  {capabilities?.supportsRestoreFaces && (
                    <div className="flex items-center justify-between pt-1">
                      <Label htmlFor="restore-faces">Restore Faces</Label>
                      <Switch
                        id="restore-faces"
                        checked={draft.restoreFaces}
                        onCheckedChange={(checked) => onUpdateDraft({ restoreFaces: checked })}
                      />
                    </div>
                  )}

                  <div className="rounded border border-border bg-canvas/60 p-2 text-[10px] leading-relaxed text-text-muted">
                    LoRA Stack, Img2Img, and Hires Fix arrive in Milestone 3. ControlNet and ADetailer appear only when confirmed by backend capabilities.
                  </div>
                </Accordion.Content>
              </Accordion.Item>
            </Accordion.Root>
          </div>

          {/* Sticky Primary Action */}
          <div className="shrink-0 border-t border-border bg-surface-elevated/60 p-3">
            {isGenerating ? (
              <Button
                variant="danger"
                size="lg"
                className="w-full"
                onClick={onCancel}
              >
                <Square className="h-3.5 w-3.5 fill-current" />
                <span>Cancel Generation</span>
              </Button>
            ) : (
              <div className="space-y-1.5">
                <Button
                  variant="default"
                  size="lg"
                  className="w-full font-semibold"
                  disabled={!connected}
                  onClick={onGenerate}
                >
                  <Sparkles className="h-4 w-4" />
                  <span>
                    Generate{draft.batchCount > 1 ? ` (${draft.batchCount} sequential)` : ""}
                  </span>
                </Button>
                {!connected && (
                  <div className="flex items-center justify-between text-[10.5px] text-text-muted">
                    <span>Backend offline — connect Forge to generate.</span>
                    <button
                      type="button"
                      onClick={onOpenBackendSettings}
                      className="font-medium text-accent hover:text-accent-hover"
                    >
                      Configure
                    </button>
                  </div>
                )}
              </div>
            )}
          </div>
        </section>
      )}

      {/* Dominant Preview Canvas */}
      <section className="flex min-w-0 flex-1 flex-col bg-canvas">
        {/* Top subtle canvas toolbar */}
        <div className="flex h-10 shrink-0 items-center justify-between border-b border-border bg-sidebar/60 px-3 text-[11px]">
          <div className="flex min-w-0 items-center gap-2 text-text-secondary">
            {selectedGen ? (
              <>
                <span className="truncate font-mono text-text-primary">{selectedGen.fileName}</span>
                <span className="font-mono text-[10px] text-text-muted">
                  {selectedGen.width}×{selectedGen.height}
                </span>
                <span className="font-mono text-[10px] text-text-muted">
                  Seed {selectedGen.seed}
                </span>
                <span className="hidden font-mono text-[10px] text-text-muted md:inline">
                  {formatDurationMs(selectedGen.generationTimeMs)}
                </span>
              </>
            ) : (
              <span className="text-text-muted">txt2img Canvas · Batch Size 1 (Balanced 8GB)</span>
            )}
          </div>

          <div className="flex items-center gap-1">
            <Button
              variant="ghost"
              size="iconSm"
              onClick={() => setZoom((z) => (z === "fit" ? 0.75 : Math.max(0.25, z - 0.25)))}
              title="Zoom out"
              aria-label="Zoom out"
            >
              <ZoomOut className="h-3.5 w-3.5" />
            </Button>
            <Button
              variant="ghost"
              size="sm"
              className="h-7 px-2 font-mono text-[10.5px]"
              onClick={() => {
                setZoom("fit");
                setPan({ x: 0, y: 0 });
              }}
              title="Fit to viewport"
            >
              {zoom === "fit" ? "Fit" : `${Math.round(zoom * 100)}%`}
            </Button>
            <Button
              variant="ghost"
              size="sm"
              className="h-7 px-2 font-mono text-[10.5px]"
              onClick={() => {
                setZoom(1);
                setPan({ x: 0, y: 0 });
              }}
              title="Actual size (1:1)"
            >
              1:1
            </Button>
            <Button
              variant="ghost"
              size="iconSm"
              onClick={() => setZoom((z) => (z === "fit" ? 1.25 : Math.min(4, z + 0.25)))}
              title="Zoom in"
              aria-label="Zoom in"
            >
              <ZoomIn className="h-3.5 w-3.5" />
            </Button>
            <span className="mx-1 h-4 w-px bg-border" />
            <Button
              variant="ghost"
              size="iconSm"
              onClick={() => setIsFullscreen((f) => !f)}
              title={isFullscreen ? "Exit fullscreen (F)" : "Fullscreen preview (F)"}
              aria-label="Toggle fullscreen preview"
            >
              {isFullscreen ? (
                <Minimize2 className="h-3.5 w-3.5" />
              ) : (
                <Maximize2 className="h-3.5 w-3.5" />
              )}
            </Button>
          </div>
        </div>

        {/* Image Stage */}
        <div
          ref={previewContainerRef}
          onMouseDown={(e) => {
            if (zoom === "fit" || !displayUrl) return;
            setDragging({ sx: e.clientX, sy: e.clientY, ox: pan.x, oy: pan.y });
          }}
          onMouseMove={(e) => {
            if (!dragging) return;
            setPan({ x: dragging.ox + (e.clientX - dragging.sx), y: dragging.oy + (e.clientY - dragging.sy) });
          }}
          onMouseUp={() => setDragging(null)}
          onMouseLeave={() => setDragging(null)}
          className={cn(
            "relative flex min-h-0 flex-1 items-center justify-center overflow-hidden p-4",
            zoom !== "fit" && displayUrl ? (dragging ? "cursor-grabbing" : "cursor-grab") : "",
          )}
        >
          {displayUrl ? (
            <img
              src={displayUrl}
              alt={selectedGen ? selectedGen.prompt || "Generated output" : "Live preview"}
              draggable={false}
              style={
                zoom === "fit"
                  ? undefined
                  : {
                      transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`,
                      maxWidth: "none",
                      maxHeight: "none",
                    }
              }
              className={cn(
                "select-none rounded-lg border border-border object-contain",
                zoom === "fit" ? "max-h-full max-w-full" : "",
              )}
            />
          ) : (
            <div className="flex max-w-md flex-col items-center gap-3 rounded-xl border border-dashed border-border bg-surface/40 px-8 py-10 text-center">
              <div className="flex h-11 w-11 items-center justify-center rounded-lg border border-border bg-surface-elevated text-text-muted">
                <Sparkles className="h-5 w-5" />
              </div>
              <div className="space-y-1">
                <h3 className="text-sm font-medium text-text-primary">
                  Ready for local txt2img generation
                </h3>
                <p className="text-xs leading-relaxed text-text-secondary">
                  {connected
                    ? "Enter a prompt and click Generate. Outputs are saved locally with restorable A1111/Forge PNGInfo chunks."
                    : "Connect a running WebUI Forge / Forge Neo instance on 127.0.0.1 to generate real local images on your GPU."}
                </p>
              </div>
              {!connected && (
                <div className="flex items-center gap-2 pt-1">
                  <Button size="sm" variant="default" onClick={onOpenBackendSettings}>
                    Configure Forge Backend
                  </Button>
                  <Button size="sm" variant="secondary" onClick={onOpenLibrary}>
                    Open Local Library
                  </Button>
                </div>
              )}
            </div>
          )}

          {/* Real Generation Progress Overlay */}
          {isGenerating && (
            <div className="absolute bottom-4 left-1/2 w-[360px] max-w-[92%] -translate-x-1/2 rounded-lg border border-border bg-surface-elevated/95 p-3 shadow-2xl">
              <div className="flex items-center justify-between text-[11px]">
                <span className="font-medium text-text-primary">
                  Generating{" "}
                  {liveProgress && liveProgress.batchCount > 1
                    ? `(${liveProgress.batchIndex + 1}/${liveProgress.batchCount})`
                    : ""}
                </span>
                <span className="font-mono text-text-secondary">
                  {liveProgress?.samplingStep !== null &&
                  liveProgress?.samplingStep !== undefined &&
                  liveProgress?.samplingSteps
                    ? `Step ${liveProgress.samplingStep}/${liveProgress.samplingSteps}`
                    : `${Math.round((liveProgress?.progress ?? 0) * 100)}%`}
                </span>
              </div>
              <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-surface-input">
                <div
                  className="h-full bg-accent transition-[width] duration-200"
                  style={{
                    width: `${Math.max(2, Math.min(100, Math.round((liveProgress?.progress ?? 0) * 100)))}%`,
                  }}
                />
              </div>
              <div className="mt-1.5 flex items-center justify-between font-mono text-[10px] text-text-muted">
                <span>
                  {liveProgress?.iterationsPerSec
                    ? `${liveProgress.iterationsPerSec.toFixed(2)} it/s`
                    : "Waiting for step timing..."}
                </span>
                <span>
                  {liveProgress?.etaSeconds !== null && liveProgress?.etaSeconds !== undefined
                    ? `ETA ${liveProgress.etaSeconds.toFixed(1)}s`
                    : "ETA --"}
                </span>
              </div>
            </div>
          )}

          {/* Floating quick actions for real saved outputs */}
          {selectedGen && !isGenerating && (
            <div className="absolute right-4 top-4 flex items-center gap-1 rounded-lg border border-border bg-surface-elevated/95 p-1 shadow-lg">
              <Button variant="ghost" size="sm" onClick={handleSaveCopy}>
                <Save className="h-3.5 w-3.5" />
                <span>Save Copy</span>
              </Button>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => onReuseGeneration(selectedGen)}
              >
                <RotateCcw className="h-3.5 w-3.5" />
                <span>Reuse</span>
              </Button>
              <Button variant="ghost" size="sm" onClick={handleCopySeed}>
                <Copy className="h-3.5 w-3.5" />
                <span>Seed</span>
              </Button>
              <Button variant="ghost" size="sm" onClick={handleOpenFolder}>
                <FolderOpen className="h-3.5 w-3.5" />
                <span>Folder</span>
              </Button>
            </div>
          )}
        </div>

        {/* Recent Generation Thumbnail Strip */}
        <div className="flex h-[76px] shrink-0 items-center gap-2 overflow-x-auto border-t border-border bg-sidebar px-3 py-2">
          {generations.length === 0 ? (
            <span className="text-[11px] text-text-muted">
              Recent local outputs will appear here after your first real generation.
            </span>
          ) : (
            generations.slice(0, 20).map((g) => {
              const url = resolveLocalImageUrl(g.filePath);
              const active = selectedGen?.id === g.id;
              return (
                <button
                  key={g.id}
                  type="button"
                  onClick={() => {
                    onSelectGeneration(g.id);
                    setZoom("fit");
                    setPan({ x: 0, y: 0 });
                  }}
                  title={`${g.fileName} · ${g.width}×${g.height} · seed ${g.seed}`}
                  className={cn(
                    "group relative h-14 w-14 shrink-0 overflow-hidden rounded-md border bg-surface transition-colors",
                    active
                      ? "border-accent ring-1 ring-accent"
                      : "border-border hover:border-border-active",
                  )}
                >
                  {url && g.fileExists ? (
                    <img
                      src={url}
                      alt={g.fileName}
                      className="h-full w-full object-cover"
                    />
                  ) : (
                    <div className="flex h-full w-full items-center justify-center font-mono text-[9px] text-text-muted">
                      Missing
                    </div>
                  )}
                </button>
              );
            })
          )}
        </div>
      </section>
    </div>
  );
}
