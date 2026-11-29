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

  it("falls back to neutral color for unknown model slugs", () => {
    expect(colorForModel("gemini-4-neon")).toBe("#34d399");
    expect(colorForModel("unknown-model")).toBe("#94a3b8");
  });
});
