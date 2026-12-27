/**
 * STRICTLY ISOLATED BROWSER PREVIEW SHIM (Directive 01.2).
 *
 * Used ONLY when the React UI runs inside a plain browser sandbox without Tauri 2 IPC.
 * NEVER fabricates GPU telemetry, generation outputs, progress, or Civitai results.
 */
import type {
  AppErrorPayload,
  AppSettings,
  BackendCapabilities,
  BackendDiagnostics,
  BackendHealth,
  BootstrapInfo,
  CredentialStatus,
  ExecutionProfileSpec,
  HardwareSnapshot,
  LogEntry,
} from "@/types/aether";

const PREVIEW_STORAGE_KEY = "aether_studio_preview_settings_v1";

const previewProfiles: ExecutionProfileSpec[] = [
  {
    id: "automatic",
    name: "Automatic",
    summary: "Selects the safest profile from detected runtime VRAM and GPU capabilities.",
    precision: "Auto (FP16 on Ampere+)",
    attention: "SDPA",
    batchSize: 1,
    sequentialBatching: true,
    lazyLoading: true,
    maxActiveCheckpoints: 1,
    vaeTiling: true,
    vaeSlicing: true,
    attentionSlicing: false,
    cpuOffload: "Adaptive",
    ramCachePolicy: "Bounded",
    speedPenaltyNote: null,
  },
  {
    id: "balanced_8gb",
    name: "Balanced 8GB",
    summary: "Default for 8 GB NVIDIA Ampere / equivalent GPUs. Leaves headroom for Windows DWM.",
    precision: "FP16",
    attention: "PyTorch SDPA",
    batchSize: 1,
    sequentialBatching: true,
    lazyLoading: true,
    maxActiveCheckpoints: 1,
    vaeTiling: true,
    vaeSlicing: true,
    attentionSlicing: false,
    cpuOffload: "Selective on pressure",
    ramCachePolicy: "Bounded system RAM cache",
    speedPenaltyNote: null,
  },
  {
    id: "maximum_performance",
    name: "Maximum Performance",
    summary: "Prioritizes throughput when ample free VRAM is verified by NVML.",
    precision: "FP16",
    attention: "PyTorch SDPA / xFormers",
    batchSize: 1,
    sequentialBatching: false,
    lazyLoading: true,
    maxActiveCheckpoints: 1,
    vaeTiling: false,
    vaeSlicing: false,
    attentionSlicing: false,
    cpuOffload: "None",
    ramCachePolicy: "Bounded warm cache",
    speedPenaltyNote: "Higher OOM risk on 8 GB GPUs at SDXL or high resolutions.",
  },
  {
    id: "low_vram",
    name: "Low VRAM",
    summary: "Attention slicing, aggressive VAE tiling, and sequential CPU offload.",
    precision: "FP16",
    attention: "Attention Slicing",
    batchSize: 1,
    sequentialBatching: true,
    lazyLoading: true,
    maxActiveCheckpoints: 1,
    vaeTiling: true,
    vaeSlicing: true,
    attentionSlicing: true,
    cpuOffload: "Sequential CPU offload",
    ramCachePolicy: "Bounded",
    speedPenaltyNote: "Noticeably slower generation (typically 2x–4x) due to CPU/GPU layer transfers.",
  },
  {
    id: "maximum_quality",
    name: "Maximum Quality",
    summary: "Full precision decode preferences with conservative tiling only when needed.",
    precision: "FP16 (BF16 if verified)",
    attention: "PyTorch SDPA",
    batchSize: 1,
    sequentialBatching: true,
    lazyLoading: true,
    maxActiveCheckpoints: 1,
    vaeTiling: true,
    vaeSlicing: true,
    attentionSlicing: false,
    cpuOffload: "Selective",
    ramCachePolicy: "Bounded",
    speedPenaltyNote: "May require longer decode times on 8 GB VRAM.",
  },
  {
    id: "custom",
    name: "Custom",
    summary: "User-managed Forge launch flags and runtime overrides.",
    precision: "User-defined",
    attention: "User-defined",
    batchSize: 1,
    sequentialBatching: true,
    lazyLoading: true,
    maxActiveCheckpoints: 1,
    vaeTiling: true,
    vaeSlicing: true,
    attentionSlicing: false,
    cpuOffload: "User-defined",
    ramCachePolicy: "Bounded",
    speedPenaltyNote: null,
  },
];

const defaultSettings: AppSettings = {
  onboardingCompleted: false,
  forgeUrl: "http://127.0.0.1:7860",
  managedLaunchEnabled: false,
  forgeDir: "",
  forgePythonPath: "",
  forgeScriptPath: "",
  forgeExtraArgs: "",
  executionProfile: "balanced_8gb",
  modelsRootDir: "(Unavailable in browser preview)",
  outputsDir: "(Unavailable in browser preview)",
  saveJsonSidecar: false,
  stripMetadataOnExport: false,
  sidebarCollapsed: false,
  privacyBlurDefault: true,
};

