export type ProviderSlug = "antigravity" | "claude" | "grok" | "codex";
export type RingLens = "models" | "providers";
export type DrawerTab = "projects" | "efficiency" | "pricing" | "hotpaths";
export type RateSource = "builtin" | "override" | "estimated";

export type ToolPolicy = "eager" | "lazy" | "prune";
export type JobStatus = "healthy" | "needs_repair" | "paused";

export interface GraduatedJobSummary {
  slug: string;
  bundle_dir: string;
  schedule_cron: string | null;
  schedule_label: string | null;
  status: JobStatus;
  total_runs: number;
  successful_runs: number;
  streak_runs: number;
  baseline_cost_usd: number;
  baseline_tokens: number;
  total_avoided_cost_usd: number;
  total_avoided_tokens: number;
  last_run_at: string | null;
  last_exit_code: number | null;
  last_error_excerpt: string | null;
}

export interface HotPathCluster {
  cluster_id: string;
  slug: string;
  normalized_template: string;
  invocations: number;
  error_count: number;
  retry_rate: number;
  attributed_cost_usd: number;
  estimated_monthly_savings_usd: number;
  provider_counts: Record<string, number>;
  provider_costs_usd: Record<string, number>;
  parameters: string[];
  sample_commands: string[];
}

export interface InstalledToolAudit {
  tool_name: string;
  server_name: string;
  harnesses: string[];
  calls_in_window: number;
  schema_token_tax: number;
  policy: ToolPolicy;
  config_path: string;
}

export interface HotPathReport {
  window_days: number;
  total_tool_invocations: number;
  total_shell_invocations: number;
  total_redacted_secrets: number;
  hot_paths: HotPathCluster[];
  installed_tools: InstalledToolAudit[];
  dead_tool_count: number;
  reclaimable_tokens_per_turn: number;
  estimated_monthly_prompt_savings_usd: number;
  graduated_jobs: GraduatedJobSummary[];
  total_zero_token_runs: number;
  total_avoided_cost_usd: number;
  total_avoided_tokens: number;
}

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
