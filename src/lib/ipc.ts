import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AppErrorPayload,
  AppSettings,
  BackendCapabilities,
  BackendDiagnostics,
  BackendHealth,
  BackendLoraItem,
  BackendMemoryUsage,
  BackendModelItem,
  BackendVaeItem,
  BootstrapInfo,
  CredentialStatus,
  ForgeConnectConfig,
  GenerateBatchResult,
  GenerationProgress,
  GenerationRecord,
  HardwareSnapshot,
  LocalModelRecord,
  LogEntry,
  ModelDirectory,
  ScanReport,
  Txt2ImgRequest,
} from "@/types/aether";
import {
  getPreviewBootstrap,
  getPreviewCapabilities,
  getPreviewDiagnostics,
  getPreviewHardware,
  getPreviewHealth,
  getPreviewLogs,
  loadPreviewSettings,
  previewUnavailableError,
  savePreviewSettings,
} from "@/lib/previewShim";

export const IS_PREVIEW_MODE: boolean =
  typeof window === "undefined" || !("__TAURI_INTERNALS__" in window);

export function isAppError(err: unknown): err is AppErrorPayload {
  return (
    typeof err === "object" &&
    err !== null &&
    "code" in err &&
    "title" in err &&
    "message" in err &&
    "recoveryActions" in err
  );
}

export function toAppError(err: unknown): AppErrorPayload {
  if (isAppError(err)) return err;
  if (typeof err === "string") {
    return {
      code: "IPC_ERROR",
      title: "Operation failed",
      message: err,
      workPreserved: true,
      recoveryActions: ["Check Activity > Backend Logs for more context."],
    };
  }
  if (err instanceof Error) {
    return {
      code: "UNEXPECTED_ERROR",
      title: "Unexpected error",
      message: err.message,
      workPreserved: true,
      recoveryActions: ["Retry the action or inspect Diagnostics logs."],
    };
  }
  return {
    code: "UNKNOWN_ERROR",
    title: "Unknown error",
    message: String(err),
    workPreserved: true,
    recoveryActions: ["Inspect Diagnostics logs."],
  };
}

export function resolveLocalImageUrl(filePath: string): string | null {
  if (!filePath || IS_PREVIEW_MODE) return null;
  try {
    return convertFileSrc(filePath);
  } catch {
    return null;
  }
}

