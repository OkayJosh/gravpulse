import type {
  HotPathReport,
  ProviderSlug,
  TelemetrySnapshot,
} from "@/domain/telemetry/types";

export interface SavePricingOverrideInput {
  pattern: string;
  inputPerM: number;
  cachedPerM: number;
  outputPerM: number;
  referenceMonth?: string;
  provider?: ProviderSlug | null;
}

export interface TelemetryGateway {
  fetchSnapshot(
    referenceMonth?: string,
    provider?: ProviderSlug | null
  ): Promise<TelemetrySnapshot>;
  fetchHotPathReport(days?: number): Promise<HotPathReport>;
  savePricingOverride(
    input: SavePricingOverrideInput
  ): Promise<TelemetrySnapshot>;
  subscribe(onUpdate: (snapshot: TelemetrySnapshot) => void): Promise<() => void>;
}

export const DEMO_HOTPATH_REPORT: HotPathReport = {
  window_days: 14,
  total_tool_invocations: 1_482,
  total_shell_invocations: 418,
  total_redacted_secrets: 12,
  hot_paths: [
    {
      cluster_id: "cluster-01",
      slug: "pg-migration-check",
      normalized_template:
        'psql "$DATABASE_URL" -c "SELECT version FROM <SCHEMA>.schema_migrations ORDER BY 1 DESC LIMIT <NUM>"',
      invocations: 42,
      error_count: 13,
      retry_rate: 31.0,
      attributed_cost_usd: 18.4,
      estimated_monthly_savings_usd: 17.2,
      provider_counts: { Claude: 28, Codex: 11, Antigravity: 3 },
      provider_costs_usd: { Claude: 12.1, Codex: 4.8, Antigravity: 1.5 },
      parameters: ["DATABASE_URL", "SCHEMA", "NUM"],
      sample_commands: [
        'psql "$DATABASE_URL" -c "SELECT version FROM public.schema_migrations ORDER BY 1 DESC LIMIT 5"',
      ],
    },
    {
      cluster_id: "cluster-02",
      slug: "docker-compose-reset",
      normalized_template: "docker compose down -v && docker compose up -d db redis",
      invocations: 27,
      error_count: 3,
      retry_rate: 11.1,
      attributed_cost_usd: 11.2,
      estimated_monthly_savings_usd: 10.8,
      provider_counts: { Claude: 19, Codex: 8 },
      provider_costs_usd: { Claude: 7.9, Codex: 3.3 },
      parameters: [],
      sample_commands: ["docker compose down -v && docker compose up -d db redis"],
    },
    {
      cluster_id: "cluster-03",
      slug: "parse-ci-flake-logs",
      normalized_template: "gh run view <NUM> --log-failed | rg -n 'FAIL|panic'",
      invocations: 19,
      error_count: 8,
      retry_rate: 42.1,
      attributed_cost_usd: 8.9,
      estimated_monthly_savings_usd: 8.4,
      provider_counts: { Claude: 12, Codex: 7 },
      provider_costs_usd: { Claude: 5.5, Codex: 3.4 },
      parameters: ["NUM"],
      sample_commands: ["gh run view 94812 --log-failed | rg -n 'FAIL|panic'"],
    },
  ],
  installed_tools: [
    {
      tool_name: "github.search_code",
      server_name: "github-mcp",
      harnesses: ["Claude Code", "Cursor"],
      calls_in_window: 0,
      schema_token_tax: 3420,
      policy: "prune",
      config_path: ".cursor/mcp.json",
    },
    {
      tool_name: "jira.bulk_edit",
      server_name: "atlassian-mcp",
      harnesses: ["Claude Code"],
      calls_in_window: 0,
      schema_token_tax: 2200,
      policy: "prune",
      config_path: ".claude/settings.json",
    },
    {
      tool_name: "slack.list_channels",
      server_name: "slack-mcp",
      harnesses: ["Codex CLI"],
      calls_in_window: 0,
      schema_token_tax: 1800,
      policy: "prune",
      config_path: ".agents/config.toml",
    },
  ],
  dead_tool_count: 18,
  reclaimable_tokens_per_turn: 22_400,
  estimated_monthly_prompt_savings_usd: 64.8,
  graduated_jobs: [
    {
      slug: "ci-triage",
      bundle_dir: ".hotpath/skills/ci-triage",
      schedule_cron: "0 9 * * 1-5",
      schedule_label: "Mon–Fri 09:00",
      status: "healthy",
      total_runs: 12,
      successful_runs: 12,
      streak_runs: 12,
      baseline_cost_usd: 0.42,
      baseline_tokens: 38_200,
      total_avoided_cost_usd: 5.04,
      total_avoided_tokens: 458_400,
      last_run_at: "2026-12-29T09:00:02Z",
      last_exit_code: 0,
      last_error_excerpt: null,
    },
    {
      slug: "nightly-schema-audit",
      bundle_dir: ".hotpath/skills/nightly-schema-audit",
      schedule_cron: "0 2 * * *",
      schedule_label: "Daily 02:00",
      status: "needs_repair",
      total_runs: 9,
      successful_runs: 8,
      streak_runs: 0,
      baseline_cost_usd: 0.65,
      baseline_tokens: 52_000,
      total_avoided_cost_usd: 5.2,
      total_avoided_tokens: 416_000,
      last_run_at: "2026-12-29T02:00:04Z",
      last_exit_code: 5,
      last_error_excerpt: "jq: error: Cannot iterate over null (upstream field renamed)",
    },
  ],
  total_zero_token_runs: 20,
  total_avoided_cost_usd: 10.24,
  total_avoided_tokens: 874_400,
};

