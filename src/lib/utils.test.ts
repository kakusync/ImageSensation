import { describe, expect, it } from "vitest";
import {
  estimateTokenCount,
  estimateVramWarning,
  formatBytes,
  formatMib,
  SD15_ASPECT_PRESETS,
  SDXL_ASPECT_PRESETS,
} from "./utils";

describe("Aether Studio utilities", () => {
  it("formats byte and MiB sizes honestly", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(1024 * 1024 * 1024 * 6.5)).toBe("6.50 GB");
    expect(formatMib(null)).toBe("--");
    expect(formatMib(8192)).toBe("8.0 GB");
  });

  it("estimates token count", () => {
    expect(estimateTokenCount("")).toBe(0);
    expect(estimateTokenCount("editorial studio portrait, soft light")).toBeGreaterThan(4);
  });

  it("provides distinct native aspect presets for SDXL and SD 1.5", () => {
    expect(SDXL_ASPECT_PRESETS[0]).toMatchObject({ width: 1024, height: 1024 });
    expect(SD15_ASPECT_PRESETS[0]).toMatchObject({ width: 512, height: 512 });
  });

  it("computes heuristic VRAM warnings against free VRAM", () => {
    const unknown = estimateVramWarning({
      architecture: "SDXL",
      width: 1024,
      height: 1024,
      vramFreeMib: null,
      vramTotalMib: null,
    });
    expect(unknown.level).toBe("unknown");

    const ok = estimateVramWarning({
      architecture: "SD 1.5",
      width: 512,
      height: 512,
      vramFreeMib: 7200,
      vramTotalMib: 8192,
    });
    expect(ok.level).toBe("ok");

    const high = estimateVramWarning({
      architecture: "FLUX",
      width: 1024,
      height: 1024,
      vramFreeMib: 7200,
      vramTotalMib: 8192,
    });
    expect(high.level).toBe("high");
  });
});