export const ipc = {
  async getBootstrapInfo(): Promise<BootstrapInfo> {
    if (IS_PREVIEW_MODE) return getPreviewBootstrap();
    return invoke<BootstrapInfo>("get_bootstrap_info");
  },

  async saveSettings(settings: AppSettings): Promise<AppSettings> {
    if (IS_PREVIEW_MODE) return savePreviewSettings(settings);
    return invoke<AppSettings>("save_settings", { settings });
  },

  async getHardwareSnapshot(): Promise<HardwareSnapshot> {
    if (IS_PREVIEW_MODE) return getPreviewHardware();
    return invoke<HardwareSnapshot>("get_hardware_snapshot");
  },

  async getCredentialStatus(key: string): Promise<CredentialStatus> {
    if (IS_PREVIEW_MODE) {
      return {
        key,
        configured: false,
        hint: null,
        backend: "unavailable_in_browser_preview",
        supported: false,
      };
    }
    return invoke<CredentialStatus>("get_credential_status", { key });
  },

  async setCredential(key: string, value: string): Promise<CredentialStatus> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Save Windows Credential");
    return invoke<CredentialStatus>("set_credential", { key, value });
  },

  async deleteCredential(key: string): Promise<CredentialStatus> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Delete Windows Credential");
    return invoke<CredentialStatus>("delete_credential", { key });
  },

  async createDatabaseBackup(): Promise<string> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Create SQLite Backup");
    return invoke<string>("create_database_backup");
  },

  async backendConnect(config?: ForgeConnectConfig): Promise<BackendHealth> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Connect Local Forge Backend");
    return invoke<BackendHealth>("backend_connect", { config: config ?? null });
  },

  async backendDisconnect(): Promise<void> {
    if (IS_PREVIEW_MODE) return;
    return invoke<void>("backend_disconnect");
  },

  async backendHealthCheck(): Promise<BackendHealth> {
    if (IS_PREVIEW_MODE) return getPreviewHealth(loadPreviewSettings().forgeUrl);
    return invoke<BackendHealth>("backend_health_check");
  },

  async backendGetCapabilities(): Promise<BackendCapabilities> {
    if (IS_PREVIEW_MODE) return getPreviewCapabilities();
    return invoke<BackendCapabilities>("backend_get_capabilities");
  },

  async backendListModels(): Promise<BackendModelItem[]> {
    if (IS_PREVIEW_MODE) return [];
    return invoke<BackendModelItem[]>("backend_list_models");
  },

  async backendListLoras(): Promise<BackendLoraItem[]> {
    if (IS_PREVIEW_MODE) return [];
    return invoke<BackendLoraItem[]>("backend_list_loras");
  },

  async backendListVaes(): Promise<BackendVaeItem[]> {
    if (IS_PREVIEW_MODE) return [];
    return invoke<BackendVaeItem[]>("backend_list_vaes");
  },

  async backendRefreshModels(): Promise<void> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Refresh Backend Models");
    return invoke<void>("backend_refresh_models");
  },

  async backendLoadModel(checkpointTitle: string): Promise<void> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Load Checkpoint");
    return invoke<void>("backend_load_model", { checkpointTitle });
  },

  async backendUnloadModel(): Promise<string> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Unload Model / Free VRAM");
    return invoke<string>("backend_unload_model");
  },

  async backendGetProgress(): Promise<GenerationProgress> {
    if (IS_PREVIEW_MODE) {
      return {
        active: false,
        progress: 0,
        etaSeconds: null,
        samplingStep: null,
        samplingSteps: null,
        jobName: null,
        iterationsPerSec: null,
        currentImageBase64: null,
        batchIndex: 0,
        batchCount: 1,
      };
    }
    return invoke<GenerationProgress>("backend_get_progress");
  },

  async backendCancel(): Promise<void> {
    if (IS_PREVIEW_MODE) return;
    return invoke<void>("backend_cancel");
  },

  async backendGetMemoryUsage(): Promise<BackendMemoryUsage> {
    if (IS_PREVIEW_MODE) {
      return {
        vramUsedMib: null,
        vramTotalMib: null,
        vramFreeMib: null,
        ramUsedMib: null,
        ramTotalMib: null,
        source: "unavailable",
      };
    }
    return invoke<BackendMemoryUsage>("backend_get_memory_usage");
  },

  async backendGetDiagnostics(): Promise<BackendDiagnostics> {
    if (IS_PREVIEW_MODE) return getPreviewDiagnostics(loadPreviewSettings().forgeUrl);
    return invoke<BackendDiagnostics>("backend_get_diagnostics");
  },

  async generateTxt2Img(
    request: Txt2ImgRequest,
    architecture: string,
  ): Promise<GenerateBatchResult> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Generate Image (txt2img)");
    return invoke<GenerateBatchResult>("generate_txt2img", { request, architecture });
  },

  async listModelDirectories(): Promise<ModelDirectory[]> {
    if (IS_PREVIEW_MODE) return [];
    return invoke<ModelDirectory[]>("list_model_directories");
  },

  async addModelDirectory(
    path: string,
    label?: string,
    category?: string,
  ): Promise<ModelDirectory> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Add Model Directory");
    return invoke<ModelDirectory>("add_model_directory", {
      path,
      label: label ?? null,
      category: category ?? null,
    });
  },

  async removeModelDirectory(directoryId: string): Promise<void> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Remove Model Directory");
    return invoke<void>("remove_model_directory", { directoryId });
  },

  async scanModelDirectories(): Promise<ScanReport> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Scan Model Folders");
    return invoke<ScanReport>("scan_model_directories");
  },

  async listLocalModels(): Promise<LocalModelRecord[]> {
    if (IS_PREVIEW_MODE) return [];
    return invoke<LocalModelRecord[]>("list_local_models");
  },

  async computeModelSha256(modelId: string): Promise<string> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Compute SHA-256 Hash");
    return invoke<string>("compute_model_sha256", { modelId });
  },

  async listGenerations(limit = 100): Promise<GenerationRecord[]> {
    if (IS_PREVIEW_MODE) return [];
    return invoke<GenerationRecord[]>("list_generations", { limit });
  },

  async deleteGeneration(generationId: string, deleteFile: boolean): Promise<void> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Delete Output");
    return invoke<void>("delete_generation", { generationId, deleteFile });
  },

  async exportGenerationCopy(
    imageId: string,
    destinationPath: string,
    stripMetadata: boolean,
  ): Promise<string> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Export PNG Copy");
    return invoke<string>("export_generation_copy", {
      imageId,
      destinationPath,
      stripMetadata,
    });
  },

  async openInExplorer(targetPath: string): Promise<void> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Open in File Explorer");
    return invoke<void>("open_in_explorer", { targetPath });
  },

  async getLogs(limit = 250): Promise<LogEntry[]> {
    if (IS_PREVIEW_MODE) return getPreviewLogs();
    return invoke<LogEntry[]>("get_logs", { limit });
  },

  async exportDiagnosticBundle(destinationZip?: string): Promise<string> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Export Diagnostic Bundle");
    return invoke<string>("export_diagnostic_bundle", {
      destinationZip: destinationZip ?? null,
    });
  },

  async pickFolder(title: string): Promise<string | null> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Pick Local Folder");
    const result = await open({ directory: true, multiple: false, title });
    return typeof result === "string" ? result : null;
  },

  async pickFile(title: string, filters?: { name: string; extensions: string[] }[]): Promise<string | null> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Pick Local File");
    const result = await open({ directory: false, multiple: false, title, filters });
    return typeof result === "string" ? result : null;
  },

  async pickSavePath(defaultPath: string, filters: { name: string; extensions: string[] }[]): Promise<string | null> {
    if (IS_PREVIEW_MODE) throw previewUnavailableError("Save File Dialog");
    const result = await save({ defaultPath, filters });
    return typeof result === "string" ? result : null;
  },
};