/** Realistic fallback snapshot used when previewing in a standard browser outside Tauri. */
export const DEMO_SNAPSHOT: TelemetrySnapshot = {
  activeProvider: null,
  currentMonth: "2026-11",
  currentMonthLabel: "Nov 2026",
  previousMonth: "2026-10",
  previousMonthLabel: "Oct 2026",
  totalCalls: 37_622,
  deduplicatedCalls: 2_779,
  totalTokens: 4_703_049_252,
  totalInput: 4_683_552_753,
  totalOutput: 19_496_499,
  cacheHitPercent: 94.2,
  estimatedCostUsd: 821.2,
  postIntroCostUsd: 1272.68,
  inputComparison: {
    currentMonthLabel: "Nov 2026",
    previousMonthLabel: "Oct 2026",
    currentTokens: 4_178_113_315,
    previousTokens: 505_439_438,
    currentUncached: 242_000_000,
    currentCached: 3_936_113_315,
    deltaPercent: 726.6,
  },
  outputComparison: {
    currentMonthLabel: "Nov 2026",
    previousMonthLabel: "Oct 2026",
    currentTokens: 17_564_509,
    previousTokens: 1_931_990,
    currentUncached: 0,
    currentCached: 0,
    deltaPercent: 809.1,
  },
  modelShares: [
    {
      slug: "gemini-3.8-flash",
      displayName: "Gemini 3.8 Flash",
      calls: 30_108,
      callSharePercent: 80.0,
      inputUncached: 131_839_284,
      inputCached: 3_325_812_480,
      inputTotal: 3_457_651_764,
      outputTotal: 13_150_461,
      totalTokens: 3_470_802_225,
      tokenSharePercent: 73.8,
      estimatedCostUsd: 397.63,
      postIntroCostUsd: 795.26,
      inputPerM: 0.75,
      cachedPerM: 0.075,
      outputPerM: 3.75,
      rateSource: "builtin",
    },
    {
      slug: "gemini-4-neon",
      displayName: "Gemini 4 Neon",
      calls: 4_309,
      callSharePercent: 11.5,
      inputUncached: 43_516_326,
      inputCached: 652_278_123,
      inputTotal: 695_794_449,
      outputTotal: 2_966_951,
      totalTokens: 698_761_400,
      tokenSharePercent: 14.9,
      estimatedCostUsd: 270.15,
      postIntroCostUsd: 270.15,
      inputPerM: 3.0,
      cachedPerM: 0.15,
      outputPerM: 15.0,
      rateSource: "builtin",
    },
    {
      slug: "claude-sonnet",
      displayName: "Claude Sonnet",
      calls: 2_358,
      callSharePercent: 6.3,
      inputUncached: 29_760_688,
      inputCached: 343_554_399,
      inputTotal: 373_315_087,
      outputTotal: 2_576_709,
      totalTokens: 375_891_796,
      tokenSharePercent: 8.0,
      estimatedCostUsd: 89.74,
      postIntroCostUsd: 89.74,
      inputPerM: 2.0,
      cachedPerM: 0.1,
      outputPerM: 10.0,
      rateSource: "builtin",
    },
    {
      slug: "gpt-5.4",
      displayName: "GPT-5.4",
      calls: 807,
      callSharePercent: 2.1,
      inputUncached: 16_202_789,
      inputCached: 136_523_723,
      inputTotal: 152_726_512,
      outputTotal: 778_822,
      totalTokens: 153_505_334,
      tokenSharePercent: 3.3,
      estimatedCostUsd: 53.85,
      postIntroCostUsd: 53.85,
      inputPerM: 2.5,
      cachedPerM: 0.25,
      outputPerM: 15.0,
      rateSource: "builtin",
    },
    {
      slug: "grok-4.7",
      displayName: "Grok 4.7",
      calls: 40,
      callSharePercent: 0.1,
      inputUncached: 2_252_319,
      inputCached: 1_812_622,
      inputTotal: 4_064_941,
      outputTotal: 23_556,
      totalTokens: 4_088_497,
      tokenSharePercent: 0.1,
      estimatedCostUsd: 9.84,
      postIntroCostUsd: 9.84,
      inputPerM: 2.0,
      cachedPerM: 0.5,
      outputPerM: 6.0,
      rateSource: "builtin",
    },
  ],
  providers: [
    {
      slug: "antigravity",
      displayName: "Antigravity",
      calls: 34_417,
      callSharePercent: 91.5,
      inputTotal: 4_153_446_213,
      outputTotal: 16_117_412,
      totalTokens: 4_169_563_625,
      tokenSharePercent: 88.7,
      estimatedCostUsd: 667.78,
    },
    {
      slug: "claude",
      displayName: "Claude",
      calls: 2_358,
      callSharePercent: 6.3,
      inputTotal: 373_315_087,
      outputTotal: 2_576_709,
      totalTokens: 375_891_796,
      tokenSharePercent: 8.0,
      estimatedCostUsd: 89.74,
    },
    {
      slug: "codex",
      displayName: "Codex",
      calls: 807,
      callSharePercent: 2.1,
      inputTotal: 152_726_512,
      outputTotal: 778_822,
      totalTokens: 153_505_334,
      tokenSharePercent: 3.3,
      estimatedCostUsd: 53.85,
    },
    {
      slug: "grok",
      displayName: "Grok",
      calls: 40,
      callSharePercent: 0.1,
      inputTotal: 4_064_941,
      outputTotal: 23_556,
      totalTokens: 4_088_497,
      tokenSharePercent: 0.1,
      estimatedCostUsd: 9.84,
    },
  ],
  projects: [
    {
      name: "gravpulse",
      calls: 12_480,
      inputTotal: 1_832_000_000,
      outputTotal: 8_200_000,
      reasoningTokens: 2_900_000,
      totalTokens: 1_840_200_000,
      tokenSharePercent: 39.1,
      estimatedCostUsd: 294.1,
      providers: ["antigravity", "codex"],
    },
    {
      name: "payments-api",
      calls: 9_120,
      inputTotal: 1_114_000_000,
      outputTotal: 6_100_000,
      reasoningTokens: 2_200_000,
      totalTokens: 1_120_100_000,
      tokenSharePercent: 23.8,
      estimatedCostUsd: 218.4,
      providers: ["claude", "antigravity"],
    },
    {
      name: "web-platform",
      calls: 7_450,
      inputTotal: 886_000_000,
      outputTotal: 4_000_000,
      reasoningTokens: 1_100_000,
      totalTokens: 890_000_000,
      tokenSharePercent: 18.9,
      estimatedCostUsd: 164.2,
      providers: ["codex", "claude"],
    },
    {
      name: "mobile-app",
      calls: 3_190,
      inputTotal: 410_000_000,
      outputTotal: 2_000_000,
      reasoningTokens: 640_000,
      totalTokens: 412_000_000,
      tokenSharePercent: 8.8,
      estimatedCostUsd: 82.0,
      providers: ["grok", "antigravity"],
    },
  ],
  efficiency: {
    cacheHitPercent: 94.2,
    cachedInput: 4_411_906_693,
    uncachedInput: 271_646_060,
    reasoningTokens: 7_486_655,
    outputTokens: 19_496_499,
    reasoningRatioPercent: 38.4,
    lowCacheSessionCount: 3,
    lowCacheSessions: [
      {
        provider: "codex",
        sessionId: "sess-a91f",
        project: "web-platform",
        calls: 9,
        totalTokens: 142_000,
        cacheHitPercent: 22.4,
      },
      {
        provider: "codex",
        sessionId: "sess-4b2c",
        project: "payments-api",
        calls: 6,
        totalTokens: 88_000,
        cacheHitPercent: 31.0,
      },
      {
        provider: "grok",
        sessionId: "sid-71d2",
        project: "mobile-app",
        calls: 5,
        totalTokens: 61_000,
        cacheHitPercent: 36.8,
      },
    ],
  },
};

