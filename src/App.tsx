import * as React from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { CheckCircle2, Info, TriangleAlert, X } from "lucide-react";
import { TooltipProvider } from "@/components/ui/primitives";
import { PreviewBanner } from "@/components/shell/PreviewBanner";
import { Sidebar } from "@/components/shell/Sidebar";
import { TelemetryBar } from "@/components/shell/TelemetryBar";
import { ErrorBanner } from "@/components/shell/ErrorBanner";
import { OnboardingModal } from "@/components/onboarding/OnboardingModal";
import { CreateWorkspace } from "@/components/create/CreateWorkspace";
import { ExploreWorkspace } from "@/components/workspaces/ExploreWorkspace";
import { LibraryWorkspace } from "@/components/workspaces/LibraryWorkspace";
import { GalleryWorkspace } from "@/components/workspaces/GalleryWorkspace";
import { ActivityWorkspace } from "@/components/workspaces/ActivityWorkspace";
import { SettingsWorkspace } from "@/components/workspaces/SettingsWorkspace";
import { ipc, IS_PREVIEW_MODE, toAppError } from "@/lib/ipc";
import { useAetherStore } from "@/store/useAetherStore";
import type { AppSettings, ScanReport } from "@/types/aether";

export function App() {
  const qc = useQueryClient();
  const store = useAetherStore();
  const [isConnecting, setIsConnecting] = React.useState(false);
  const [isUnloading, setIsUnloading] = React.useState(false);
  const [isScanning, setIsScanning] = React.useState(false);
  const [hashingId, setHashingId] = React.useState<string | null>(null);
  const [lastScanReport, setLastScanReport] = React.useState<ScanReport | null>(null);

  const bootstrapQuery = useQuery({
    queryKey: ["bootstrap"],
    queryFn: () => ipc.getBootstrapInfo(),
    staleTime: Infinity,
  });

  const hardwareQuery = useQuery({
    queryKey: ["hardware"],
    queryFn: () => ipc.getHardwareSnapshot(),
    refetchInterval: IS_PREVIEW_MODE ? false : 3000,
  });

  const healthQuery = useQuery({
    queryKey: ["backend-health"],
    queryFn: () => ipc.backendHealthCheck(),
    refetchInterval: IS_PREVIEW_MODE ? false : 5000,
  });

  const connected = !!healthQuery.data?.connected;

  const capsQuery = useQuery({
    queryKey: ["backend-caps"],
    queryFn: () => ipc.backendGetCapabilities(),
    enabled: connected,
  });

  const backendModelsQuery = useQuery({
    queryKey: ["backend-models"],
    queryFn: () => ipc.backendListModels(),
    enabled: connected,
  });

  const backendVaesQuery = useQuery({
    queryKey: ["backend-vaes"],
    queryFn: () => ipc.backendListVaes(),
    enabled: connected,
  });

  const diagnosticsQuery = useQuery({
    queryKey: ["backend-diagnostics"],
    queryFn: () => ipc.backendGetDiagnostics(),
    enabled: store.activeWorkspace === "settings" && store.settingsSection === "backend",
  });

  const directoriesQuery = useQuery({
    queryKey: ["model-directories"],
    queryFn: () => ipc.listModelDirectories(),
  });

  const localModelsQuery = useQuery({
    queryKey: ["local-models"],
    queryFn: () => ipc.listLocalModels(),
  });

  const generationsQuery = useQuery({
    queryKey: ["generations"],
    queryFn: () => ipc.listGenerations(120),
  });

  const logsQuery = useQuery({
    queryKey: ["logs"],
    queryFn: () => ipc.getLogs(300),
    refetchInterval:
      store.activeWorkspace === "activity" && store.activityTab === "logs" && !IS_PREVIEW_MODE
        ? 2500
        : false,
  });

  // Sync initial onboarding & sidebar collapsed state once from SQLite settings
  const initializedRef = React.useRef(false);
  React.useEffect(() => {
    const info = bootstrapQuery.data;
    if (!info || initializedRef.current) return;
    initializedRef.current = true;
    store.setSidebarCollapsed(info.settings.sidebarCollapsed);
    if (!info.settings.onboardingCompleted && info.modelCount === 0) {
      store.setShowOnboarding(true);
    }
  }, [bootstrapQuery.data, store]);

  // Auto-dismiss transient info/success notices
  React.useEffect(() => {
    if (!store.notice) return;
    const t = window.setTimeout(() => store.setNotice(null), 4500);
    return () => window.clearTimeout(t);
  }, [store.notice, store]);

  // Poll real Forge progress while a txt2img request is in flight
  React.useEffect(() => {
    if (!store.isGenerating || IS_PREVIEW_MODE) return;
    let active = true;
    const poll = async () => {
      try {
        const p = await ipc.backendGetProgress();
        if (active) store.setLiveProgress(p);
      } catch {
        // Ignore transient poll errors; real generate call reports final error
      }
    };
    void poll();
    const id = window.setInterval(poll, 450);
    return () => {
      active = false;
      window.clearInterval(id);
    };
  }, [store.isGenerating, store]);

  const handleError = React.useCallback(
    (err: unknown) => {
      store.setError(toAppError(err));
    },
    [store],
  );

  const handleNotify = React.useCallback(
    (level: "info" | "success" | "warning", text: string) => {
      store.setNotice({ level, text });
    },
    [store],
  );

  const saveSettings = React.useCallback(
    async (next: AppSettings) => {
      const saved = await ipc.saveSettings(next);
      qc.setQueryData(["bootstrap"], (old: typeof bootstrapQuery.data) =>
        old ? { ...old, settings: saved } : old,
      );
      handleNotify("success", "Settings saved locally.");
    },
    [qc, handleNotify],
  );

  const completeOnboarding = React.useCallback(
    async (nextWorkspace?: typeof store.activeWorkspace, nextSection?: typeof store.settingsSection) => {
      store.setShowOnboarding(false);
      if (nextWorkspace) store.setWorkspace(nextWorkspace);
      if (nextSection) store.setSettingsSection(nextSection);
      const curr = bootstrapQuery.data?.settings;
      if (curr && !curr.onboardingCompleted) {
        try {
          const saved = await ipc.saveSettings({ ...curr, onboardingCompleted: true });
          qc.setQueryData(["bootstrap"], (old: typeof bootstrapQuery.data) =>
            old ? { ...old, settings: saved } : old,
          );
        } catch {
          // Non-fatal in onboarding dismissal
        }
      }
    },
    [bootstrapQuery.data, qc, store],
  );

  const handleToggleCollapse = async () => {
    const next = !store.sidebarCollapsed;
    store.setSidebarCollapsed(next);
    const curr = bootstrapQuery.data?.settings;
    if (curr) {
      try {
        const saved = await ipc.saveSettings({ ...curr, sidebarCollapsed: next });
        qc.setQueryData(["bootstrap"], (old: typeof bootstrapQuery.data) =>
          old ? { ...old, settings: saved } : old,
        );
      } catch {
        // Ignore persistence failure on cosmetic sidebar toggle
      }
    }
  };

  const handleConnect = async (cfgSettings: AppSettings) => {
    setIsConnecting(true);
    store.setError(null);
    try {
      const saved = await ipc.saveSettings(cfgSettings);
      qc.setQueryData(["bootstrap"], (old: typeof bootstrapQuery.data) =>
        old ? { ...old, settings: saved } : old,
      );
      const health = await ipc.backendConnect({
        url: saved.forgeUrl,
        managedLaunchEnabled: saved.managedLaunchEnabled,
        forgeDir: saved.forgeDir,
        forgePythonPath: saved.forgePythonPath,
        forgeScriptPath: saved.forgeScriptPath,
        forgeExtraArgs: saved.forgeExtraArgs,
        executionProfile: saved.executionProfile,
      });
      handleNotify("success", `${health.flavor} connected (${health.mode}).`);
      await Promise.all([
        qc.invalidateQueries({ queryKey: ["backend-health"] }),
        qc.invalidateQueries({ queryKey: ["backend-caps"] }),
        qc.invalidateQueries({ queryKey: ["backend-models"] }),
        qc.invalidateQueries({ queryKey: ["backend-vaes"] }),
        qc.invalidateQueries({ queryKey: ["backend-diagnostics"] }),
        qc.invalidateQueries({ queryKey: ["logs"] }),
      ]);
    } catch (err) {
      handleError(err);
    } finally {
      setIsConnecting(false);
    }
  };

  const handleDisconnect = async () => {
    try {
      await ipc.backendDisconnect();
      handleNotify("info", "Disconnected from local backend.");
      await Promise.all([
        qc.invalidateQueries({ queryKey: ["backend-health"] }),
        qc.invalidateQueries({ queryKey: ["backend-diagnostics"] }),
        qc.invalidateQueries({ queryKey: ["logs"] }),
      ]);
    } catch (err) {
      handleError(err);
    }
  };

  const handleRefreshModels = async () => {
    try {
      await ipc.backendRefreshModels();
      await Promise.all([
        qc.invalidateQueries({ queryKey: ["backend-models"] }),
        qc.invalidateQueries({ queryKey: ["backend-vaes"] }),
      ]);
      handleNotify("success", "Refreshed backend models.");
    } catch (err) {
      handleError(err);
    }
  };

  const handleUnloadModel = async () => {
    setIsUnloading(true);
    try {
      const msg = await ipc.backendUnloadModel();
      handleNotify("success", msg);
      await Promise.all([
        qc.invalidateQueries({ queryKey: ["backend-health"] }),
        qc.invalidateQueries({ queryKey: ["hardware"] }),
      ]);
    } catch (err) {
      handleError(err);
    } finally {
      setIsUnloading(false);
    }
  };

  const handleGenerate = async () => {
    if (!store.draft.prompt.trim()) {
      handleNotify("warning", "Enter a positive prompt before generating.");
      return;
    }
    store.setError(null);
    store.setGenerating(true);
    store.setLiveProgress(null);
    store.pushPromptHistory(store.draft.prompt);
    try {
      const result = await ipc.generateTxt2Img(
        {
          prompt: store.draft.prompt,
          negativePrompt: store.draft.negativePrompt,
          checkpointTitle: store.draft.checkpointTitle,
          vaeName: store.draft.vaeName,
          sampler: store.draft.sampler,
          scheduler: store.draft.scheduler,
          steps: store.draft.steps,
          cfgScale: store.draft.cfgScale,
          seed: Number.isFinite(store.draft.seed) ? Math.trunc(store.draft.seed) : -1,
          width: store.draft.width,
          height: store.draft.height,
          clipSkip: store.draft.clipSkip,
          batchCount: store.draft.batchCount,
          restoreFaces: store.draft.restoreFaces,
        },
        store.draft.checkpointArchitecture,
      );
      if (result.generations.length > 0) {
        const last = result.generations[result.generations.length - 1];
        store.setSelectedGenerationId(last.id);
      }
      await Promise.all([
        qc.invalidateQueries({ queryKey: ["generations"] }),
        qc.invalidateQueries({ queryKey: ["backend-health"] }),
        qc.invalidateQueries({ queryKey: ["hardware"] }),
      ]);
      handleNotify(
        result.cancelled ? "warning" : "success",
        result.cancelled
          ? `Generation cancelled (${result.completedCount}/${result.requestedCount} saved).`
          : `Saved ${result.completedCount} image${result.completedCount === 1 ? "" : "s"} with embedded PNGInfo.`,
      );
    } catch (err) {
      handleError(err);
    } finally {
      store.setGenerating(false);
      store.setLiveProgress(null);
    }
  };

  const handleCancel = async () => {
    try {
      await ipc.backendCancel();
      handleNotify("info", "Cancel signal sent to Forge.");
    } catch (err) {
      handleError(err);
    }
  };

  const handleAddDirectory = async () => {
    try {
      const folder = await ipc.pickFolder("Select Local Model Folder (Indexed In Place)");
      if (!folder) return;
      await ipc.addModelDirectory(folder);
      await qc.invalidateQueries({ queryKey: ["model-directories"] });
      handleNotify("info", "Folder added. Scanning headers...");
      await handleScan();
    } catch (err) {
      handleError(err);
    }
  };

  const handleRemoveDirectory = async (id: string) => {
    try {
      await ipc.removeModelDirectory(id);
      await Promise.all([
        qc.invalidateQueries({ queryKey: ["model-directories"] }),
        qc.invalidateQueries({ queryKey: ["local-models"] }),
      ]);
      handleNotify("info", "Removed folder registration (files on disk untouched).");
    } catch (err) {
      handleError(err);
    }
  };

  const handleScan = async () => {
    setIsScanning(true);
    try {
      const report = await ipc.scanModelDirectories();
      setLastScanReport(report);
      await Promise.all([
        qc.invalidateQueries({ queryKey: ["model-directories"] }),
        qc.invalidateQueries({ queryKey: ["local-models"] }),
        qc.invalidateQueries({ queryKey: ["bootstrap"] }),
        qc.invalidateQueries({ queryKey: ["logs"] }),
      ]);
      handleNotify(
        report.pickleWarnings > 0 ? "warning" : "success",
        `Indexed ${report.modelsIndexed} model${report.modelsIndexed === 1 ? "" : "s"} (${report.pickleWarnings} pickle warning${report.pickleWarnings === 1 ? "" : "s"}).`,
      );
    } catch (err) {
      handleError(err);
    } finally {
      setIsScanning(false);
    }
  };

  const handleComputeHash = async (modelId: string) => {
    setHashingId(modelId);
    try {
      await ipc.computeModelSha256(modelId);
      await qc.invalidateQueries({ queryKey: ["local-models"] });
      handleNotify("success", "SHA-256 hash computed and saved.");
    } catch (err) {
      handleError(err);
    } finally {
      setHashingId(null);
    }
  };

  const handleDeleteGeneration = async (id: string, deleteFile: boolean) => {
    try {
      await ipc.deleteGeneration(id, deleteFile);
      if (store.selectedGenerationId === id) store.setSelectedGenerationId(null);
      await qc.invalidateQueries({ queryKey: ["generations"] });
      handleNotify("info", "Generation deleted.");
    } catch (err) {
      handleError(err);
    }
  };

  const handleBackupDb = async () => {
    try {
      const path = await ipc.createDatabaseBackup();
      handleNotify("success", `SQLite backup created: ${path}`);
    } catch (err) {
      handleError(err);
    }
  };

  const handleExportBundle = async () => {
    try {
      const dst = await ipc.pickSavePath("aether-diagnostics.zip", [
        { name: "ZIP Archive", extensions: ["zip"] },
      ]);
      if (!dst) return;
      await ipc.exportDiagnosticBundle(dst);
      handleNotify("success", "Exported redacted diagnostic bundle.");
    } catch (err) {
      handleError(err);
    }
  };

  const info = bootstrapQuery.data;
  const settings = info?.settings;

  return (
    <TooltipProvider>
      <div className="flex h-screen w-screen flex-col overflow-hidden bg-canvas text-text-primary">
        {/* Persistent unmistakable banner when running without native desktop runtime */}
        <PreviewBanner />

        {/* Main Shell: Sidebar + Active Workspace */}
        <div className="flex min-h-0 flex-1 overflow-hidden">
          <Sidebar
            active={store.activeWorkspace}
            collapsed={store.sidebarCollapsed}
            isGenerating={store.isGenerating}
            modelCount={localModelsQuery.data?.length ?? info?.modelCount ?? 0}
            onSelect={store.setWorkspace}
            onToggleCollapse={handleToggleCollapse}
          />

          <main className="flex min-w-0 flex-1 flex-col overflow-hidden">
            {/* Transient toast/notice strip */}
            {store.notice && (
              <div
                role="status"
                className="mx-4 mt-2.5 flex shrink-0 items-center justify-between gap-2 rounded-md border border-border bg-surface-elevated px-3 py-1.5 text-xs"
              >
                <div className="flex items-center gap-2">
                  {store.notice.level === "success" ? (
                    <CheckCircle2 className="h-3.5 w-3.5 text-status-success" />
                  ) : store.notice.level === "warning" ? (
                    <TriangleAlert className="h-3.5 w-3.5 text-status-warning" />
                  ) : (
                    <Info className="h-3.5 w-3.5 text-status-info" />
                  )}
                  <span className="text-text-primary">{store.notice.text}</span>
                </div>
                <button
                  type="button"
                  onClick={() => store.setNotice(null)}
                  className="text-text-muted hover:text-text-primary"
                  aria-label="Dismiss notice"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            )}

            {/* Structured Error Matrix Banner */}
            <ErrorBanner
              error={store.lastError}
              onDismiss={() => store.setError(null)}
              onOpenSettings={() => {
                store.setSettingsSection("backend");
                store.setWorkspace("settings");
              }}
              onOpenLogs={() => {
                store.setActivityTab("logs");
                store.setWorkspace("activity");
              }}
            />

            <div className="min-h-0 flex-1 overflow-hidden">
              {store.activeWorkspace === "create" && (
                <CreateWorkspace
                  draft={store.draft}
                  health={healthQuery.data}
                  capabilities={capsQuery.data}
                  hardware={hardwareQuery.data ?? info?.hardware}
                  backendModels={backendModelsQuery.data ?? []}
                  backendVaes={backendVaesQuery.data ?? []}
                  localModels={localModelsQuery.data ?? []}
                  generations={generationsQuery.data ?? []}
                  selectedGenerationId={store.selectedGenerationId}
                  isGenerating={store.isGenerating}
                  liveProgress={store.liveProgress}
                  promptHistory={store.promptHistory}
                  canUndo={store.undoStack.length > 0}
                  canRedo={store.redoStack.length > 0}
                  stripMetadataOnExport={settings?.stripMetadataOnExport ?? false}
                  onUpdateDraft={store.updateDraft}
                  onPromptChange={store.setPromptWithUndo}
                  onUndo={store.undoPrompt}
                  onRedo={store.redoPrompt}
                  onSelectHistory={(p) => store.setPromptWithUndo(p)}
                  onGenerate={handleGenerate}
                  onCancel={handleCancel}
                  onRefreshModels={handleRefreshModels}
                  onSelectGeneration={store.setSelectedGenerationId}
                  onReuseGeneration={store.reuseFromGeneration}
                  onOpenBackendSettings={() => {
                    store.setSettingsSection("backend");
                    store.setWorkspace("settings");
                  }}
                  onOpenLibrary={() => store.setWorkspace("library")}
                  onNotify={handleNotify}
                  onError={handleError}
                />
              )}

              {store.activeWorkspace === "explore" && (
                <ExploreWorkspace
                  civitaiTokenStatus={info?.civitaiTokenStatus}
                  civitaiRedTokenStatus={info?.civitaiRedTokenStatus}
                  onOpenSecuritySettings={() => {
                    store.setSettingsSection("security");
                    store.setWorkspace("settings");
                  }}
                />
              )}

              {store.activeWorkspace === "library" && (
                <LibraryWorkspace
                  directories={directoriesQuery.data ?? []}
                  models={localModelsQuery.data ?? []}
                  isScanning={isScanning}
                  hashingId={hashingId}
                  lastScanReport={lastScanReport}
                  onAddDirectory={handleAddDirectory}
                  onRemoveDirectory={handleRemoveDirectory}
                  onScan={handleScan}
                  onComputeHash={handleComputeHash}
                  onOpenPath={(p) => ipc.openInExplorer(p).catch(handleError)}
                />
              )}

              {store.activeWorkspace === "gallery" && (
                <GalleryWorkspace
                  generations={generationsQuery.data ?? []}
                  defaultStripMetadata={settings?.stripMetadataOnExport ?? false}
                  onReuse={store.reuseFromGeneration}
                  onDelete={handleDeleteGeneration}
                  onNotify={handleNotify}
                  onError={handleError}
                />
              )}

              {store.activeWorkspace === "activity" && (
                <ActivityWorkspace
                  tab={store.activityTab}
                  isGenerating={store.isGenerating}
                  liveProgress={store.liveProgress}
                  logs={logsQuery.data ?? []}
                  onTabChange={store.setActivityTab}
                  onRefreshLogs={() => qc.invalidateQueries({ queryKey: ["logs"] })}
                  onCancelGeneration={handleCancel}
                  onExportBundle={handleExportBundle}
                />
              )}

              {store.activeWorkspace === "settings" && settings && info && (
                <SettingsWorkspace
                  section={store.settingsSection}
                  settings={settings}
                  schemaVersion={info.schemaVersion}
                  dataDir={info.dataDir}
                  dbPath={info.dbPath}
                  lawfulUseNotice={info.lawfulUseNotice}
                  hardware={hardwareQuery.data ?? info.hardware}
                  profiles={info.profiles}
                  health={healthQuery.data}
                  capabilities={capsQuery.data}
                  diagnostics={diagnosticsQuery.data}
                  civitaiTokenStatus={info.civitaiTokenStatus}
                  civitaiRedTokenStatus={info.civitaiRedTokenStatus}
                  isConnecting={isConnecting}
                  onSectionChange={store.setSettingsSection}
                  onSaveSettings={saveSettings}
                  onConnect={handleConnect}
                  onDisconnect={handleDisconnect}
                  onRefreshModels={handleRefreshModels}
                  onBackupDb={handleBackupDb}
                  onExportBundle={handleExportBundle}
                  onCredentialUpdated={async () => {
                    await qc.invalidateQueries({ queryKey: ["bootstrap"] });
                  }}
                  onResetOnboarding={async () => {
                    await saveSettings({ ...settings, onboardingCompleted: false });
                    store.setShowOnboarding(true);
                  }}
                  onNotify={handleNotify}
                  onError={handleError}
                />
              )}
            </div>
          </main>
        </div>

        {/* Compact Bottom Telemetry Bar */}
        <TelemetryBar
          health={healthQuery.data}
          hardware={hardwareQuery.data ?? info?.hardware}
          progress={store.liveProgress}
          architecture={store.draft.checkpointArchitecture}
          isUnloading={isUnloading}
          onUnloadModel={handleUnloadModel}
          onOpenBackendSettings={() => {
            store.setSettingsSection("backend");
            store.setWorkspace("settings");
          }}
        />

        {/* Zero-model First-Run Onboarding */}
        <OnboardingModal
          open={store.showOnboarding}
          hardware={hardwareQuery.data ?? info?.hardware}
          lawfulUseNotice={
            info?.lawfulUseNotice ??
            "Users are responsible for lawful local use and complying with applicable model licenses."
          }
          onConfigureForge={() => completeOnboarding("settings", "backend")}
          onImportModels={() => completeOnboarding("library")}
          onOpenExplore={() => completeOnboarding("explore")}
          onSkipToCreate={() => completeOnboarding("create")}
        />
      </div>
    </TooltipProvider>
  );
}

export default App;
