import type { ModelShare } from "./types";

export const RING_RADII = {
  outer: 230,
  middle: 182,
  inner: 136,
} as const;

export const MODEL_COLORS: Record<string, string> = {
  // Google Gemini (Antigravity)
  "gemini-3.8-flash": "#38bdf8",
  "gemini-4-neon": "#34d399",
  "gemini-4-hydrogen": "#818cf8",
  "gemini-4-argon": "#fbbf24",
  "gemini-4-carbon": "#f97316",
  // Anthropic Claude
  "claude-opus-5.5": "#fb7185",
  "claude-opus": "#f43f5e",
  "claude-sonnet": "#fb923c",
  "claude-haiku": "#fda4af",
  "claude-fable": "#e879f9",
  // xAI Grok
  "grok-4.7": "#facc15",
  "grok-4.3": "#eab308",
  "grok-build": "#a3e635",
  // OpenAI Codex / GPT
  "gpt-5.5": "#2dd4bf",
  "gpt-5.4": "#14b8a6",
  "gpt-5.4-mini": "#5eead4",
  "gpt-5.3-codex": "#06b6d4",
  "gpt-5.2-codex": "#0ea5e9",
  "gpt-5.1-codex": "#3b82f6",
  "gpt-5.1-codex-mini": "#60a5fa",
  "gpt-5.1": "#6366f1",
  "gpt-5-codex": "#0284c7",
  "gpt-4.1": "#a78bfa",
  "gpt-4": "#93c5fd",
  other: "#94a3b8",
};

export const PROVIDER_COLORS: Record<string, string> = {
  antigravity: "#22d3ee",
  claude: "#fb923c",
  grok: "#facc15",
  codex: "#2dd4bf",
};

const DYNAMIC_PALETTE = [
  "#38bdf8",
  "#34d399",
  "#fb923c",
  "#2dd4bf",
  "#fb7185",
  "#facc15",
  "#a78bfa",
  "#a3e635",
  "#60a5fa",
  "#e879f9",
  "#fbbf24",
  "#4ade80",
] as const;

/**
 * Generates a stable, harmonious high-contrast color for newly released/unlisted model slugs
 * so they remain visually distinct on the inner ring instead of sharing flat gray.
 */
export function dynamicColorForSlug(slug: string): string {
  let hash = 2166136261;
  for (let i = 0; i < slug.length; i++) {
    hash ^= slug.charCodeAt(i);
    hash = Math.imul(hash, 16777619);
  }
  const idx = Math.abs(hash) % DYNAMIC_PALETTE.length;
  return DYNAMIC_PALETTE[idx];
}

export function colorForModel(slug: string): string {
  const known = MODEL_COLORS[slug];
  if (known) return known;
  if (!slug || slug === "unknown" || slug === "other") {
    return MODEL_COLORS.other;
  }
  return dynamicColorForSlug(slug);
}

export function colorForProvider(slug: string): string {
  return PROVIDER_COLORS[slug] ?? MODEL_COLORS.other;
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
 * When more than 6 models are present, tiny tail slices (< 1.5%) are grouped into a single
 * clean "Other" arc so the ring never degenerates into cramped sliver ticks.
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

  let grouped: ModelShare[] = nonEmpty;
  if (nonEmpty.length > 6) {
    const primary: ModelShare[] = [];
    const tail: ModelShare[] = [];
    for (const m of nonEmpty) {
      const share = (m.totalTokens / totalTokens) * 100;
      if (share >= 1.5 || primary.length < 4) {
        primary.push(m);
      } else {
        tail.push(m);
      }
    }
    if (tail.length > 1) {
      const tailTokens = tail.reduce((a, m) => a + m.totalTokens, 0);
      const tailCalls = tail.reduce((a, m) => a + m.calls, 0);
      const tailCost = tail.reduce((a, m) => a + m.estimatedCostUsd, 0);
      primary.push({
        ...tail[0],
        slug: "other",
        displayName: `Other (${tail.length})`,
        calls: tailCalls,
        callSharePercent: tail.reduce((a, m) => a + m.callSharePercent, 0),
        totalTokens: tailTokens,
        tokenSharePercent: Number(((tailTokens / totalTokens) * 100).toFixed(1)),
        estimatedCostUsd: tailCost,
      });
      grouped = primary;
    }
  }

  const totalGap = grouped.length > 1 ? gapPx * grouped.length : 0;
  const usable = Math.max(0, c - totalGap);

  let cursor = 0;
  return grouped.map((model) => {
    const rawLen = (model.totalTokens / totalTokens) * usable;
    const segmentLen = Math.max(6, rawLen);
    const dashOffset = -cursor;
    cursor += segmentLen + (grouped.length > 1 ? gapPx : 0);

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
