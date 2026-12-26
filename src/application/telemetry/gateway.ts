import type {
  ProviderSlug,
  TelemetrySnapshot,
} from "@/domain/telemetry/types";

export interface TelemetryGateway {
  fetchSnapshot(
    referenceMonth?: string,
    provider?: ProviderSlug | null
  ): Promise<TelemetrySnapshot>;
  subscribe(onUpdate: (snapshot: TelemetrySnapshot) => void): Promise<() => void>;
}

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
  cacheHitPercent: 95.2,
  estimatedCostUsd: 821.2,
  postIntroCostUsd: 1272.68,
  inputComparison: {
    currentMonthLabel: "Nov 2026",
    previousMonthLabel: "Oct 2026",
    currentTokens: 4_178_113_315,
    previousTokens: 505_439_438,
    currentUncached: 197_400_000,
    currentCached: 3_980_713_315,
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
    },
    {
      slug: "gemini-4-hydrogen",
      displayName: "Gemini 4 Hydrogen",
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
    },
    {
      slug: "gemini-4-argon",
      displayName: "Gemini 4 Argon",
      calls: 807,
      callSharePercent: 2.1,
      inputUncached: 16_202_789,
      inputCached: 136_523_723,
      inputTotal: 152_726_512,
      outputTotal: 778_822,
      totalTokens: 153_505_334,
      tokenSharePercent: 3.3,
      estimatedCostUsd: 53.85,
      postIntroCostUsd: 107.69,
    },
    {
      slug: "claude-opus-5.5",
      displayName: "Claude Opus 5.5",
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
    },
  ],
  providers: [
    {
      slug: "antigravity",
      displayName: "Antigravity",
      calls: 37_622,
      callSharePercent: 100.0,
      inputTotal: 4_683_552_753,
      outputTotal: 19_496_499,
      totalTokens: 4_703_049_252,
      tokenSharePercent: 100.0,
      estimatedCostUsd: 821.2,
    },
    {
      slug: "claude",
      displayName: "Claude",
      calls: 0,
      callSharePercent: 0,
      inputTotal: 0,
      outputTotal: 0,
      totalTokens: 0,
      tokenSharePercent: 0,
      estimatedCostUsd: 0,
    },
    {
      slug: "grok",
      displayName: "Grok",
      calls: 0,
      callSharePercent: 0,
      inputTotal: 0,
      outputTotal: 0,
      totalTokens: 0,
      tokenSharePercent: 0,
      estimatedCostUsd: 0,
    },
    {
      slug: "codex",
      displayName: "Codex",
      calls: 0,
      callSharePercent: 0,
      inputTotal: 0,
      outputTotal: 0,
      totalTokens: 0,
      tokenSharePercent: 0,
      estimatedCostUsd: 0,
    },
  ],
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
            ...(provider === "antigravity"
              ? {}
              : {
                  totalCalls: 0,
                  totalTokens: 0,
                  totalInput: 0,
                  totalOutput: 0,
                  cacheHitPercent: 0,
                  estimatedCostUsd: 0,
                  postIntroCostUsd: 0,
                  modelShares: [],
                  inputComparison: {
                    ...DEMO_SNAPSHOT.inputComparison,
                    currentTokens: 0,
                    previousTokens: 0,
                    currentUncached: 0,
                    currentCached: 0,
                    deltaPercent: null,
                  },
                  outputComparison: {
                    ...DEMO_SNAPSHOT.outputComparison,
                    currentTokens: 0,
                    previousTokens: 0,
                    deltaPercent: null,
                  },
                }),
          }
        : DEMO_SNAPSHOT;
    }
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<TelemetrySnapshot>("get_telemetry_snapshot", {
      referenceMonth: referenceMonth ?? null,
      provider: provider ?? null,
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
