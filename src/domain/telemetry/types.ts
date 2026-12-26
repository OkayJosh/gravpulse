export type ProviderSlug = "antigravity" | "claude" | "grok" | "codex";
export type RingLens = "models" | "providers";
export type DrawerTab = "projects" | "efficiency" | "pricing";
export type RateSource = "builtin" | "override" | "estimated";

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
  inputPerM: number;
  cachedPerM: number;
  outputPerM: number;
  rateSource: RateSource;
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

export interface ProjectShare {
  name: string;
  calls: number;
  inputTotal: number;
  outputTotal: number;
  reasoningTokens: number;
  totalTokens: number;
  tokenSharePercent: number;
  estimatedCostUsd: number;
  providers: ProviderSlug[];
}

export interface LowCacheSession {
  provider: ProviderSlug;
  sessionId: string;
  project: string | null;
  calls: number;
  totalTokens: number;
  cacheHitPercent: number;
}

export interface EfficiencyMetrics {
  cacheHitPercent: number;
  cachedInput: number;
  uncachedInput: number;
  reasoningTokens: number;
  outputTokens: number;
  reasoningRatioPercent: number;
  lowCacheSessionCount: number;
  lowCacheSessions: LowCacheSession[];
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
  projects: ProjectShare[];
  efficiency: EfficiencyMetrics;
}

export type HoverFocus =
  | { kind: "none" }
  | { kind: "input" }
  | { kind: "output" }
  | { kind: "model"; slug: string }
  | { kind: "provider"; slug: ProviderSlug };
