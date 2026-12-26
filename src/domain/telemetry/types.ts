export type ProviderSlug = "antigravity" | "claude" | "grok" | "codex";

export interface MonthlyComparison {
  currentMonthLabel: string;
  previousMonthLabel: string;
  currentTokens: number;
  previousTokens: number;
  currentUncached: number;
  currentCached: number;
  deltaPercent: number | null;
}

export interface ModelShare {
  slug: string;
  displayName: string;
  calls: number;
  callSharePercent: number;
  inputUncached: number;
  inputCached: number;
  inputTotal: number;
  outputTotal: number;
  totalTokens: number;
  tokenSharePercent: number;
  estimatedCostUsd: number;
  postIntroCostUsd: number;
}

export interface ProviderSummary {
  slug: ProviderSlug;
  displayName: string;
  calls: number;
  callSharePercent: number;
  inputTotal: number;
  outputTotal: number;
  totalTokens: number;
  tokenSharePercent: number;
  estimatedCostUsd: number;
}

export interface TelemetrySnapshot {
  activeProvider: ProviderSlug | null;
  currentMonth: string;
  currentMonthLabel: string;
  previousMonth: string;
  previousMonthLabel: string;
  totalCalls: number;
  deduplicatedCalls: number;
  totalTokens: number;
  totalInput: number;
  totalOutput: number;
  cacheHitPercent: number;
  estimatedCostUsd: number;
  postIntroCostUsd: number;
  inputComparison: MonthlyComparison;
  outputComparison: MonthlyComparison;
  modelShares: ModelShare[];
  providers: ProviderSummary[];
}

export type HoverFocus =
  | { kind: "none" }
  | { kind: "input" }
  | { kind: "output" }
  | { kind: "model"; slug: string };
