import { create } from "zustand";
import type {
  AppErrorPayload,
  GenerationProgress,
  GenerationRecord,
  WorkspaceId,
} from "@/types/aether";

export interface PromptDraft {
  prompt: string;
  negativePrompt: string;
  checkpointTitle: string | null;
  checkpointArchitecture: string;
  vaeName: string | null;
  sampler: string;
  scheduler: string;
  steps: number;
  cfgScale: number;
  seed: number;
  width: number;
  height: number;
  aspectLocked: boolean;
  clipSkip: number | null;
  batchCount: number;
  restoreFaces: boolean;
}

export interface AetherUiState {
  activeWorkspace: WorkspaceId;
  activityTab: "queue" | "downloads" | "logs";
  settingsSection: "backend" | "hardware" | "directories" | "security" | "diagnostics";
  sidebarCollapsed: boolean;
  showOnboarding: boolean;
  draft: PromptDraft;
  promptHistory: string[];
  undoStack: string[];
  redoStack: string[];
  selectedGenerationId: string | null;
  isGenerating: boolean;
  liveProgress: GenerationProgress | null;
  lastError: AppErrorPayload | null;
  notice: { level: "info" | "success" | "warning"; text: string } | null;

  setWorkspace: (w: WorkspaceId) => void;
  setActivityTab: (t: "queue" | "downloads" | "logs") => void;
  setSettingsSection: (s: "backend" | "hardware" | "directories" | "security" | "diagnostics") => void;
  setSidebarCollapsed: (c: boolean) => void;
  setShowOnboarding: (open: boolean) => void;
  updateDraft: (patch: Partial<PromptDraft>) => void;
  setPromptWithUndo: (next: string) => void;
  undoPrompt: () => void;
  redoPrompt: () => void;
  pushPromptHistory: (prompt: string) => void;
  reuseFromGeneration: (gen: GenerationRecord) => void;
  setSelectedGenerationId: (id: string | null) => void;
  setGenerating: (active: boolean) => void;
  setLiveProgress: (p: GenerationProgress | null) => void;
  setError: (e: AppErrorPayload | null) => void;
  setNotice: (n: { level: "info" | "success" | "warning"; text: string } | null) => void;
}

const DEFAULT_DRAFT: PromptDraft = {
  prompt: "",
  negativePrompt: "",
  checkpointTitle: null,
  checkpointArchitecture: "SDXL",
  vaeName: null,
  sampler: "DPM++ 2M",
  scheduler: "Karras",
  steps: 28,
  cfgScale: 6.5,
  seed: -1,
  width: 1024,
  height: 1024,
  aspectLocked: false,
  clipSkip: null,
  batchCount: 1,
  restoreFaces: false,
};

export const useAetherStore = create<AetherUiState>((set) => ({
  activeWorkspace: "create",
  activityTab: "queue",
  settingsSection: "backend",
  sidebarCollapsed: false,
  showOnboarding: false,
  draft: DEFAULT_DRAFT,
  promptHistory: [],
  undoStack: [],
  redoStack: [],
  selectedGenerationId: null,
  isGenerating: false,
  liveProgress: null,
  lastError: null,
  notice: null,

  setWorkspace: (activeWorkspace) => set({ activeWorkspace }),
  setActivityTab: (activityTab) => set({ activityTab }),
  setSettingsSection: (settingsSection) => set({ settingsSection }),
  setSidebarCollapsed: (sidebarCollapsed) => set({ sidebarCollapsed }),
  setShowOnboarding: (showOnboarding) => set({ showOnboarding }),
  updateDraft: (patch) => set((s) => ({ draft: { ...s.draft, ...patch } })),
  setPromptWithUndo: (next) =>
    set((s) => ({
      draft: { ...s.draft, prompt: next },
      undoStack: [...s.undoStack.slice(-49), s.draft.prompt],
      redoStack: [],
    })),
  undoPrompt: () =>
    set((s) => {
      if (s.undoStack.length === 0) return s;
      const prev = s.undoStack[s.undoStack.length - 1];
      return {
        draft: { ...s.draft, prompt: prev },
        undoStack: s.undoStack.slice(0, -1),
        redoStack: [...s.redoStack.slice(-49), s.draft.prompt],
      };
    }),
  redoPrompt: () =>
    set((s) => {
      if (s.redoStack.length === 0) return s;
      const next = s.redoStack[s.redoStack.length - 1];
      return {
        draft: { ...s.draft, prompt: next },
        undoStack: [...s.undoStack.slice(-49), s.draft.prompt],
        redoStack: s.redoStack.slice(0, -1),
      };
    }),
  pushPromptHistory: (prompt) =>
    set((s) => {
      const trimmed = prompt.trim();
      if (!trimmed) return s;
      const deduped = [trimmed, ...s.promptHistory.filter((p) => p !== trimmed)].slice(0, 30);
      return { promptHistory: deduped };
    }),
  reuseFromGeneration: (gen) =>
    set({
      activeWorkspace: "create",
      selectedGenerationId: gen.id,
      draft: {
        prompt: gen.prompt,
        negativePrompt: gen.negativePrompt,
        checkpointTitle: gen.checkpointName,
        checkpointArchitecture: gen.architecture || "Unknown",
        vaeName: gen.vaeName,
        sampler: gen.sampler,
        scheduler: gen.scheduler,
        steps: gen.steps,
        cfgScale: gen.cfgScale,
        seed: gen.seed,
        width: gen.width,
        height: gen.height,
        aspectLocked: false,
        clipSkip: gen.clipSkip,
        batchCount: 1,
        restoreFaces: false,
      },
      notice: { level: "info", text: `Restored generation parameters (seed ${gen.seed}).` },
    }),
  setSelectedGenerationId: (selectedGenerationId) => set({ selectedGenerationId }),
  setGenerating: (isGenerating) => set({ isGenerating }),
  setLiveProgress: (liveProgress) => set({ liveProgress }),
  setError: (lastError) => set({ lastError }),
  setNotice: (notice) => set({ notice }),
}));
