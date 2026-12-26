"use client";

import { useState } from "react";

import {
  formatCalls,
  formatCompactTokens,
  formatUsd,
} from "@/domain/telemetry/formatters";
import {
  colorForModel,
  colorForProvider,
} from "@/domain/telemetry/ringGeometry";
import type {
  DrawerTab,
  ProjectShare,
  TelemetrySnapshot,
} from "@/domain/telemetry/types";

interface InsightDrawerProps {
  snapshot: TelemetrySnapshot;
  onClose?: () => void;
}

function projectBarGradient(project: ProjectShare): string {
  const first = colorForProvider(project.providers[0] ?? "antigravity");
  const second = project.providers[1]
    ? colorForProvider(project.providers[1])
    : first;
  return `linear-gradient(90deg, ${first} 0%, ${second} 100%)`;
}

export function InsightDrawer({ snapshot, onClose }: InsightDrawerProps) {
  const [tab, setTab] = useState<DrawerTab>("projects");
  const maxProjectTokens = snapshot.projects[0]?.totalTokens ?? 0;

  return (
    <aside
      data-testid="insight-drawer"
      aria-label="Project, efficiency, and pricing insights"
      className="flex h-full w-full flex-col border-l border-white/[0.06] bg-[#0a0e18]/75 px-7 pt-12 pb-6 backdrop-blur-xl lg:w-[410px] lg:shrink-0"
    >
      {/* Top tab bar */}
      <div className="flex items-center justify-between border-b border-white/[0.06]">
        <nav className="flex items-center gap-6" aria-label="Insight tabs">
          {(
            [
              ["projects", "Projects"],
              ["efficiency", "Efficiency"],
              ["pricing", "Pricing"],
            ] as const
          ).map(([key, label]) => {
            const active = tab === key;
            return (
              <button
                key={key}
                type="button"
                data-testid={`drawer-tab-${key}`}
                onClick={() => setTab(key)}
                className={`relative pb-3 text-[13px] font-medium tracking-wide transition focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-cyan-400/60 ${
                  active
                    ? "text-white"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                {label}
                {active && (
                  <span className="absolute inset-x-0 bottom-0 h-[1.5px] bg-cyan-400 shadow-[0_0_8px_rgba(34,211,238,0.65)]" />
                )}
              </button>
            );
          })}
        </nav>

        {onClose && (
          <button
            type="button"
            onClick={onClose}
            aria-label="Collapse insights drawer"
            className="mono mb-2 rounded px-1.5 py-0.5 text-[10px] tracking-wider text-slate-500 transition hover:bg-white/[0.05] hover:text-slate-200"
          >
            Hide
          </button>
        )}
      </div>

      {/* Scrollable panel body */}
      <div className="mt-6 flex-1 space-y-6 overflow-y-auto pr-1">
        {tab === "projects" && (
          <div data-testid="drawer-panel-projects" className="space-y-6">
            <section>
              <h2 className="mono mb-4 text-[10px] uppercase tracking-[0.2em] text-slate-400">
                By Repository
              </h2>

              {snapshot.projects.length === 0 ? (
                <p className="text-xs text-slate-500">
                  No repository paths recorded in this view yet.
                </p>
              ) : (
                <div className="space-y-4">
                  {snapshot.projects.slice(0, 8).map((proj) => {
                    const widthPct =
                      maxProjectTokens > 0
                        ? Math.max(4, (proj.totalTokens / maxProjectTokens) * 100)
                        : 0;
                    return (
                      <div key={proj.name} className="space-y-1.5">
                        <div className="flex items-baseline justify-between gap-3">
                          <span className="truncate text-[13px] font-medium text-slate-100">
                            {proj.name}
                          </span>
                          <div className="mono flex shrink-0 items-baseline gap-2.5 text-[12px]">
                            <span className="text-slate-200">
                              {formatCompactTokens(proj.totalTokens)}
                            </span>
                            <span className="w-12 text-right text-slate-500">
                              {formatUsd(proj.estimatedCostUsd).replace(".00", "")}
                            </span>
                          </div>
                        </div>
                        <div className="h-[4px] w-full overflow-hidden rounded-full bg-white/[0.06]">
                          <div
                            className="h-full rounded-full transition-all duration-300"
                            style={{
                              width: `${widthPct}%`,
                              background: projectBarGradient(proj),
                              boxShadow: `0 0 10px ${colorForProvider(proj.providers[0] ?? "antigravity")}55`,
                            }}
                          />
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </section>

            {/* Quick Cache & Reasoning summary right under repos (matching Phase 2 mockup) */}
            <div className="border-t border-white/[0.06] pt-6">
              <EfficiencySection snapshot={snapshot} compact />
            </div>
          </div>
        )}

        {tab === "efficiency" && (
          <div data-testid="drawer-panel-efficiency">
            <EfficiencySection snapshot={snapshot} compact={false} />
          </div>
        )}

        {tab === "pricing" && (
          <div data-testid="drawer-panel-pricing" className="space-y-4">
            <div className="flex items-center justify-between">
              <h2 className="mono text-[10px] uppercase tracking-[0.2em] text-slate-400">
                Active Model Rates
              </h2>
              <span className="mono text-[10px] text-slate-500">$/1M tok</span>
            </div>

            <div className="space-y-2.5">
              {snapshot.modelShares.map((m) => (
                <div
                  key={m.slug}
                  className="rounded-lg border border-white/[0.05] bg-white/[0.02] px-3 py-2.5"
                >
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex min-w-0 items-center gap-2">
                      <span
                        className="h-2 w-2 shrink-0 rounded-full"
                        style={{ backgroundColor: colorForModel(m.slug) }}
                      />
                      <span className="truncate text-[12px] font-medium text-slate-100">
                        {m.displayName}
                      </span>
                      {m.rateSource === "estimated" && (
                        <span className="mono rounded border border-amber-400/35 bg-amber-400/10 px-1 py-0.2 text-[9px] uppercase tracking-wider text-amber-300">
                          est
                        </span>
                      )}
                      {m.rateSource === "override" && (
                        <span className="mono rounded border border-cyan-400/35 bg-cyan-400/10 px-1 py-0.2 text-[9px] uppercase tracking-wider text-cyan-300">
                          ovr
                        </span>
                      )}
                    </div>
                    <span className="mono text-[11px] text-emerald-400">
                      {formatUsd(m.estimatedCostUsd)}
                    </span>
                  </div>
                  <div className="mono mt-1.5 flex items-center gap-3 text-[10px] text-slate-500">
                    <span>In ${m.inputPerM.toFixed(2)}</span>
                    <span>Cache ${m.cachedPerM.toFixed(3).replace(/0$/, "")}</span>
                    <span>Out ${m.outputPerM.toFixed(2)}</span>
                  </div>
                </div>
              ))}
            </div>

            <p className="mono border-t border-white/[0.05] pt-3 text-[10px] leading-relaxed text-slate-500">
              Override or add rates for newly released models in{" "}
              <span className="text-slate-300">~/.config/gravpulse/pricing.json</span>.
              Hot-reloads locally with zero network calls.
            </p>
          </div>
        )}
      </div>
    </aside>
  );
}

function EfficiencySection({
  snapshot,
  compact,
}: {
  snapshot: TelemetrySnapshot;
  compact: boolean;
}) {
  const { efficiency } = snapshot;
  const lowCount = efficiency.lowCacheSessionCount;
  const lowProviders = Array.from(
    new Set(efficiency.lowCacheSessions.map((s) => s.provider))
  );
  const lowLabel =
    lowProviders.length === 1
      ? lowProviders[0][0].toUpperCase() + lowProviders[0].slice(1)
      : "mixed";

  return (
    <section className="space-y-5">
      <h2 className="mono text-[10px] uppercase tracking-[0.2em] text-slate-400">
        Cache &amp; Reasoning Lens
      </h2>

      {/* Cache Hit Rate */}
      <div className="space-y-2">
        <div className="flex items-baseline justify-between">
          <span className="text-[13px] text-slate-200">Cache Hit Rate</span>
          <span className="mono text-[13px] font-medium text-emerald-400">
            {efficiency.cacheHitPercent.toFixed(1)}%
          </span>
        </div>
        <div className="h-[4px] w-full overflow-hidden rounded-full bg-white/[0.07]">
          <div
            className="h-full rounded-full bg-gradient-to-r from-cyan-400 to-teal-300 shadow-[0_0_10px_rgba(34,211,238,0.55)] transition-all duration-300"
            style={{ width: `${Math.min(100, Math.max(0, efficiency.cacheHitPercent))}%` }}
          />
        </div>
        {!compact && (
          <div className="mono flex justify-between text-[10px] text-slate-500">
            <span>Cached {formatCompactTokens(efficiency.cachedInput)}</span>
            <span>Uncached {formatCompactTokens(efficiency.uncachedInput)}</span>
          </div>
        )}
      </div>

      {/* Reasoning / Output Ratio */}
      <div className="space-y-2">
        <div className="flex items-baseline justify-between">
          <span className="text-[13px] text-slate-200">Reasoning / Output</span>
          <span className="mono text-[13px] font-medium text-violet-300">
            {efficiency.reasoningRatioPercent.toFixed(1)}%
          </span>
        </div>
        <div className="h-[4px] w-full overflow-hidden rounded-full bg-white/[0.07]">
          <div
            className="h-full rounded-full bg-gradient-to-r from-violet-500 to-fuchsia-400 shadow-[0_0_10px_rgba(167,139,250,0.55)] transition-all duration-300"
            style={{
              width: `${Math.min(100, Math.max(0, efficiency.reasoningRatioPercent))}%`,
            }}
          />
        </div>
        {!compact && (
          <div className="mono flex justify-between text-[10px] text-slate-500">
            <span>Reasoning {formatCompactTokens(efficiency.reasoningTokens)}</span>
            <span>Total Output {formatCompactTokens(efficiency.outputTokens)}</span>
          </div>
        )}
      </div>

      {/* Low cache hit alert */}
      {lowCount > 0 && (
        <div className="space-y-2.5 pt-1">
          <p
            data-testid="low-cache-notice"
            className="mono flex items-center gap-2 text-[11px] text-amber-300/90"
          >
            <span className="h-1.5 w-1.5 rounded-full bg-amber-400 shadow-[0_0_6px_rgba(251,191,36,0.7)]" />
            {lowCount} {lowLabel} {lowCount === 1 ? "session" : "sessions"} &lt; 40% cache hit
          </p>

          {!compact && efficiency.lowCacheSessions.length > 0 && (
            <div className="space-y-1.5">
              {efficiency.lowCacheSessions.map((sess) => (
                <div
                  key={`${sess.provider}-${sess.sessionId}`}
                  className="mono flex items-center justify-between rounded border border-white/[0.04] bg-white/[0.02] px-2.5 py-1.5 text-[10px]"
                >
                  <div className="flex min-w-0 items-center gap-2">
                    <span
                      className="h-1.5 w-1.5 shrink-0 rounded-full"
                      style={{ backgroundColor: colorForProvider(sess.provider) }}
                    />
                    <span className="truncate text-slate-300">
                      {sess.project ?? sess.sessionId.slice(0, 10)}
                    </span>
                    <span className="text-slate-600">
                      {formatCalls(sess.calls)}c
                    </span>
                  </div>
                  <span className="text-amber-300">
                    {sess.cacheHitPercent.toFixed(1)}%
                  </span>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </section>
  );
}
