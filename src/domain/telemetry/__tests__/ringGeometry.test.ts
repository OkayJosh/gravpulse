import { describe, expect, it } from "vitest";
import {
  circumference,
  colorForModel,
  computeComparisonArcs,
  computeModelSegments,
  RING_RADII,
} from "../ringGeometry";
import { DEMO_SNAPSHOT } from "@/application/telemetry/gateway";

describe("ringGeometry", () => {
  it("scales comparison arcs proportionally against the max month", () => {
    const geom = computeComparisonArcs(RING_RADII.outer, 4_000, 1_000, 0.8);
    const c = circumference(RING_RADII.outer);

    expect(geom.activeLength).toBeCloseTo(c * 0.8, 2);
    expect(geom.ghostLength).toBeCloseTo(c * 0.2, 2);
    expect(geom.activeLength).toBeGreaterThan(geom.ghostLength);
  });

  it("handles zero-token comparisons without NaN", () => {
    const geom = computeComparisonArcs(RING_RADII.middle, 0, 0);
    expect(geom.activeLength).toBe(0);
    expect(geom.ghostLength).toBe(0);
    expect(geom.activeDashArray.startsWith("0 ")).toBe(true);
  });

  it("splits inner ring segments with non-overlapping offsets", () => {
    const segments = computeModelSegments(
      RING_RADII.inner,
      DEMO_SNAPSHOT.modelShares,
      5
    );
    expect(segments).toHaveLength(DEMO_SNAPSHOT.modelShares.length);
    expect(segments[0].dashOffset).toBe(0);
    for (let i = 1; i < segments.length; i++) {
      expect(segments[i].dashOffset).toBeLessThan(segments[i - 1].dashOffset);
    }
  });

  it("assigns deterministic distinct colors for unknown newly released model slugs", () => {
    expect(colorForModel("gemini-4-neon")).toBe("#34d399");
    expect(colorForModel("other")).toBe("#94a3b8");
    expect(colorForModel("unknown")).toBe("#94a3b8");

    const novelA = colorForModel("claude-sonnet-6-0");
    const novelA2 = colorForModel("claude-sonnet-6-0");
    expect(novelA).toBe(novelA2);
    expect(novelA).not.toBe("#94a3b8");
    expect(novelA).toMatch(/^#[0-9a-f]{6}$/i);
  });
});
