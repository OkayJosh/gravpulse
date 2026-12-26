"use client";

import {
  formatCompactTokens,
  formatDeltaPercent,
  formatUsd,
} from "@/domain/telemetry/formatters";
import {
  colorForModel,
  colorForProvider,
} from "@/domain/telemetry/ringGeometry";
import type {
  HoverFocus,
  ProviderSlug,
  TelemetrySnapshot,
} from "@/domain/telemetry/types";

interface MinimalLegendProps {
  snapshot: TelemetrySnapshot;
  focus: HoverFocus;
  onFocusChange: (next: HoverFocus) => void;
  selectedProvider?: ProviderSlug | null;
  onSelectProvider?: (provider: ProviderSlug | null) => void;
}

export function MinimalLegend({
  snapshot,
  focus,
  onFocusChange,
  selectedProvider = null,
  onSelectProvider,
}: MinimalLegendProps) {
  const topModel = snapshot.modelShares[0];

  return (
    <footer className="mt-8 flex w-full max-w-2xl flex-col items-center gap-4 border-t border-white/[0.04] pt-5">
      {snapshot.providers.length > 0 && onSelectProvider && (
        <div
          data-testid="provider-filter"
          className="flex flex-wrap items-center justify-center gap-1.5"
        >
          <button
            type="button"
            data-testid="provider-pill-all"
            onClick={() => onSelectProvider(null)}
            className={`mono rounded-full border px-2.5 py-0.5 text-[10px] tracking-wider transition ${
              selectedProvider === null
                ? "border-white/20 bg-white/10 text-white"
                : "border-white/[0.05] text-slate-500 hover:text-slate-300"
            }`}
          >
            All
          </button>
          {snapshot.providers.map((p) => {
            const isSelected = selectedProvider === p.slug;
            const hasData = p.totalTokens > 0;
            return (
              <button
                key={p.slug}
                type="button"
                data-testid={`provider-pill-${p.slug}`}
                onClick={() => onSelectProvider(isSelected ? null : p.slug)}
                className={`mono flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[10px] tracking-wider transition ${
                  isSelected
                    ? "border-white/25 bg-white/10 text-white"
                    : hasData
                      ? "border-white/[0.06] text-slate-400 hover:border-white/15 hover:text-slate-200"
                      : "border-transparent text-slate-600 hover:text-slate-400"
                }`}
              >
                <span
                  className="h-1.5 w-1.5 rounded-full"
                  style={{
                    backgroundColor: colorForProvider(p.slug),
                    opacity: hasData || isSelected ? 1 : 0.35,
                  }}
                />
                <span>{p.displayName}</span>
                {hasData && (
                  <span className="text-slate-500">
                    {formatCompactTokens(p.totalTokens)}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      )}

      <div className="flex flex-wrap items-center justify-center gap-8 text-[11px] tracking-wide text-slate-400">
        <button
          type="button"
          onMouseEnter={() => onFocusChange({ kind: "input" })}
          onMouseLeave={() => onFocusChange({ kind: "none" })}
          className={`flex items-center gap-2.5 text-left transition-opacity ${
            focus.kind === "none" || focus.kind === "input"
              ? "opacity-100"
              : "opacity-40"
          }`}
        >
          <span className="h-2 w-2 rounded-full bg-cyan-400 shadow-[0_0_8px_#22d3ee]" />
          <div className="flex flex-col">
            <span className="font-medium text-slate-200">
              Input{" "}
              <span className="mono text-[10px] text-cyan-400">
                {formatDeltaPercent(snapshot.inputComparison.deltaPercent)}
              </span>
            </span>
            <span className="mono text-[10px] text-slate-500">
              {formatCompactTokens(snapshot.inputComparison.currentTokens)} vs{" "}
              {formatCompactTokens(snapshot.inputComparison.previousTokens)}
            </span>
          </div>
        </button>

        <button
          type="button"
          onMouseEnter={() => onFocusChange({ kind: "output" })}
          onMouseLeave={() => onFocusChange({ kind: "none" })}
          className={`flex items-center gap-2.5 text-left transition-opacity ${
            focus.kind === "none" || focus.kind === "output"
              ? "opacity-100"
              : "opacity-40"
          }`}
        >
          <span className="h-2 w-2 rounded-full bg-violet-400 shadow-[0_0_8px_#a78bfa]" />
          <div className="flex flex-col">
            <span className="font-medium text-slate-200">
              Output{" "}
              <span className="mono text-[10px] text-violet-400">
                {formatDeltaPercent(snapshot.outputComparison.deltaPercent)}
              </span>
            </span>
            <span className="mono text-[10px] text-slate-500">
              {formatCompactTokens(snapshot.outputComparison.currentTokens)} vs{" "}
              {formatCompactTokens(snapshot.outputComparison.previousTokens)}
            </span>
          </div>
        </button>

        <div className="flex items-center gap-2.5">
          <span className="h-2 w-2 rounded-full bg-emerald-400 shadow-[0_0_8px_#34d399]" />
          <div className="flex flex-col">
            <span className="font-medium text-slate-200">
              Standard Cost{" "}
              <span className="mono text-[10px] text-emerald-400">
                {formatUsd(snapshot.estimatedCostUsd)}
              </span>
            </span>
            <span className="mono text-[10px] text-slate-500">
              {topModel
                ? `Top: ${topModel.displayName} ${topModel.tokenSharePercent.toFixed(1)}%`
                : "No calls yet"}
            </span>
          </div>
        </div>
      </div>

      {snapshot.modelShares.length > 0 && (
        <div className="flex flex-wrap items-center justify-center gap-x-4 gap-y-1.5 text-[10px] tracking-wider text-slate-500">
          {snapshot.modelShares.map((m) => (
            <button
              key={m.slug}
              type="button"
              onMouseEnter={() =>
                onFocusChange({ kind: "model", slug: m.slug })
              }
              onMouseLeave={() => onFocusChange({ kind: "none" })}
              className="mono flex items-center gap-1.5 transition hover:text-slate-200"
            >
              <span
                className="h-1.5 w-1.5 rounded-full"
                style={{ backgroundColor: colorForModel(m.slug) }}
              />
              {m.displayName} {m.tokenSharePercent.toFixed(1)}%
            </button>
          ))}
        </div>
      )}
    </footer>
  );
}
