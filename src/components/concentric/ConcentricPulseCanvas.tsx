"use client";

import { useMemo, useState } from "react";

import {
  formatCalls,
  formatCompactTokens,
  formatDeltaPercent,
  formatUsd,
} from "@/domain/telemetry/formatters";
import {
  colorForProvider,
  computeComparisonArcs,
  computeModelSegments,
  RING_RADII,
} from "@/domain/telemetry/ringGeometry";
import type {
  HoverFocus,
  ProviderSlug,
  RingLens,
  TelemetrySnapshot,
} from "@/domain/telemetry/types";
import { MinimalLegend } from "./MinimalLegend";

interface ConcentricPulseCanvasProps {
  snapshot: TelemetrySnapshot;
  selectedProvider?: ProviderSlug | null;
  onSelectProvider?: (provider: ProviderSlug | null) => void;
  lens?: RingLens;
  onLensChange?: (lens: RingLens) => void;
  showCompactLegend?: boolean;
}

export function ConcentricPulseCanvas({
  snapshot,
  selectedProvider = null,
  onSelectProvider,
  lens = "models",
  onLensChange,
  showCompactLegend = false,
}: ConcentricPulseCanvasProps) {
  const [focus, setFocus] = useState<HoverFocus>({ kind: "none" });

  const inputArcs = useMemo(
    () =>
      computeComparisonArcs(
        RING_RADII.outer,
        snapshot.inputComparison.currentTokens,
        snapshot.inputComparison.previousTokens,
        0.86
      ),
    [snapshot.inputComparison]
  );

  const outputArcs = useMemo(
    () =>
      computeComparisonArcs(
        RING_RADII.middle,
        snapshot.outputComparison.currentTokens,
        snapshot.outputComparison.previousTokens,
        0.82
      ),
    [snapshot.outputComparison]
  );

  const innerSegments = useMemo(() => {
    if (lens === "providers") {
      const asModelShape = snapshot.providers
        .filter((p) => p.totalTokens > 0)
        .map((p) => ({
          slug: p.slug,
          displayName: p.displayName,
          calls: p.calls,
          callSharePercent: p.callSharePercent,
          inputUncached: 0,
          inputCached: 0,
          inputTotal: p.inputTotal,
          outputTotal: p.outputTotal,
          totalTokens: p.totalTokens,
          tokenSharePercent: p.tokenSharePercent,
          estimatedCostUsd: p.estimatedCostUsd,
          postIntroCostUsd: p.estimatedCostUsd,
          inputPerM: 0,
          cachedPerM: 0,
          outputPerM: 0,
          rateSource: "builtin" as const,
        }));
      return computeModelSegments(RING_RADII.inner, asModelShape, 6).map(
        (seg) => ({
          ...seg,
          color: colorForProvider(seg.slug),
        })
      );
    }
    return computeModelSegments(RING_RADII.inner, snapshot.modelShares, 5);
  }, [lens, snapshot.modelShares, snapshot.providers]);

  const focusedModel =
    focus.kind === "model"
      ? snapshot.modelShares.find((m) => m.slug === focus.slug) ?? null
      : null;

  const focusedOtherSegment =
    focus.kind === "model" && focus.slug === "other" && !focusedModel
      ? innerSegments.find((s) => s.slug === "other") ?? null
      : null;

  const focusedProvider =
    focus.kind === "provider"
      ? snapshot.providers.find((p) => p.slug === focus.slug) ?? null
      : null;

  const isPaused = focus.kind !== "none";

  return (
    <div className="flex w-full flex-col items-center justify-center">
      <style>{`
        @keyframes pulseWaveCore {
          0%, 100% {
            transform: scale(1.06);
            filter: drop-shadow(0 0 32px rgba(34, 211, 238, 0.72)) drop-shadow(0 0 64px rgba(139, 92, 246, 0.42));
            border-color: rgba(34, 211, 238, 0.45);
          }
          22%, 78% {
            transform: scale(0.95);
            filter: drop-shadow(0 0 10px rgba(6, 182, 212, 0.14)) drop-shadow(0 0 22px rgba(139, 92, 246, 0.08));
            border-color: rgba(255, 255, 255, 0.04);
          }
        }
      `}</style>
      <div
        data-testid="pulse-stage"
        className={`relative flex items-center justify-center ${
          isPaused ? "wave-paused" : ""
        }`}
        onMouseLeave={() => setFocus({ kind: "none" })}
      >
        <svg
          role="img"
          aria-label="Concentric pulsing rings showing monthly input tokens, monthly output tokens, and model or provider share versus total API calls"
          className={`${
            showCompactLegend
              ? "h-[440px] w-[440px] max-h-[70vw] max-w-[70vw]"
              : "h-[520px] w-[520px] max-h-[82vw] max-w-[82vw]"
          } overflow-visible transition-all duration-300`}
          viewBox="0 0 560 560"
          fill="none"
          xmlns="http://www.w3.org/2000/svg"
        >
          <defs>
            <linearGradient id="cyanArc" x1="0%" y1="0%" x2="100%" y2="100%">
              <stop offset="0%" stopColor="#22d3ee" />
              <stop offset="100%" stopColor="#06b6d4" />
            </linearGradient>

            <linearGradient id="violetArc" x1="0%" y1="0%" x2="100%" y2="100%">
              <stop offset="0%" stopColor="#c084fc" />
              <stop offset="100%" stopColor="#8b5cf6" />
            </linearGradient>

            <filter id="bloom-cyan" x="-25%" y="-25%" width="150%" height="150%">
              <feGaussianBlur stdDeviation="5" result="blur1" />
              <feGaussianBlur stdDeviation="12" result="blur2" />
              <feMerge>
                <feMergeNode in="blur2" />
                <feMergeNode in="blur1" />
                <feMergeNode in="SourceGraphic" />
              </feMerge>
            </filter>

            <filter id="bloom-violet" x="-25%" y="-25%" width="150%" height="150%">
              <feGaussianBlur stdDeviation="4.5" result="blur1" />
              <feGaussianBlur stdDeviation="11" result="blur2" />
              <feMerge>
                <feMergeNode in="blur2" />
                <feMergeNode in="blur1" />
                <feMergeNode in="SourceGraphic" />
              </feMerge>
            </filter>

            <filter id="bloom-subtle" x="-20%" y="-20%" width="140%" height="140%">
              <feGaussianBlur stdDeviation="2.5" result="blur" />
              <feMerge>
                <feMergeNode in="blur" />
                <feMergeNode in="SourceGraphic" />
              </feMerge>
            </filter>
          </defs>

          {/* 1. OUTER RING: Input Tokens */}
          <g
            data-testid="ring-input"
            className="cursor-pointer transition-opacity duration-300"
            opacity={focus.kind === "none" || focus.kind === "input" ? 1 : 0.35}
            onMouseEnter={() => setFocus({ kind: "input" })}
          >
            <circle
              cx="280"
              cy="280"
              r={RING_RADII.outer}
              stroke="#0e1626"
              strokeWidth="14"
              opacity="0.6"
            />
            {inputArcs.ghostLength > 0 && (
              <circle
                data-testid="ring-input-ghost"
                cx="280"
                cy="280"
                r={RING_RADII.outer}
                stroke="#155e75"
                strokeWidth="14"
                strokeLinecap="round"
                strokeDasharray={inputArcs.ghostDashArray}
                transform="rotate(-90 280 280)"
                opacity="0.4"
              />
            )}
            {inputArcs.activeLength > 0 && (
              <circle
                data-testid="ring-input-active"
                className="wave-outer"
                cx="280"
                cy="280"
                r={RING_RADII.outer}
                stroke="url(#cyanArc)"
                strokeWidth="14"
                strokeLinecap="round"
                strokeDasharray={inputArcs.activeDashArray}
                transform="rotate(-90 280 280)"
                filter="url(#bloom-cyan)"
              >
                {!isPaused && (
                  <>
                    <animate
                      attributeName="stroke-opacity"
                      values="0.26;0.26;0.26;1;0.26;0.26;0.26"
                      keyTimes="0;0.167;0.333;0.5;0.667;0.833;1"
                      dur="4.2s"
                      repeatCount="indefinite"
                    />
                    <animate
                      attributeName="stroke-width"
                      values="10;10;10;20;10;10;10"
                      keyTimes="0;0.167;0.333;0.5;0.667;0.833;1"
                      dur="4.2s"
                      repeatCount="indefinite"
                    />
                  </>
                )}
              </circle>
            )}
          </g>

          {/* 2. MIDDLE RING: Output Tokens */}
          <g
            data-testid="ring-output"
            className="cursor-pointer transition-opacity duration-300"
            opacity={focus.kind === "none" || focus.kind === "output" ? 1 : 0.35}
            onMouseEnter={() => setFocus({ kind: "output" })}
          >
            <circle
              cx="280"
              cy="280"
              r={RING_RADII.middle}
              stroke="#161226"
              strokeWidth="13"
              opacity="0.6"
            />
            {outputArcs.ghostLength > 0 && (
              <circle
                data-testid="ring-output-ghost"
                cx="280"
                cy="280"
                r={RING_RADII.middle}
                stroke="#581c87"
                strokeWidth="13"
                strokeLinecap="round"
                strokeDasharray={outputArcs.ghostDashArray}
                transform="rotate(-90 280 280)"
                opacity="0.45"
              />
            )}
            {outputArcs.activeLength > 0 && (
              <circle
                data-testid="ring-output-active"
                className="wave-middle"
                cx="280"
                cy="280"
                r={RING_RADII.middle}
                stroke="url(#violetArc)"
                strokeWidth="13"
                strokeLinecap="round"
                strokeDasharray={outputArcs.activeDashArray}
                transform="rotate(-90 280 280)"
                filter="url(#bloom-violet)"
              >
                {!isPaused && (
                  <>
                    <animate
                      attributeName="stroke-opacity"
                      values="0.26;0.26;1;0.26;1;0.26;0.26"
                      keyTimes="0;0.167;0.333;0.5;0.667;0.833;1"
                      dur="4.2s"
                      repeatCount="indefinite"
                    />
                    <animate
                      attributeName="stroke-width"
                      values="9;9;18;9;18;9;9"
                      keyTimes="0;0.167;0.333;0.5;0.667;0.833;1"
                      dur="4.2s"
                      repeatCount="indefinite"
                    />
                  </>
                )}
              </circle>
            )}
          </g>

          {/* 3. INNER RING: Models OR Providers lens */}
          <g data-testid="ring-models">
            <circle
              cx="280"
              cy="280"
              r={RING_RADII.inner}
              stroke="#0f172a"
              strokeWidth="11"
              opacity="0.55"
            />
            {innerSegments.map((seg) => {
              const isHighlighted =
                focus.kind === "none" ||
                (focus.kind === "model" && focus.slug === seg.slug) ||
                (focus.kind === "provider" && focus.slug === seg.slug);
              return (
                <circle
                  key={`${lens}-${seg.slug}`}
                  data-testid={
                    lens === "providers"
                      ? `ring-provider-${seg.slug}`
                      : `ring-model-${seg.slug}`
                  }
                  className="wave-inner cursor-pointer transition-opacity duration-300"
                  cx="280"
                  cy="280"
                  r={RING_RADII.inner}
                  stroke={seg.color}
                  strokeWidth={
                    ((focus.kind === "model" || focus.kind === "provider") &&
                      focus.slug === seg.slug) ||
                    lens === "providers"
                      ? 13
                      : 11
                  }
                  strokeLinecap={lens === "providers" ? "round" : "butt"}
                  strokeDasharray={seg.dashArray}
                  strokeDashoffset={seg.dashOffset}
                  transform="rotate(-90 280 280)"
                  filter="url(#bloom-subtle)"
                  opacity={isHighlighted ? 1 : 0.25}
                  onMouseEnter={() =>
                    lens === "providers"
                      ? setFocus({
                          kind: "provider",
                          slug: seg.slug as ProviderSlug,
                        })
                      : setFocus({ kind: "model", slug: seg.slug })
                  }
                >
                  {!isPaused && (
                    <>
                      <animate
                        attributeName="stroke-opacity"
                        values="0.28;1;0.28;0.28;0.28;1;0.28"
                        keyTimes="0;0.167;0.333;0.5;0.667;0.833;1"
                        dur="4.2s"
                        repeatCount="indefinite"
                      />
                      <animate
                        attributeName="stroke-width"
                        values="8;16;8;8;8;16;8"
                        keyTimes="0;0.167;0.333;0.5;0.667;0.833;1"
                        dur="4.2s"
                        repeatCount="indefinite"
                      />
                    </>
                  )}
                </circle>
              );
            })}
          </g>

          {/* Hairline cardinal ticks */}
          <line x1="280" y1="24" x2="280" y2="36" stroke="rgba(255,255,255,0.12)" strokeWidth="1" />
          <line x1="280" y1="524" x2="280" y2="536" stroke="rgba(255,255,255,0.12)" strokeWidth="1" />
          <line x1="24" y1="280" x2="36" y2="280" stroke="rgba(255,255,255,0.12)" strokeWidth="1" />
          <line x1="524" y1="280" x2="536" y2="280" stroke="rgba(255,255,255,0.12)" strokeWidth="1" />
        </svg>

        {/* 4. PULSING CENTER CORE */}
        <div
          data-testid="core-readout"
          className="wave-core pointer-events-none absolute flex h-44 w-44 flex-col items-center justify-center rounded-full border border-white/[0.04] bg-[#070b14]/75 text-center backdrop-blur-md transition-all duration-300"
          style={{
            animation: isPaused
              ? "none"
              : "pulseWaveCore 4.2s ease-in-out infinite",
          }}
        >
          {focus.kind === "none" && (
            <>
              <span className="mono mb-1 flex items-center gap-1.5 text-[10px] uppercase tracking-[0.22em] text-cyan-400/75">
                <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-cyan-400" />
                {lens === "providers" && !selectedProvider
                  ? "All Tools"
                  : selectedProvider
                    ? selectedProvider
                    : "Total Pulse"}
              </span>
              <span className="mono text-4xl font-light tracking-tight text-white">
                {formatCompactTokens(snapshot.totalTokens)}
              </span>
              <span className="mono mt-1.5 text-[11px] tracking-wider text-slate-400">
                {formatCalls(snapshot.totalCalls)}{" "}
                <span className="text-slate-600">calls</span>
              </span>
            </>
          )}

          {focus.kind === "input" && (
            <div data-testid="hover-detail-input" className="px-3">
              <span className="mono text-[10px] uppercase tracking-[0.2em] text-cyan-400">
                Input · {snapshot.inputComparison.currentMonthLabel}
              </span>
              <div className="mono mt-1 text-3xl font-light text-white">
                {formatCompactTokens(snapshot.inputComparison.currentTokens)}
              </div>
              <div className="mono mt-1 text-[11px] text-cyan-300/90">
                {formatDeltaPercent(snapshot.inputComparison.deltaPercent)} vs{" "}
                {formatCompactTokens(snapshot.inputComparison.previousTokens)}
              </div>
              <div className="mono mt-1 text-[10px] text-slate-500">
                {snapshot.cacheHitPercent.toFixed(1)}% cached
              </div>
            </div>
          )}

          {focus.kind === "output" && (
            <div data-testid="hover-detail-output" className="px-3">
              <span className="mono text-[10px] uppercase tracking-[0.2em] text-violet-400">
                Output · {snapshot.outputComparison.currentMonthLabel}
              </span>
              <div className="mono mt-1 text-3xl font-light text-white">
                {formatCompactTokens(snapshot.outputComparison.currentTokens)}
              </div>
              <div className="mono mt-1 text-[11px] text-violet-300/90">
                {formatDeltaPercent(snapshot.outputComparison.deltaPercent)} vs{" "}
                {formatCompactTokens(snapshot.outputComparison.previousTokens)}
              </div>
              <div className="mono mt-1 text-[10px] text-slate-500">
                incl. thinking tokens
              </div>
            </div>
          )}

          {focus.kind === "model" && focusedModel && (
            <div data-testid="hover-detail-model" className="px-3">
              <span className="mono text-[10px] uppercase tracking-[0.14em] text-slate-300">
                {focusedModel.displayName}
              </span>
              <div className="mono mt-1 text-2xl font-light text-white">
                {focusedModel.tokenSharePercent.toFixed(1)}%
              </div>
              <div className="mono mt-0.5 text-[10px] text-slate-400">
                {formatCalls(focusedModel.calls)} calls (
                {focusedModel.callSharePercent.toFixed(1)}%)
              </div>
              <div className="mono mt-1 text-[10px] text-emerald-400/90">
                {formatUsd(focusedModel.estimatedCostUsd)}{" "}
                {focusedModel.rateSource === "estimated" ? "est" : "std"}
              </div>
            </div>
          )}

          {focus.kind === "model" && !focusedModel && focusedOtherSegment && (
            <div data-testid="hover-detail-model" className="px-3">
              <span className="mono text-[10px] uppercase tracking-[0.14em] text-slate-300">
                {focusedOtherSegment.displayName}
              </span>
              <div className="mono mt-1 text-2xl font-light text-white">
                {focusedOtherSegment.tokenSharePercent.toFixed(1)}%
              </div>
              <div className="mono mt-0.5 text-[10px] text-slate-400">
                {formatCalls(focusedOtherSegment.calls)} calls
              </div>
              <div className="mono mt-1 text-[10px] text-emerald-400/90">
                {formatUsd(focusedOtherSegment.estimatedCostUsd)} std
              </div>
            </div>
          )}

          {focus.kind === "provider" && focusedProvider && (
            <div data-testid="hover-detail-provider" className="px-3">
              <span className="mono text-[10px] uppercase tracking-[0.16em] text-slate-300">
                {focusedProvider.displayName}
              </span>
              <div className="mono mt-1 text-2xl font-light text-white">
                {focusedProvider.tokenSharePercent.toFixed(1)}%
              </div>
              <div className="mono mt-0.5 text-[10px] text-slate-400">
                {formatCompactTokens(focusedProvider.totalTokens)} ·{" "}
                {formatCalls(focusedProvider.calls)} calls
              </div>
              <div className="mono mt-1 text-[10px] text-emerald-400/90">
                {formatUsd(focusedProvider.estimatedCostUsd)} std
              </div>
            </div>
          )}
        </div>
      </div>

      {/* Subtle inner-ring lens toggle (Models | Providers) */}
      {onLensChange && (
        <div
          data-testid="lens-toggle"
          className="mt-5 inline-flex items-center rounded-full border border-white/[0.08] bg-[#0a0f1c]/80 p-1 backdrop-blur-md"
        >
          {(["models", "providers"] as const).map((mode) => {
            const active = lens === mode;
            return (
              <button
                key={mode}
                type="button"
                data-testid={`lens-btn-${mode}`}
                onClick={() => {
                  setFocus({ kind: "none" });
                  onLensChange(mode);
                }}
                className={`rounded-full px-4 py-1 text-[12px] font-medium tracking-wide capitalize transition ${
                  active
                    ? "bg-white/[0.11] text-white shadow-[0_0_12px_rgba(255,255,255,0.06)]"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                {mode}
              </button>
            );
          })}
        </div>
      )}

      {!showCompactLegend && (
        <MinimalLegend
          snapshot={snapshot}
          focus={focus}
          onFocusChange={setFocus}
          selectedProvider={selectedProvider}
          onSelectProvider={onSelectProvider}
        />
      )}
    </div>
  );
}
