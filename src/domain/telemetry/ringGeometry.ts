import type { ModelShare } from "./types";

export const RING_RADII = {
  outer: 230,
  middle: 182,
  inner: 136,
} as const;

export const MODEL_COLORS: Record<string, string> = {
  "gemini-3.8-flash": "#38bdf8",
  "gemini-4-neon": "#34d399",
  "gemini-4-hydrogen": "#818cf8",
  "gemini-4-argon": "#fbbf24",
  "gemini-4-carbon": "#f97316",
  "claude-opus-5.5": "#fb7185",
  other: "#94a3b8",
};

export function colorForModel(slug: string): string {
  return MODEL_COLORS[slug] ?? MODEL_COLORS.other;
}

export function circumference(radius: number): number {
  return 2 * Math.PI * radius;
}

export interface ComparisonArcGeometry {
  radius: number;
  circumference: number;
  activeLength: number;
  ghostLength: number;
  activeDashArray: string;
  ghostDashArray: string;
}

/**
 * Computes SVG stroke-dasharray lengths for a monthly comparison ring.
 * The larger of (current, previous) maps to `maxCoverage` (default 86% of circumference)
 * so the ring breathes visually without closing into a solid circle, and the smaller
 * value scales proportionally against it.
 */
export function computeComparisonArcs(
  radius: number,
  currentTokens: number,
  previousTokens: number,
  maxCoverage = 0.86
): ComparisonArcGeometry {
  const c = circumference(radius);
  const safeCur = Math.max(0, currentTokens);
  const safePrev = Math.max(0, previousTokens);
  const ceiling = Math.max(safeCur, safePrev);

  if (ceiling === 0) {
    return {
      radius,
      circumference: c,
      activeLength: 0,
      ghostLength: 0,
      activeDashArray: `0 ${c.toFixed(2)}`,
      ghostDashArray: `0 ${c.toFixed(2)}`,
    };
  }

  const activeRatio = (safeCur / ceiling) * maxCoverage;
  const ghostRatio = (safePrev / ceiling) * maxCoverage;

  // Ensure non-zero baselines remain visible as a subtle arc
  const activeLength = safeCur > 0 ? Math.max(12, c * activeRatio) : 0;
  const ghostLength = safePrev > 0 ? Math.max(12, c * ghostRatio) : 0;

  return {
    radius,
    circumference: c,
    activeLength,
    ghostLength,
    activeDashArray: `${activeLength.toFixed(2)} ${c.toFixed(2)}`,
    ghostDashArray: `${ghostLength.toFixed(2)} ${c.toFixed(2)}`,
  };
}

export interface ModelArcSegment {
  slug: string;
  displayName: string;
  color: string;
  tokenSharePercent: number;
  callSharePercent: number;
  calls: number;
  totalTokens: number;
  estimatedCostUsd: number;
  dashArray: string;
  dashOffset: number;
}

/**
 * Splits the inner ring circumference into cleanly spaced glowing arcs per model family.
 */
export function computeModelSegments(
  radius: number,
  models: ModelShare[],
  gapPx = 5
): ModelArcSegment[] {
  const c = circumference(radius);
  const nonEmpty = models.filter((m) => m.totalTokens > 0);
  if (nonEmpty.length === 0) return [];

  const totalTokens = nonEmpty.reduce((acc, m) => acc + m.totalTokens, 0);
  const totalGap = nonEmpty.length > 1 ? gapPx * nonEmpty.length : 0;
  const usable = Math.max(0, c - totalGap);

  let cursor = 0;
  return nonEmpty.map((model) => {
    const rawLen = (model.totalTokens / totalTokens) * usable;
    const segmentLen = Math.max(4, rawLen);
    const dashOffset = -cursor;
    cursor += segmentLen + (nonEmpty.length > 1 ? gapPx : 0);

    return {
      slug: model.slug,
      displayName: model.displayName,
      color: colorForModel(model.slug),
      tokenSharePercent: model.tokenSharePercent,
      callSharePercent: model.callSharePercent,
      calls: model.calls,
      totalTokens: model.totalTokens,
      estimatedCostUsd: model.estimatedCostUsd,
      dashArray: `${segmentLen.toFixed(2)} ${c.toFixed(2)}`,
      dashOffset: Number(dashOffset.toFixed(2)),
    };
  });
}
