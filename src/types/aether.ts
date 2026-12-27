export type WorkspaceId =
  | "create"
  | "explore"
  | "library"
  | "gallery"
  | "activity"
  | "settings";

export interface AppErrorPayload {
  code: string;
  title: string;
  message: string;
  workPreserved: boolean;
  recoveryActions: string[];
  details?: string | null;
}

export interface CredentialStatus {
  key: string;
  configured: boolean;
  hint: string | null;
  backend: string;
  supported: boolean;
}

export interface AppSettings {
  onboardingCompleted: boolean;
  forgeUrl: string;
  managedLaunchEnabled: boolean;
  forgeDir: string;
  forgePythonPath: string;
  forgeScriptPath: string;
  forgeExtraArgs: string;
  executionProfile: string;
  modelsRootDir: string;
  outputsDir: string;
  saveJsonSidecar: boolean;
  stripMetadataOnExport: boolean;
  sidebarCollapsed: boolean;
  privacyBlurDefault: boolean;
}

export interface ExecutionProfileSpec {
  id: string;
  name: string;
  summary: string;
  precision: string;
  attention: string;
  batchSize: number;
  sequentialBatching: boolean;
  lazyLoading: boolean;
  maxActiveCheckpoints: number;
  vaeTiling: boolean;
  vaeSlicing: boolean;
  attentionSlicing: boolean;
  cpuOffload: string;
  ramCachePolicy: string;
  speedPenaltyNote: string | null;
}

export interface HardwareSnapshot {
  nvmlAvailable: boolean;
  nvmlStatus: string;
  gpuName: string | null;
  vramTotalMib: number | null;
  vramUsedMib: number | null;
  vramFreeMib: number | null;
  gpuUtilizationPct: number | null;
  gpuTempC: number | null;
  gpuPowerW: number | null;
  cudaDriverVersion: string | null;
  nvidiaDriverVersion: string | null;
  computeCapability: string | null;
  nativeFp8TensorCores: boolean | null;
  cpuName: string;
  cpuPhysicalCores: number | null;
  cpuLogicalThreads: number;
  ramTotalMib: number;
  ramUsedMib: number;
  ramAvailableMib: number;
  recommendedProfile: string;
  recommendedReason: string;
  dwmHeadroomNote: string;
  nonInterventionNote: string;
  availableDiskGb: number | null;
}

export interface BootstrapInfo {
  appVersion: string;
  dataDir: string;
  dbPath: string;
  schemaVersion: number;
  settings: AppSettings;
  hardware: HardwareSnapshot;
  profiles: ExecutionProfileSpec[];
  modelCount: number;
  civitaiTokenStatus: CredentialStatus;
  civitaiRedTokenStatus: CredentialStatus;
  lawfulUseNotice: string;
}

export interface BackendHealth {
  connected: boolean;
  mode: "attached" | "managed" | "disconnected" | string;
  url: string;
  flavor: string;
  version: string | null;
  activeCheckpoint: string | null;
  activeVae: string | null;
  managedPid: number | null;
  latencyMs: number | null;
  statusMessage: string;
}

export interface BackendCapabilities {
  detectedFlavor: string;
  supportsTxt2Img: boolean;
  supportsImg2Img: boolean;
  supportsUnloadCheckpoint: boolean;
  supportsReloadCheckpoint: boolean;
  supportsServerKill: boolean;
  supportsSchedulersApi: boolean;
  supportsMemoryApi: boolean;
  supportsControlnet: boolean;
  supportsAdetailer: boolean;
  supportsRestoreFaces: boolean;
  samplers: string[];
  schedulers: string[];
  activeCmdFlags: string[];
}

export interface BackendModelItem {
  title: string;
  modelName: string;
  hash: string | null;
  sha256: string | null;
  filename: string | null;
  architectureHint: string | null;
}

export interface BackendLoraItem {
  name: string;
  alias: string | null;
  path: string | null;
}

export interface BackendVaeItem {
  modelName: string;
  filename: string | null;
}

export interface ForgeConnectConfig {
  url: string;
  managedLaunchEnabled: boolean;
  forgeDir: string;
  forgePythonPath: string;
  forgeScriptPath: string;
  forgeExtraArgs: string;
  executionProfile: string;
}

export interface Txt2ImgRequest {
  prompt: string;
  negativePrompt: string;
  checkpointTitle: string | null;
  vaeName: string | null;
  sampler: string;
  scheduler: string;
  steps: number;
  cfgScale: number;
  seed: number;
  width: number;
  height: number;
  clipSkip: number | null;
  batchCount: number;
  restoreFaces: boolean;
}

export interface GenerationProgress {
  active: boolean;
  progress: number;
  etaSeconds: number | null;
  samplingStep: number | null;
  samplingSteps: number | null;
  jobName: string | null;
  iterationsPerSec: number | null;
  currentImageBase64: string | null;
  batchIndex: number;
  batchCount: number;
}

export interface BackendMemoryUsage {
  vramUsedMib: number | null;
  vramTotalMib: number | null;
  vramFreeMib: number | null;
  ramUsedMib: number | null;
  ramTotalMib: number | null;
  source: string;
}

export interface BackendDiagnostics {
  url: string;
  mode: string;
  health: BackendHealth;
  capabilities: BackendCapabilities;
  manualLaunchHint: string;
  recentError: string | null;
}

export interface ModelDirectory {
  id: string;
  path: string;
  label: string;
  category: string;
  inPlace: boolean;
  isAvailable: boolean;
  lastScannedAt: string | null;
  modelCount: number;
}

export interface LocalModelRecord {
  id: string;
  directoryId: string | null;
  name: string;
  fileName: string;
  filePath: string;
  modelType: string;
  architecture: string;
  format: string;
  fileSizeBytes: number;
  sha256: string | null;
  isPickleWarning: boolean;
  isAvailable: boolean;
  tensorCount: number | null;
  metadataSummary: string | null;
  classificationReason: string;
  lastSeenAt: string;
}

export interface ScanReport {
  directoriesScanned: number;
  directoriesUnavailable: number;
  modelsIndexed: number;
  pickleWarnings: number;
  markedUnavailable: number;
  errors: string[];
}

export interface GenerationRecord {
  id: string;
  createdAt: string;
  prompt: string;
  negativePrompt: string;
  checkpointName: string;
  checkpointHash: string | null;
  architecture: string;
  vaeName: string | null;
  sampler: string;
  scheduler: string;
  steps: number;
  cfgScale: number;
  seed: number;
  width: number;
  height: number;
  clipSkip: number | null;
  batchIndex: number;
  batchCount: number;
  executionProfile: string;
  backendName: string;
  backendVersion: string | null;
  generationTimeMs: number;
  imageId: string;
  filePath: string;
  fileName: string;
  pnginfoText: string;
  fileExists: boolean;
}

export interface GenerateBatchResult {
  generations: GenerationRecord[];
  cancelled: boolean;
  completedCount: number;
  requestedCount: number;
}

export interface LogEntry {
  timestamp: string;
  level: string;
  source: string;
  message: string;
}
