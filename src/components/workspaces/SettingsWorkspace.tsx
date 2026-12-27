import * as React from "react";
import {
  CheckCircle2,
  Cpu,
  Database,
  Download,
  FolderOpen,
  KeyRound,
  Loader2,
  Plug,
  RefreshCw,
  Search,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import { Badge, Button, Input, Label, Panel, Switch } from "@/components/ui/primitives";
import { ipc } from "@/lib/ipc";
import { cn, formatMib } from "@/lib/utils";
import type {
  AppSettings,
  BackendCapabilities,
  BackendDiagnostics,
  BackendHealth,
  CredentialStatus,
  ExecutionProfileSpec,
  HardwareSnapshot,
} from "@/types/aether";

type SectionId = "backend" | "hardware" | "directories" | "security" | "diagnostics";

interface SettingsWorkspaceProps {
  section: SectionId;
  settings: AppSettings;
  schemaVersion: number;
  dataDir: string;
  dbPath: string;
  lawfulUseNotice: string;
  hardware: HardwareSnapshot | undefined;
  profiles: ExecutionProfileSpec[];
  health: BackendHealth | undefined;
  capabilities: BackendCapabilities | undefined;
  diagnostics: BackendDiagnostics | undefined;
  civitaiTokenStatus: CredentialStatus | undefined;
  civitaiRedTokenStatus: CredentialStatus | undefined;
  isConnecting: boolean;
  onSectionChange: (s: SectionId) => void;
  onSaveSettings: (next: AppSettings) => Promise<void>;
  onConnect: (draftSettings: AppSettings) => Promise<void>;
  onDisconnect: () => Promise<void>;
  onRefreshModels: () => Promise<void>;
  onBackupDb: () => Promise<void>;
  onExportBundle: () => Promise<void>;
  onCredentialUpdated: () => Promise<void>;
  onResetOnboarding: () => Promise<void>;
  onNotify: (level: "info" | "success" | "warning", text: string) => void;
  onError: (err: unknown) => void;
}

const CATEGORIES: Array<{ id: SectionId; label: string; keywords: string; icon: React.ComponentType<{ className?: string }> }> = [
  { id: "backend", label: "Backend & Forge", keywords: "forge neo api localhost 127.0.0.1 launch python capabilities", icon: Plug },
  { id: "hardware", label: "Performance & Hardware", keywords: "gpu vram nvml cuda rtx 3080 profile balanced 8gb ram fp16 sdpa", icon: Cpu },
  { id: "directories", label: "Directories & Storage", keywords: "models outputs folder sqlite backup sidecar metadata strip", icon: Database },
  { id: "security", label: "Security & Credentials", keywords: "civitai token dpapi credential manager privacy password", icon: KeyRound },
  { id: "diagnostics", label: "Diagnostics & Legal", keywords: "logs bundle zip reset onboarding license lawful", icon: ShieldCheck },
];

export function SettingsWorkspace({
  section,
  settings,
  schemaVersion,
  dataDir,
  dbPath,
  lawfulUseNotice,
  hardware,
  profiles,
  health,
  capabilities,
  diagnostics,
  civitaiTokenStatus,
  civitaiRedTokenStatus,
  isConnecting,
  onSectionChange,
  onSaveSettings,
  onConnect,
  onDisconnect,
  onRefreshModels,
  onBackupDb,
  onExportBundle,
  onCredentialUpdated,
  onResetOnboarding,
  onNotify,
  onError,
}: SettingsWorkspaceProps) {
  const [filter, setFilter] = React.useState("");
  const [form, setForm] = React.useState<AppSettings>(settings);
  const [saving, setSaving] = React.useState(false);

  // Ephemeral input state cleared immediately after Win32 Credential Manager save
  const [civitaiInput, setCivitaiInput] = React.useState("");
  const [civitaiRedInput, setCivitaiRedInput] = React.useState("");
  const [credBusy, setCredBusy] = React.useState<string | null>(null);

  React.useEffect(() => {
    setForm(settings);
  }, [settings]);

  const filteredCats = React.useMemo(() => {
    const q = filter.trim().toLowerCase();
    if (!q) return CATEGORIES;
    return CATEGORIES.filter(
      (c) => c.label.toLowerCase().includes(q) || c.keywords.includes(q),
    );
  }, [filter]);

  const handleSave = async (next: AppSettings = form) => {
    setSaving(true);
    try {
      await onSaveSettings(next);
    } catch (err) {
      onError(err);
    } finally {
      setSaving(false);
    }
  };

  const handleSaveToken = async (key: "civitai_api_token" | "civitai_red_api_token", raw: string) => {
    setCredBusy(key);
    try {
      await ipc.setCredential(key, raw);
      if (key === "civitai_api_token") setCivitaiInput("");
      else setCivitaiRedInput("");
      await onCredentialUpdated();
      onNotify("success", "Token saved securely in Windows Credential Manager (never stored in settings or logs).");
    } catch (err) {
      onError(err);
    } finally {
      setCredBusy(null);
    }
  };

  const handleDeleteToken = async (key: "civitai_api_token" | "civitai_red_api_token") => {
    setCredBusy(key);
    try {
      await ipc.deleteCredential(key);
      await onCredentialUpdated();
      onNotify("info", "Credential removed from Windows Credential Manager.");
    } catch (err) {
      onError(err);
    } finally {
      setCredBusy(null);
    }
  };

  const pickFolderInto = async (field: "forgeDir" | "modelsRootDir" | "outputsDir", title: string) => {
    try {
      const p = await ipc.pickFolder(title);
      if (p) setForm((prev) => ({ ...prev, [field]: p }));
    } catch (err) {
      onError(err);
    }
  };

  const pickFileInto = async (
    field: "forgePythonPath" | "forgeScriptPath",
    title: string,
    extensions: string[],
  ) => {
    try {
      const p = await ipc.pickFile(title, [{ name: title, extensions }]);
      if (p) setForm((prev) => ({ ...prev, [field]: p }));
    } catch (err) {
      onError(err);
    }
  };

  return (
    <div className="flex h-full min-h-0 overflow-hidden">
      {/* Searchable Category Sidebar */}
      <aside className="flex w-[240px] shrink-0 flex-col border-r border-border bg-sidebar/60 p-3">
        <h1 className="mb-2.5 px-1 text-sm font-semibold text-text-primary">Settings</h1>
        <div className="relative mb-3">
          <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-text-muted" />
          <Input
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            placeholder="Search settings..."
            className="pl-8"
          />
        </div>
        <nav className="space-y-1">
          {filteredCats.map((cat) => {
            const Icon = cat.icon;
            const active = section === cat.id;
            return (
              <button
                key={cat.id}
                type="button"
                onClick={() => onSectionChange(cat.id)}
                className={cn(
                  "flex w-full items-center gap-2 rounded-md border px-2.5 py-2 text-left text-xs transition-colors",
                  active
                    ? "border-border-active bg-surface-elevated font-medium text-text-primary"
                    : "border-transparent text-text-secondary hover:bg-surface hover:text-text-primary",
                )}
              >
                <Icon className={cn("h-3.5 w-3.5 shrink-0", active ? "text-accent" : "text-text-muted")} />
                <span className="truncate">{cat.label}</span>
              </button>
            );
          })}
        </nav>
      </aside>

      {/* Main Content */}
      <div className="flex-1 overflow-y-auto p-6">
        <div className="mx-auto max-w-3xl space-y-5">
          {section === "backend" && (
            <>
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                  <h2 className="text-base font-semibold text-text-primary">
                    Backend &amp; WebUI Forge / Forge Neo
                  </h2>
                  <p className="mt-0.5 text-xs text-text-secondary">
                    Connection priority: (1) attach to an already-running 127.0.0.1 instance, (2) optional managed headless launch (<span className="font-mono">--api --nowebui</span>), (3) manual instructions.
                  </p>
                </div>
                <Badge tone={health?.connected ? "success" : "neutral"}>
                  {health?.connected ? `${health.flavor} (${health.mode})` : "Disconnected"}
                </Badge>
              </div>

              <Panel className="space-y-4 p-4">
                <div className="space-y-1.5">
                  <Label htmlFor="forge-url">Local API URL (127.0.0.1 / localhost only)</Label>
                  <div className="flex gap-2">
                    <Input
                      id="forge-url"
                      className="font-mono"
                      value={form.forgeUrl}
                      onChange={(e) => setForm((p) => ({ ...p, forgeUrl: e.target.value }))}
                      placeholder="http://127.0.0.1:7860"
                    />
                    <Button
                      variant="default"
                      size="md"
                      disabled={isConnecting}
                      onClick={() => onConnect(form)}
                    >
                      {isConnecting ? (
                        <Loader2 className="h-3.5 w-3.5 animate-spin" />
                      ) : (
                        <Plug className="h-3.5 w-3.5" />
                      )}
                      <span>{health?.connected ? "Reconnect" : "Connect"}</span>
                    </Button>
                    {health?.connected && (
                      <>
                        <Button variant="secondary" size="md" onClick={onRefreshModels}>
                          <RefreshCw className="h-3.5 w-3.5" />
                          <span>Refresh</span>
                        </Button>
                        <Button variant="danger" size="md" onClick={onDisconnect}>
                          Disconnect
                        </Button>
                      </>
                    )}
                  </div>
                </div>

                <div className="flex items-center justify-between border-t border-border pt-3">
                  <div>
                    <div className="text-xs font-medium text-text-primary">
                      Enable Managed Headless Launch
                    </div>
                    <div className="text-[11px] text-text-secondary">
                      Only used if no running Forge server is found at the URL above. Child processes terminate cleanly on exit via Windows Job Object.
                    </div>
                  </div>
                  <Switch
                    checked={form.managedLaunchEnabled}
                    onCheckedChange={(checked) =>
                      setForm((p) => ({ ...p, managedLaunchEnabled: checked }))
                    }
                  />
                </div>

                <div className="grid gap-3 border-t border-border pt-3 sm:grid-cols-1">
                  <div className="space-y-1">
                    <Label>Forge Installation Directory</Label>
                    <div className="flex gap-2">
                      <Input
                        className="font-mono text-[11px]"
                        value={form.forgeDir}
                        onChange={(e) => setForm((p) => ({ ...p, forgeDir: e.target.value }))}
                        placeholder="e.g. D:\AI\webui_forge"
                      />
                      <Button
                        variant="secondary"
                        onClick={() => pickFolderInto("forgeDir", "Select WebUI Forge Directory")}
                      >
                        Browse
                      </Button>
                    </div>
                  </div>
                  <div className="space-y-1">
                    <Label>Python Executable (venv or embedded)</Label>
                    <div className="flex gap-2">
                      <Input
                        className="font-mono text-[11px]"
                        value={form.forgePythonPath}
                        onChange={(e) => setForm((p) => ({ ...p, forgePythonPath: e.target.value }))}
                        placeholder="e.g. D:\AI\webui_forge\system\python\python.exe"
                      />
                      <Button
                        variant="secondary"
                        onClick={() => pickFileInto("forgePythonPath", "Select Python Executable", ["exe"])}
                      >
                        Browse
                      </Button>
                    </div>
                  </div>
                  <div className="space-y-1">
                    <Label>Launch Script (`launch.py` / `webui.py`)</Label>
                    <div className="flex gap-2">
                      <Input
                        className="font-mono text-[11px]"
                        value={form.forgeScriptPath}
                        onChange={(e) => setForm((p) => ({ ...p, forgeScriptPath: e.target.value }))}
                        placeholder="e.g. D:\AI\webui_forge\webui\launch.py"
                      />
                      <Button
                        variant="secondary"
                        onClick={() => pickFileInto("forgeScriptPath", "Select Forge Launch Script", ["py"])}
                      >
                        Browse
                      </Button>
                    </div>
                  </div>
                  <div className="space-y-1">
                    <Label>Additional CLI Flags (optional; `--listen` is ignored for privacy)</Label>
                    <Input
                      className="font-mono text-[11px]"
                      value={form.forgeExtraArgs}
                      onChange={(e) => setForm((p) => ({ ...p, forgeExtraArgs: e.target.value }))}
                      placeholder="--pin-shared-memory --cuda-malloc"
                    />
                  </div>
                </div>

                <div className="flex items-center justify-between border-t border-border pt-3">
                  <span className="font-mono text-[10.5px] text-text-muted">
                    {diagnostics?.manualLaunchHint ??
                      "Manual launch: --api --nowebui --port 7860"}
                  </span>
                  <Button variant="secondary" disabled={saving} onClick={() => handleSave()}>
                    {saving && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                    Save Backend Settings
                  </Button>
                </div>
              </Panel>

              {/* Verified Runtime Capabilities */}
              <Panel className="space-y-3 p-4">
                <div className="text-xs font-semibold text-text-primary">
                  Verified Runtime Capabilities
                </div>
                <div className="grid grid-cols-2 gap-2 text-[11px] sm:grid-cols-3">
                  {[
                    ["txt2img", capabilities?.supportsTxt2Img],
                    ["img2img (M3 UI)", capabilities?.supportsImg2Img],
                    ["unload-checkpoint", capabilities?.supportsUnloadCheckpoint],
                    ["schedulers API", capabilities?.supportsSchedulersApi],
                    ["memory API", capabilities?.supportsMemoryApi],
                    ["server-kill", capabilities?.supportsServerKill],
                    ["ControlNet ext.", capabilities?.supportsControlnet],
                    ["ADetailer ext.", capabilities?.supportsAdetailer],
                    ["Restore Faces", capabilities?.supportsRestoreFaces],
                  ].map(([label, ok]) => (
                    <div
                      key={String(label)}
                      className="flex items-center justify-between rounded border border-border bg-surface-elevated/50 px-2.5 py-1.5"
                    >
                      <span className="text-text-secondary">{label}</span>
                      <Badge tone={ok ? "success" : "neutral"}>
                        {health?.connected ? (ok ? "Yes" : "No") : "--"}
                      </Badge>
                    </div>
                  ))}
                </div>
              </Panel>
            </>
          )}

          {section === "hardware" && (
            <>
              <div>
                <h2 className="text-base font-semibold text-text-primary">
                  Performance &amp; Detected Hardware
                </h2>
                <p className="mt-0.5 text-xs text-text-secondary">
                  Runtime telemetry read directly from Windows NVML and OS APIs. Unreadable fields display <span className="font-mono">--</span>.
                </p>
              </div>

              <Panel className="grid gap-3 p-4 text-xs sm:grid-cols-2">
                <div>
                  <div className="text-[10.5px] text-text-muted">GPU (via NVML)</div>
                  <div className="font-mono text-text-primary">
                    {hardware?.gpuName ?? "Unavailable"}
                  </div>
                  <div className="mt-0.5 text-[10.5px] text-text-muted">
                    {hardware?.nvmlStatus}
                  </div>
                </div>
                <div>
                  <div className="text-[10.5px] text-text-muted">VRAM (Used / Free / Total)</div>
                  <div className="font-mono text-text-primary">
                    {hardware?.vramTotalMib
                      ? `${formatMib(hardware.vramUsedMib)} / ${formatMib(hardware.vramFreeMib)} / ${formatMib(hardware.vramTotalMib)}`
                      : "--"}
                  </div>
                </div>
                <div>
                  <div className="text-[10.5px] text-text-muted">Temp / Power / Util</div>
                  <div className="font-mono text-text-primary">
                    {hardware?.gpuTempC ?? "--"} °C · {hardware?.gpuPowerW ?? "--"} W · {hardware?.gpuUtilizationPct ?? "--"}%
                  </div>
                </div>
                <div>
                  <div className="text-[10.5px] text-text-muted">CUDA Driver / Compute / FP8 Native</div>
                  <div className="font-mono text-text-primary">
                    {hardware?.cudaDriverVersion ?? "--"} · SM {hardware?.computeCapability ?? "--"} ·{" "}
                    {hardware?.nativeFp8TensorCores === null || hardware?.nativeFp8TensorCores === undefined
                      ? "--"
                      : hardware.nativeFp8TensorCores
                        ? "FP8 native"
                        : "FP16/BF16 native (no native FP8 Tensor Cores)"}
                  </div>
                </div>
                <div>
                  <div className="text-[10.5px] text-text-muted">CPU</div>
                  <div className="font-mono text-text-primary">
                    {hardware?.cpuName} ({hardware?.cpuPhysicalCores ?? "--"}C / {hardware?.cpuLogicalThreads ?? "--"}T)
                  </div>
                </div>
                <div>
                  <div className="text-[10.5px] text-text-muted">System RAM / Free Disk</div>
                  <div className="font-mono text-text-primary">
                    {hardware?.ramTotalMib ? `${formatMib(hardware.ramUsedMib)} / ${formatMib(hardware.ramTotalMib)}` : "--"} ·{" "}
                    {hardware?.availableDiskGb !== null && hardware?.availableDiskGb !== undefined
                      ? `${hardware.availableDiskGb} GB free`
                      : "--"}
                  </div>
                </div>
              </Panel>

              <Panel className="space-y-3 p-4">
                <div className="flex items-center justify-between">
                  <h3 className="text-xs font-semibold text-text-primary">Execution Profiles</h3>
                  <Badge tone="accent">
                    Recommended: {profiles.find((p) => p.id === hardware?.recommendedProfile)?.name ?? "Balanced 8GB"}
                  </Badge>
                </div>
                <div className="grid gap-2.5 sm:grid-cols-2">
                  {profiles.map((prof) => {
                    const active = form.executionProfile === prof.id;
                    return (
                      <button
                        key={prof.id}
                        type="button"
                        onClick={() => {
                          const next = { ...form, executionProfile: prof.id };
                          setForm(next);
                          void handleSave(next);
                        }}
                        className={cn(
                          "flex flex-col items-start gap-1.5 rounded-lg border p-3 text-left transition-colors",
                          active
                            ? "border-accent-border bg-accent-subtle"
                            : "border-border bg-surface-elevated/40 hover:border-border-active",
                        )}
                      >
                        <div className="flex w-full items-center justify-between">
                          <span className="text-xs font-semibold text-text-primary">
                            {prof.name}
                          </span>
                          {active && <CheckCircle2 className="h-3.5 w-3.5 text-accent" />}
                        </div>
                        <p className="text-[11px] leading-snug text-text-secondary">{prof.summary}</p>
                        <div className="flex flex-wrap gap-1 pt-0.5 font-mono text-[9.5px] text-text-muted">
                          <span>{prof.precision}</span>
                          <span>· {prof.attention}</span>
                          <span>· BS={prof.batchSize}</span>
                          {prof.vaeTiling && <span>· VAE Tile</span>}
                        </div>
                        {prof.speedPenaltyNote && (
                          <div className="text-[10px] text-status-warning">{prof.speedPenaltyNote}</div>
                        )}
                      </button>
                    );
                  })}
                </div>
                <div className="space-y-1 border-t border-border pt-3 text-[10.5px] text-text-muted">
                  <div>{hardware?.dwmHeadroomNote}</div>
                  <div>{hardware?.nonInterventionNote}</div>
                </div>
              </Panel>
            </>
          )}

          {section === "directories" && (
            <>
              <div>
                <h2 className="text-base font-semibold text-text-primary">
                  Directories &amp; Local SQLite Storage
                </h2>
                <p className="mt-0.5 text-xs text-text-secondary">
                  All records live locally in SQLite with versioned migrations. No image binaries are stored inside the database.
                </p>
              </div>
              <Panel className="space-y-4 p-4">
                <div className="space-y-1">
                  <Label>Default Models Root Directory</Label>
                  <div className="flex gap-2">
                    <Input
                      className="font-mono text-[11px]"
                      value={form.modelsRootDir}
                      onChange={(e) => setForm((p) => ({ ...p, modelsRootDir: e.target.value }))}
                    />
                    <Button
                      variant="secondary"
                      onClick={() => pickFolderInto("modelsRootDir", "Select Models Root Directory")}
                    >
                      Browse
                    </Button>
                  </div>
                </div>
                <div className="space-y-1">
                  <Label>Generated Outputs Directory</Label>
                  <div className="flex gap-2">
                    <Input
                      className="font-mono text-[11px]"
                      value={form.outputsDir}
                      onChange={(e) => setForm((p) => ({ ...p, outputsDir: e.target.value }))}
                    />
                    <Button
                      variant="secondary"
                      onClick={() => pickFolderInto("outputsDir", "Select Outputs Directory")}
                    >
                      Browse
                    </Button>
                  </div>
                </div>

                <div className="flex items-center justify-between border-t border-border pt-3">
                  <div>
                    <div className="text-xs font-medium text-text-primary">Save JSON sidecar next to PNG</div>
                    <div className="text-[11px] text-text-secondary">
                      Writes structured generation metadata alongside embedded A1111/Forge PNGInfo chunks.
                    </div>
                  </div>
                  <Switch
                    checked={form.saveJsonSidecar}
                    onCheckedChange={(checked) => setForm((p) => ({ ...p, saveJsonSidecar: checked }))}
                  />
                </div>
                <div className="flex items-center justify-between border-t border-border pt-3">
                  <div>
                    <div className="text-xs font-medium text-text-primary">Strip metadata on export by default</div>
                    <div className="text-[11px] text-text-secondary">
                      Removes prompt &amp; seed chunks when exporting copies via Save Copy.
                    </div>
                  </div>
                  <Switch
                    checked={form.stripMetadataOnExport}
                    onCheckedChange={(checked) =>
                      setForm((p) => ({ ...p, stripMetadataOnExport: checked }))
                    }
                  />
                </div>

                <div className="flex items-center justify-between border-t border-border pt-3">
                  <div className="space-y-0.5 text-[11px]">
                    <div className="font-mono text-text-primary">SQLite Schema v{schemaVersion}</div>
                    <div className="truncate font-mono text-[10px] text-text-muted">{dbPath}</div>
                  </div>
                  <div className="flex items-center gap-2">
                    <Button variant="outline" size="sm" onClick={onBackupDb}>
                      <Download className="h-3.5 w-3.5" />
                      <span>Backup DB</span>
                    </Button>
                    <Button variant="default" size="sm" disabled={saving} onClick={() => handleSave()}>
                      Save Paths
                    </Button>
                  </div>
                </div>
              </Panel>
            </>
          )}

          {section === "security" && (
            <>
              <div>
                <h2 className="text-base font-semibold text-text-primary">
                  Security &amp; Windows Credential Manager
                </h2>
                <p className="mt-0.5 text-xs text-text-secondary">
                  API tokens are stored exclusively via Win32 Credential Manager / DPAPI. They are never saved to <span className="font-mono">settings.json</span>, SQLite, frontend state, URLs, or logs.
                </p>
              </div>

              {(
                [
                  {
                    key: "civitai_api_token" as const,
                    title: "Civitai API Token",
                    status: civitaiTokenStatus,
                    val: civitaiInput,
                    setVal: setCivitaiInput,
                    desc: "Used strictly for user-initiated Civitai browsing/downloads starting in Milestone 2.",
                  },
                  {
                    key: "civitai_red_api_token" as const,
                    title: "Civitai Red API Token (optional)",
                    status: civitaiRedTokenStatus,
                    val: civitaiRedInput,
                    setVal: setCivitaiRedInput,
                    desc: "Optional separate bearer token for authorized Civitai Red API requests in Milestone 2.",
                  },
                ]
              ).map((slot) => (
                <Panel key={slot.key} className="space-y-3 p-4">
                  <div className="flex items-center justify-between">
                    <div>
                      <div className="text-xs font-semibold text-text-primary">{slot.title}</div>
                      <div className="text-[11px] text-text-secondary">{slot.desc}</div>
                    </div>
                    <Badge tone={slot.status?.configured ? "success" : "neutral"}>
                      {slot.status?.configured
                        ? `Stored (${slot.status.hint})`
                        : "Not configured"}
                    </Badge>
                  </div>
                  <div className="flex gap-2">
                    <Input
                      type="password"
                      autoComplete="off"
                      placeholder="Paste bearer token (cleared immediately after save)..."
                      value={slot.val}
                      onChange={(e) => slot.setVal(e.target.value)}
                    />
                    <Button
                      variant="default"
                      disabled={!slot.val.trim() || credBusy === slot.key}
                      onClick={() => handleSaveToken(slot.key, slot.val)}
                    >
                      Save
                    </Button>
                    {slot.status?.configured && (
                      <Button
                        variant="danger"
                        size="icon"
                        disabled={credBusy === slot.key}
                        onClick={() => handleDeleteToken(slot.key)}
                        title="Delete credential"
                        aria-label="Delete credential"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </Button>
                    )}
                  </div>
                  <div className="font-mono text-[10px] text-text-muted">
                    Store backend: {slot.status?.backend ?? "checking..."}
                  </div>
                </Panel>
              ))}
            </>
          )}

          {section === "diagnostics" && (
            <>
              <div>
                <h2 className="text-base font-semibold text-text-primary">
                  Diagnostics, Privacy &amp; Legal Notice
                </h2>
                <p className="mt-0.5 text-xs text-text-secondary">
                  Export a redacted ZIP bundle for local troubleshooting without exposing API tokens or Windows usernames.
                </p>
              </div>
              <Panel className="space-y-3 p-4">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <div className="text-xs font-semibold text-text-primary">Diagnostic Bundle</div>
                    <div className="font-mono text-[10.5px] text-text-muted">
                      Data dir: {dataDir}
                    </div>
                  </div>
                  <div className="flex gap-2">
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => ipc.openInExplorer(dataDir).catch(onError)}
                    >
                      <FolderOpen className="h-3.5 w-3.5" />
                      <span>Open Data Dir</span>
                    </Button>
                    <Button variant="default" size="sm" onClick={onExportBundle}>
                      Export Diagnostic Bundle
                    </Button>
                  </div>
                </div>
                <div className="flex items-center justify-between border-t border-border pt-3">
                  <div className="text-xs text-text-secondary">
                    Re-open the zero-model First-Run Onboarding flow.
                  </div>
                  <Button variant="secondary" size="sm" onClick={onResetOnboarding}>
                    Reset Onboarding
                  </Button>
                </div>
              </Panel>

              <Panel className="space-y-1.5 p-4 text-xs text-text-secondary">
                <div className="font-semibold text-text-primary">Lawful Use &amp; License Notice</div>
                <p>{lawfulUseNotice}</p>
                <p className="text-[11px] text-text-muted">
                  Aether Studio contains no telemetry, no accounts, no cloud moderation, and never silently rewrites prompts.
                </p>
              </Panel>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