export function previewUnavailableError(action: string): AppErrorPayload {
  return {
    code: "PREVIEW_MODE_UNAVAILABLE",
    title: "Native desktop runtime required",
    message: `"${action}" cannot run in browser preview mode because there is no local Tauri/Rust backend, NVML GPU binding, SQLite database, or Windows Credential Manager connected.`,
    workPreserved: true,
    recoveryActions: [
      "Launch Aether Studio as a Windows desktop app via `npm run tauri:dev` or the built `.exe`.",
      "Do not expect simulated images or fabricated telemetry in preview mode.",
    ],
  };
}

export function loadPreviewSettings(): AppSettings {
  try {
    const raw = localStorage.getItem(PREVIEW_STORAGE_KEY);
    if (!raw) return { ...defaultSettings };
    return { ...defaultSettings, ...(JSON.parse(raw) as Partial<AppSettings>) };
  } catch {
    return { ...defaultSettings };
  }
}

export function savePreviewSettings(settings: AppSettings): AppSettings {
  try {
    localStorage.setItem(PREVIEW_STORAGE_KEY, JSON.stringify(settings));
  } catch {
    // Ignore storage quota errors in sandboxed preview
  }
  return settings;
}

export function getPreviewHardware(): HardwareSnapshot {
  return {
    nvmlAvailable: false,
    nvmlStatus: "Unavailable in browser preview (no Tauri / NVML binding)",
    gpuName: null,
    vramTotalMib: null,
    vramUsedMib: null,
    vramFreeMib: null,
    gpuUtilizationPct: null,
    gpuTempC: null,
    gpuPowerW: null,
    cudaDriverVersion: null,
    nvidiaDriverVersion: null,
    computeCapability: null,
    nativeFp8TensorCores: null,
    cpuName: "Unavailable in browser preview",
    cpuPhysicalCores: null,
    cpuLogicalThreads: 0,
    ramTotalMib: 0,
    ramUsedMib: 0,
    ramAvailableMib: 0,
    recommendedProfile: "balanced_8gb",
    recommendedReason: "Default profile shown; run the Tauri 2 desktop binary for real NVML hardware detection.",
    dwmHeadroomNote: "Windows DWM & desktop apps typically reserve ~0.6–1.2 GB VRAM.",
    nonInterventionNote:
      "Aether Studio never alters NVIDIA driver settings, GPU wattage/TGP, MUX switch, BIOS, or Windows power plans.",
    availableDiskGb: null,
  };
}

export function getPreviewBootstrap(): BootstrapInfo {
  const mkCred = (key: string): CredentialStatus => ({
    key,
    configured: false,
    hint: null,
    backend: "unavailable_in_browser_preview",
    supported: false,
  });

  return {
    appVersion: "0.1.0-preview",
    dataDir: "(Unavailable in browser preview)",
    dbPath: "(Unavailable in browser preview)",
    schemaVersion: 1,
    settings: loadPreviewSettings(),
    hardware: getPreviewHardware(),
    profiles: previewProfiles,
    modelCount: 0,
    civitaiTokenStatus: mkCred("civitai_api_token"),
    civitaiRedTokenStatus: mkCred("civitai_red_api_token"),
    lawfulUseNotice:
      "Users are responsible for lawful local use and complying with applicable model licenses.",
  };
}

export function getPreviewHealth(url: string): BackendHealth {
  return {
    connected: false,
    mode: "disconnected",
    url,
    flavor: "Unknown",
    version: null,
    activeCheckpoint: null,
    activeVae: null,
    managedPid: null,
    latencyMs: null,
    statusMessage: "Preview mode — no local backend connected",
  };
}

export function getPreviewCapabilities(): BackendCapabilities {
  return {
    detectedFlavor: "Unknown",
    supportsTxt2Img: false,
    supportsImg2Img: false,
    supportsUnloadCheckpoint: false,
    supportsReloadCheckpoint: false,
    supportsServerKill: false,
    supportsSchedulersApi: false,
    supportsMemoryApi: false,
    supportsControlnet: false,
    supportsAdetailer: false,
    supportsRestoreFaces: false,
    samplers: [],
    schedulers: [],
    activeCmdFlags: [],
  };
}

export function getPreviewDiagnostics(url: string): BackendDiagnostics {
  return {
    url,
    mode: "disconnected",
    health: getPreviewHealth(url),
    capabilities: getPreviewCapabilities(),
    manualLaunchHint: "Run the Tauri 2 Windows desktop build to connect to Forge on 127.0.0.1.",
    recentError: "Browser preview mode has no native backend IPC.",
  };
}

export function getPreviewLogs(): LogEntry[] {
  return [
    {
      timestamp: new Date().toISOString(),
      level: "WARN",
      source: "preview-shim",
      message:
        "Running in browser PREVIEW / MOCK MODE. No local GPU, NVML, SQLite, Credential Manager, or Forge backend is connected.",
    },
  ];
}