function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in window
  );
}

export class TauriTelemetryGateway implements TelemetryGateway {
  async fetchSnapshot(
    referenceMonth?: string,
    provider?: ProviderSlug | null
  ): Promise<TelemetrySnapshot> {
    if (!isTauriRuntime()) {
      return provider
        ? {
            ...DEMO_SNAPSHOT,
            activeProvider: provider,
            projects: DEMO_SNAPSHOT.projects.filter((p) =>
              p.providers.includes(provider)
            ),
          }
        : DEMO_SNAPSHOT;
    }
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<TelemetrySnapshot>("get_telemetry_snapshot", {
      referenceMonth: referenceMonth ?? null,
      provider: provider ?? null,
    });
  }

  async fetchHotPathReport(days = 14): Promise<HotPathReport> {
    if (!isTauriRuntime()) {
      return DEMO_HOTPATH_REPORT;
    }
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<HotPathReport>("get_hotpath_report", { days });
  }

  async savePricingOverride(
    input: SavePricingOverrideInput
  ): Promise<TelemetrySnapshot> {
    if (!isTauriRuntime()) {
      const key = input.pattern.trim().toLowerCase();
      const updatedShares = DEMO_SNAPSHOT.modelShares.map((m) => {
        if (!m.slug.toLowerCase().includes(key)) return m;
        const cost =
          (m.inputUncached / 1_000_000) * input.inputPerM +
          (m.inputCached / 1_000_000) * input.cachedPerM +
          (m.outputTotal / 1_000_000) * input.outputPerM;
        return {
          ...m,
          inputPerM: input.inputPerM,
          cachedPerM: input.cachedPerM,
          outputPerM: input.outputPerM,
          estimatedCostUsd: Math.round(cost * 100) / 100,
          rateSource: "override" as const,
        };
      });
      const totalCost = updatedShares.reduce(
        (sum, m) => sum + m.estimatedCostUsd,
        0
      );
      return {
        ...DEMO_SNAPSHOT,
        activeProvider: input.provider ?? null,
        modelShares: updatedShares,
        estimatedCostUsd: Math.round(totalCost * 100) / 100,
      };
    }
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<TelemetrySnapshot>("save_pricing_override", {
      pattern: input.pattern,
      inputPerM: input.inputPerM,
      cachedPerM: input.cachedPerM,
      outputPerM: input.outputPerM,
      referenceMonth: input.referenceMonth ?? null,
      provider: input.provider ?? null,
    });
  }

  async subscribe(
    onUpdate: (snapshot: TelemetrySnapshot) => void
  ): Promise<() => void> {
    if (!isTauriRuntime()) {
      return () => {};
    }
    const { listen } = await import("@tauri-apps/api/event");
    const unlisten = await listen<TelemetrySnapshot>(
      "telemetry:updated",
      (event) => {
        onUpdate(event.payload);
      }
    );
    return unlisten;
  }
}

export const defaultTelemetryGateway: TelemetryGateway =
  new TauriTelemetryGateway();
