"use client";

import { useEffect, useState } from "react";

import {
  defaultTelemetryGateway,
  type SavePricingOverrideInput,
} from "@/application/telemetry/gateway";
import {
  formatCalls,
  formatCompactTokens,
  formatUsd,
} from "@/domain/telemetry/formatters";
import { derivePrefixPattern } from "@/domain/telemetry/monthUtils";
import {
  colorForModel,
  colorForProvider,
} from "@/domain/telemetry/ringGeometry";
import type {
  DrawerTab,
  HotPathCluster,
  HotPathReport,
  ModelShare,
  ProjectShare,
  ProviderSlug,
  TelemetrySnapshot,
} from "@/domain/telemetry/types";

interface InsightDrawerProps {
  snapshot: TelemetrySnapshot;
  onClose?: () => void;
  onOpenShare?: () => void;
  onSavePricing?: (input: Omit<SavePricingOverrideInput, "referenceMonth" | "provider">) => Promise<void>;
}

function projectBarGradient(project: ProjectShare): string {
  const first = colorForProvider(project.providers[0] ?? "antigravity");
  const second = project.providers[1]
    ? colorForProvider(project.providers[1])
    : first;
  return `linear-gradient(90deg, ${first} 0%, ${second} 100%)`;
}

export function InsightDrawer({
  snapshot,
  onClose,
  onOpenShare,
  onSavePricing,
}: InsightDrawerProps) {
  const [tab, setTab] = useState<DrawerTab>("projects");
  const [editingSlug, setEditingSlug] = useState<string | null>(null);
  const [hotPathDays, setHotPathDays] = useState<number>(14);
  const [hotPathReport, setHotPathReport] = useState<HotPathReport | null>(null);
  const [hotPathLoading, setHotPathLoading] = useState(false);
  const [selectedCluster, setSelectedCluster] = useState<HotPathCluster | null>(null);
  const [copiedCmd, setCopiedCmd] = useState<string | null>(null);
  const maxProjectTokens = snapshot.projects[0]?.totalTokens ?? 0;

  useEffect(() => {
    if (tab !== "hotpaths") return;
    let cancelled = false;
    setHotPathLoading(true);
    defaultTelemetryGateway
      .fetchHotPathReport(hotPathDays)
      .then(async (res) => {
        if (cancelled) return;
        // If the default 14d window has no repeated clusters, auto-expand to 365d so
        // historical local logs surface immediately on first open.
        if (hotPathDays === 14 && res.hot_paths.length === 0 && res.total_tool_invocations === 0) {
          const allRes = await defaultTelemetryGateway.fetchHotPathReport(365);
          if (!cancelled) {
            setHotPathDays(365);
            setHotPathReport(allRes);
          }
          return;
        }
        setHotPathReport(res);
      })
      .finally(() => {
        if (!cancelled) setHotPathLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [tab, hotPathDays]);

  const copyCommand = (cmd: string) => {
    if (typeof navigator !== "undefined" && navigator.clipboard) {
      void navigator.clipboard.writeText(cmd);
    }
    setCopiedCmd(cmd);
    window.setTimeout(() => setCopiedCmd(null), 1600);
  };

  const hasPostIntroIncrease =
    snapshot.postIntroCostUsd > snapshot.estimatedCostUsd + 0.01;

  return (
    <aside
      data-testid="insight-drawer"
      aria-label="Project, efficiency, and pricing insights"
      className="flex h-full w-full flex-col border-l border-white/[0.06] bg-[#0a0e18]/75 px-7 pt-12 pb-6 backdrop-blur-xl lg:w-[410px] lg:shrink-0"
    >
      {/* Top tab bar */}
      <div className="flex items-center justify-between gap-2 border-b border-white/[0.06]">
        <nav className="flex items-center gap-4" aria-label="Insight tabs">
          {(
            [
              ["projects", "Projects"],
              ["efficiency", "Efficiency"],
              ["pricing", "Pricing"],
              ["hotpaths", "Hot Paths"],
            ] as const
          ).map(([key, label]) => {
            const active = tab === key;
            return (
              <button
                key={key}
                type="button"
                data-testid={`drawer-tab-${key}`}
                onClick={() => setTab(key)}
                className={`relative whitespace-nowrap pb-3 text-[12px] font-medium tracking-wide transition focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-cyan-400/60 ${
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

        <div className="mb-2 flex items-center gap-1.5">
          {onOpenShare && (
            <button
              type="button"
              data-testid="open-share-btn"
              onClick={onOpenShare}
              aria-label="Export monthly pulse card"
              className="mono rounded px-1.5 py-0.5 text-[10px] tracking-wider text-cyan-400/80 transition hover:bg-cyan-400/10 hover:text-cyan-300"
            >
              Share
            </button>
          )}
          {onClose && (
            <button
              type="button"
              onClick={onClose}
              aria-label="Collapse insights drawer"
              className="mono rounded px-1.5 py-0.5 text-[10px] tracking-wider text-slate-500 transition hover:bg-white/[0.05] hover:text-slate-200"
            >
              Hide
            </button>
          )}
        </div>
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
                            <span className="w-16 text-right text-slate-500">
                              {formatUsd(proj.estimatedCostUsd)}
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
            {hasPostIntroIncrease && (
              <div
                data-testid="post-intro-alert"
                className="flex items-center justify-between gap-2 rounded-lg border border-amber-400/25 bg-amber-400/[0.06] px-3 py-2 text-[11px]"
              >
                <span className="flex min-w-0 items-center gap-2 text-amber-200">
                  <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-amber-400 shadow-[0_0_6px_rgba(251,191,36,0.7)]" />
                  <span className="truncate">Post-intro rate impact</span>
                </span>
                <span className="mono shrink-0 text-amber-300">
                  {formatUsd(snapshot.estimatedCostUsd)} →{" "}
                  {formatUsd(snapshot.postIntroCostUsd)}
                </span>
              </div>
            )}

            <div className="flex items-center justify-between">
              <h2 className="mono text-[10px] uppercase tracking-[0.2em] text-slate-400">
                Active Model Rates
              </h2>
              <span className="mono text-[10px] text-slate-500">$/1M tok</span>
            </div>

            <div className="space-y-2.5">
              {snapshot.modelShares.map((m) =>
                editingSlug === m.slug && onSavePricing ? (
                  <InlineRateEditor
                    key={m.slug}
                    model={m}
                    onCancel={() => setEditingSlug(null)}
                    onSave={async (payload) => {
                      await onSavePricing(payload);
                      setEditingSlug(null);
                    }}
                  />
                ) : (
                  <button
                    key={m.slug}
                    type="button"
                    data-testid={`pricing-card-${m.slug}`}
                    onClick={() => {
                      if (onSavePricing) setEditingSlug(m.slug);
                    }}
                    className={`w-full rounded-lg border border-white/[0.05] bg-white/[0.02] px-3 py-2.5 text-left transition ${
                      onSavePricing
                        ? "cursor-pointer hover:border-white/15 hover:bg-white/[0.04]"
                        : "cursor-default"
                    }`}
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
                        {m.postIntroCostUsd > m.estimatedCostUsd + 0.01 && (
                          <span className="mono rounded border border-violet-400/30 bg-violet-500/10 px-1 py-0.2 text-[9px] uppercase tracking-wider text-violet-300">
                            post-intro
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
                      {onSavePricing && (
                        <span className="ml-auto text-slate-600">Edit</span>
                      )}
                    </div>
                  </button>
                )
              )}
            </div>

            <p className="mono border-t border-white/[0.05] pt-3 text-[10px] leading-relaxed text-slate-500">
              Click any model to override rates locally in{" "}
              <span className="text-slate-300">~/.config/gravpulse/pricing.json</span>.
              Zero network calls.
            </p>
          </div>
        )}

        {tab === "hotpaths" && (
          <HotPathsPanel
            report={hotPathReport}
            loading={hotPathLoading}
            windowDays={hotPathDays}
            selectedCluster={selectedCluster}
            copiedCmd={copiedCmd}
            onChangeWindowDays={(days) => {
              setSelectedCluster(null);
              setHotPathDays(days);
            }}
            onSelectCluster={setSelectedCluster}
            onCopyCommand={copyCommand}
          />
        )}
      </div>
    </aside>
  );
}

function providerSlugFromLabel(label: string): ProviderSlug {
  const lower = label.toLowerCase();
  if (lower.includes("claude")) return "claude";
  if (lower.includes("codex")) return "codex";
  if (lower.includes("grok")) return "grok";
  return "antigravity";
}

function HotPathsPanel({
  report,
  loading,
  windowDays,
  selectedCluster,
  copiedCmd,
  onChangeWindowDays,
  onSelectCluster,
  onCopyCommand,
}: {
  report: HotPathReport | null;
  loading: boolean;
  windowDays: number;
  selectedCluster: HotPathCluster | null;
  copiedCmd: string | null;
  onChangeWindowDays: (days: number) => void;
  onSelectCluster: (cluster: HotPathCluster | null) => void;
  onCopyCommand: (cmd: string) => void;
}) {
  if (loading && !report) {
    return (
      <div
        data-testid="drawer-panel-hotpaths"
        className="mono py-8 text-center text-[11px] text-slate-500"
      >
        Scanning local agent logs…
      </div>
    );
  }

  if (!report) {
    return (
      <div
        data-testid="drawer-panel-hotpaths"
        className="mono py-8 text-center text-[11px] text-slate-500"
      >
        No local Hot Paths detected yet.
      </div>
    );
  }

  if (selectedCluster) {
    const cliCmd = `hotpath promote ${selectedCluster.cluster_id} --test`;
    const maxProviderRuns = Math.max(
      1,
      ...Object.values(selectedCluster.provider_counts)
    );
    return (
      <div data-testid="drawer-panel-hotpaths-detail" className="space-y-5">
        <div className="flex items-center justify-between">
          <button
            type="button"
            onClick={() => onSelectCluster(null)}
            className="mono text-[11px] text-slate-400 transition hover:text-cyan-300"
          >
            ← Hot Paths
          </button>
          <span className="mono rounded border border-white/[0.08] px-1.5 py-0.5 text-[9px] uppercase tracking-wider text-slate-400">
            Read-only
          </span>
        </div>

        <div>
          <h2 className="mono text-[15px] font-medium text-white">
            {selectedCluster.slug}
          </h2>
          <p className="mono mt-1 text-[11px] text-slate-400">
            {selectedCluster.invocations} runs · {report.window_days}d ·{" "}
            <span className="text-amber-300">
              {selectedCluster.retry_rate.toFixed(0)}% retry
            </span>{" "}
            · {formatUsd(selectedCluster.attributed_cost_usd)}
          </p>
        </div>

        <section className="space-y-2">
          <div className="flex items-center justify-between">
            <h3 className="mono text-[10px] uppercase tracking-[0.2em] text-slate-400">
              Normalized Template
            </h3>
            <span className="mono rounded border border-emerald-400/25 bg-emerald-400/10 px-1.5 py-0.5 text-[9px] text-emerald-300">
              0 secrets · redacted
            </span>
          </div>
          <pre className="mono overflow-x-auto rounded-lg border border-white/[0.07] bg-[#060911] p-3 text-[11px] leading-relaxed text-cyan-200/90">
            {selectedCluster.normalized_template}
          </pre>
        </section>

        <section className="space-y-2.5">
          <h3 className="mono text-[10px] uppercase tracking-[0.2em] text-slate-400">
            Harness Breakdown
          </h3>
          {Object.entries(selectedCluster.provider_counts).map(([label, runs]) => {
            const slug = providerSlugFromLabel(label);
            const cost = selectedCluster.provider_costs_usd[label] ?? 0;
            const pct = Math.max(8, (runs / maxProviderRuns) * 100);
            return (
              <div key={label} className="space-y-1">
                <div className="mono flex items-center justify-between text-[11px]">
                  <span className="flex items-center gap-2 text-slate-200">
                    <span
                      className="h-1.5 w-1.5 rounded-full"
                      style={{ backgroundColor: colorForProvider(slug) }}
                    />
                    {label}
                  </span>
                  <span className="text-slate-400">
                    {runs} runs · {formatUsd(cost)}
                  </span>
                </div>
                <div className="h-[3px] w-full overflow-hidden rounded-full bg-white/[0.06]">
                  <div
                    className="h-full rounded-full"
                    style={{
                      width: `${pct}%`,
                      backgroundColor: colorForProvider(slug),
                    }}
                  />
                </div>
              </div>
            );
          })}
        </section>

        <section className="rounded-lg border border-white/[0.06] bg-white/[0.02] px-3 py-2.5">
          <div className="mono text-[9px] uppercase tracking-[0.18em] text-slate-500">
            Promotion Estimate
          </div>
          <div className="mono mt-1 flex items-baseline justify-between text-[12px] text-emerald-400">
            <span>-85% tokens/run</span>
            <span>~{formatUsd(selectedCluster.estimated_monthly_savings_usd)}/mo saved</span>
          </div>
        </section>

        <div className="flex items-center justify-between gap-2 rounded-lg border border-white/[0.08] bg-[#060911] px-3 py-2">
          <code className="mono truncate text-[11px] text-slate-200">
            <span className="text-cyan-400">$ </span>
            {cliCmd}
          </code>
          <button
            type="button"
            onClick={() => onCopyCommand(cliCmd)}
            className="mono shrink-0 rounded border border-cyan-400/35 px-2 py-0.5 text-[10px] text-cyan-300 transition hover:bg-cyan-400/15"
          >
            {copiedCmd === cliCmd ? "Copied" : "Copy"}
          </button>
        </div>
      </div>
    );
  }

  const maxRuns = report.hot_paths[0]?.invocations ?? 1;
  const deadTools = report.installed_tools
    .filter((t) => t.policy === "prune")
    .slice(0, 4);
  const graduatedJobs = report.graduated_jobs ?? [];
  const topCmd = report.hot_paths[0]
    ? `hotpath promote ${report.hot_paths[0].slug}`
    : "hotpath capture --last-session --test";

  return (
    <div data-testid="drawer-panel-hotpaths" className="space-y-6">
      {graduatedJobs.length > 0 && (
        <section
          data-testid="graduated-jobs-section"
          className="space-y-3 border-b border-white/[0.06] pb-5"
        >
          <div className="flex items-center justify-between gap-2">
            <h2 className="mono text-[10px] uppercase tracking-[0.2em] text-slate-400">
              Running on Hotpath
            </h2>
            <span className="mono text-[10px] text-emerald-400">
              {report.total_zero_token_runs} runs · {formatUsd(report.total_avoided_cost_usd)} saved
            </span>
          </div>

          <div className="mono flex items-center justify-between rounded-lg border border-emerald-400/20 bg-emerald-400/[0.05] px-3 py-2 text-[11px]">
            <span className="text-slate-300">Zero-token runs</span>
            <span className="text-emerald-300">
              {formatCompactTokens(report.total_avoided_tokens)} tok avoided · $0.00
            </span>
          </div>

          <div className="space-y-2.5">
            {graduatedJobs.map((job) => {
              const isRepair = job.status === "needs_repair";
              const isPaused = job.status === "paused";
              const actionCmd = isRepair
                ? `hotpath repair ${job.slug}`
                : `hotpath run ${job.slug}`;
              return (
                <div
                  key={job.slug}
                  data-testid={`graduated-job-${job.slug}`}
                  className={`space-y-1.5 rounded-lg border px-3 py-2.5 ${
                    isRepair
                      ? "border-amber-400/30 bg-amber-400/[0.05]"
                      : "border-white/[0.07] bg-white/[0.02]"
                  }`}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="mono truncate text-[12px] font-medium text-white">
                      {job.slug}
                    </span>
                    <span
                      className={`mono shrink-0 rounded border px-1.5 py-0.5 text-[9px] uppercase tracking-wider ${
                        isRepair
                          ? "border-amber-400/40 bg-amber-400/15 text-amber-300"
                          : isPaused
                            ? "border-white/15 bg-white/5 text-slate-400"
                            : "border-emerald-400/30 bg-emerald-400/10 text-emerald-300"
                      }`}
                    >
                      {isRepair ? "Needs Repair" : isPaused ? "Paused" : "Healthy"}
                    </span>
                  </div>

                  <div className="mono flex items-center justify-between text-[10px] text-slate-400">
                    <span>
                      {job.schedule_label ?? "Manual"} · {job.streak_runs}× streak
                    </span>
                    <span className="text-emerald-400">
                      {formatUsd(job.total_avoided_cost_usd)} saved
                    </span>
                  </div>

                  {isRepair && job.last_error_excerpt && (
                    <p className="mono truncate text-[10px] text-amber-200/80">
                      {job.last_error_excerpt}
                    </p>
                  )}

                  <div className="flex items-center justify-between gap-2 pt-0.5">
                    <code className="mono truncate text-[10px] text-slate-300">
                      <span className="text-cyan-400">$ </span>
                      {actionCmd}
                    </code>
                    <button
                      type="button"
                      onClick={() => onCopyCommand(actionCmd)}
                      className="mono shrink-0 rounded border border-white/[0.12] px-1.5 py-0.5 text-[9px] text-slate-300 transition hover:border-cyan-400/40 hover:text-cyan-300"
                    >
                      {copiedCmd === actionCmd ? "Copied" : "Copy"}
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      )}

      <section className="space-y-3">
        <div className="flex items-center justify-between gap-2">
          <h2 className="mono text-[10px] uppercase tracking-[0.2em] text-slate-400">
            Top Repeated Scripts
          </h2>
          <div className="mono flex items-center rounded border border-white/[0.08] bg-white/[0.02] p-0.5 text-[9px]">
            {(
              [
                [14, "14d"],
                [30, "30d"],
                [365, "All"],
              ] as const
            ).map(([d, label]) => (
              <button
                key={d}
                type="button"
                onClick={() => onChangeWindowDays(d)}
                className={`rounded px-1.5 py-0.5 transition ${
                  windowDays === d
                    ? "bg-cyan-400/20 text-cyan-200"
                    : "text-slate-500 hover:text-slate-300"
                }`}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        {report.hot_paths.length === 0 ? (
          <p className="mono text-[11px] text-slate-500">
            No repeated shell clusters found in the last {report.window_days} days.
          </p>
        ) : (
          <div className="space-y-3.5">
            {report.hot_paths.slice(0, 5).map((cluster) => {
              const widthPct = Math.max(8, (cluster.invocations / maxRuns) * 100);
              const providers = Object.keys(cluster.provider_counts).map(
                providerSlugFromLabel
              );
              const c1 = colorForProvider(providers[0] ?? "claude");
              const c2 = colorForProvider(providers[1] ?? providers[0] ?? "codex");
              return (
                <button
                  key={cluster.cluster_id}
                  type="button"
                  onClick={() => onSelectCluster(cluster)}
                  className="group block w-full space-y-1.5 text-left transition hover:opacity-95"
                >
                  <div className="flex items-baseline justify-between gap-2">
                    <span className="mono truncate text-[12px] text-slate-200 group-hover:text-cyan-300">
                      {cluster.slug}
                    </span>
                    <div className="mono flex shrink-0 items-center gap-2 text-[11px]">
                      {cluster.retry_rate >= 25 && (
                        <span className="rounded border border-amber-400/30 bg-amber-400/10 px-1.5 py-0.2 text-[9px] text-amber-300">
                          {cluster.retry_rate.toFixed(0)}% retry
                        </span>
                      )}
                      <span className="text-slate-300">{cluster.invocations}×</span>
                      <span className="text-white">
                        {formatUsd(cluster.attributed_cost_usd)}
                      </span>
                    </div>
                  </div>
                  <div className="h-[3px] w-full overflow-hidden rounded-full bg-white/[0.06]">
                    <div
                      className="h-full rounded-full"
                      style={{
                        width: `${widthPct}%`,
                        background: `linear-gradient(90deg, ${c1} 0%, ${c2} 100%)`,
                      }}
                    />
                  </div>
                </button>
              );
            })}
          </div>
        )}
      </section>

      <section className="space-y-2.5 border-t border-white/[0.06] pt-5">
        <h2 className="mono text-[10px] uppercase tracking-[0.2em] text-slate-400">
          Dead-Weight MCP Tools &amp; Skills
        </h2>
        <div className="mono flex items-baseline justify-between text-[11px]">
          <span className="text-slate-300">
            {report.dead_tool_count} unused tools
          </span>
          <span className="text-emerald-400">
            -{formatCompactTokens(report.reclaimable_tokens_per_turn)} tok/turn
          </span>
        </div>
        {deadTools.length > 0 && (
          <div className="space-y-1.5 pt-1">
            {deadTools.map((tool) => (
              <div
                key={tool.tool_name}
                className="mono flex items-center justify-between text-[11px] text-slate-400"
              >
                <span className="truncate pr-2">{tool.tool_name}</span>
                <span className="shrink-0 text-slate-500">
                  {formatCompactTokens(tool.schema_token_tax)} tok · 0 calls
                </span>
              </div>
            ))}
          </div>
        )}
      </section>

      <section className="space-y-2 border-t border-white/[0.06] pt-4">
        <div className="flex items-center justify-between gap-2 rounded-lg border border-white/[0.08] bg-[#060911] px-3 py-2">
          <code className="mono truncate text-[11px] text-slate-200">
            <span className="text-cyan-400">$ </span>
            {topCmd}
          </code>
          <button
            type="button"
            onClick={() => onCopyCommand(topCmd)}
            className="mono shrink-0 rounded border border-white/[0.12] px-2 py-0.5 text-[10px] text-slate-300 transition hover:border-cyan-400/40 hover:text-cyan-300"
          >
            {copiedCmd === topCmd ? "Copied" : "Copy"}
          </button>
        </div>
        <p className="mono text-center text-[10px] text-slate-500">
          Read-only · Local telemetry
        </p>
      </section>
    </div>
  );
}

function InlineRateEditor({
  model,
  onCancel,
  onSave,
}: {
  model: ModelShare;
  onCancel: () => void;
  onSave: (input: Omit<SavePricingOverrideInput, "referenceMonth" | "provider">) => Promise<void>;
}) {
  const [inputPerM, setInputPerM] = useState(model.inputPerM.toFixed(2));
  const [cachedPerM, setCachedPerM] = useState(model.cachedPerM.toString());
  const [outputPerM, setOutputPerM] = useState(model.outputPerM.toFixed(2));
  const [usePrefix, setUsePrefix] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const prefixPattern = derivePrefixPattern(model.slug);
  const pattern = usePrefix ? prefixPattern : model.slug;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const inVal = Number.parseFloat(inputPerM);
    const cacheVal = Number.parseFloat(cachedPerM);
    const outVal = Number.parseFloat(outputPerM);
    if (
      !Number.isFinite(inVal) ||
      !Number.isFinite(cacheVal) ||
      !Number.isFinite(outVal) ||
      inVal < 0 ||
      cacheVal < 0 ||
      outVal < 0
    ) {
      setError("Enter non-negative numbers.");
      return;
    }

    setSaving(true);
    setError(null);
    try {
      await onSave({
        pattern,
        inputPerM: inVal,
        cachedPerM: cacheVal,
        outputPerM: outVal,
      });
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
      setSaving(false);
    }
  };

  return (
    <form
      onSubmit={handleSubmit}
      data-testid="inline-rate-editor"
      className="rounded-lg border border-cyan-400/35 bg-cyan-500/[0.05] px-3 py-3"
    >
      <div className="flex items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2">
          <span
            className="h-2 w-2 shrink-0 rounded-full"
            style={{ backgroundColor: colorForModel(model.slug) }}
          />
          <span className="truncate text-[12px] font-medium text-white">
            {model.displayName}
          </span>
        </div>
        <span className="mono text-[10px] text-slate-400">{pattern}</span>
      </div>

      <div className="mt-3 grid grid-cols-3 gap-2">
        <label className="block">
          <span className="mono mb-1 block text-[9px] uppercase tracking-wider text-slate-400">
            Input
          </span>
          <input
            type="number"
            step="any"
            min="0"
            data-testid="rate-input-in"
            value={inputPerM}
            onChange={(e) => setInputPerM(e.target.value)}
            className="mono w-full rounded border border-white/[0.12] bg-[#050811] px-2 py-1 text-[11px] text-white focus:border-cyan-400/60 focus:outline-none"
          />
        </label>
        <label className="block">
          <span className="mono mb-1 block text-[9px] uppercase tracking-wider text-slate-400">
            Cached
          </span>
          <input
            type="number"
            step="any"
            min="0"
            data-testid="rate-input-cached"
            value={cachedPerM}
            onChange={(e) => setCachedPerM(e.target.value)}
            className="mono w-full rounded border border-white/[0.12] bg-[#050811] px-2 py-1 text-[11px] text-white focus:border-cyan-400/60 focus:outline-none"
          />
        </label>
        <label className="block">
          <span className="mono mb-1 block text-[9px] uppercase tracking-wider text-slate-400">
            Output
          </span>
          <input
            type="number"
            step="any"
            min="0"
            data-testid="rate-input-out"
            value={outputPerM}
            onChange={(e) => setOutputPerM(e.target.value)}
            className="mono w-full rounded border border-white/[0.12] bg-[#050811] px-2 py-1 text-[11px] text-white focus:border-cyan-400/60 focus:outline-none"
          />
        </label>
      </div>

      {error && (
        <p className="mt-2 text-[10px] text-rose-300">{error}</p>
      )}

      <div className="mt-3 flex items-center justify-between gap-2 border-t border-white/[0.06] pt-2.5">
        <label className="mono flex cursor-pointer items-center gap-1.5 text-[10px] text-slate-300">
          <input
            type="checkbox"
            checked={usePrefix}
            onChange={(e) => setUsePrefix(e.target.checked)}
            className="h-3 w-3 accent-cyan-400"
          />
          <span>Prefix {prefixPattern}-*</span>
        </label>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={onCancel}
            className="text-[11px] text-slate-400 hover:text-slate-200"
          >
            Cancel
          </button>
          <button
            type="submit"
            data-testid="rate-save-btn"
            disabled={saving}
            className="rounded border border-cyan-400/45 bg-cyan-400/15 px-2.5 py-1 text-[11px] font-medium text-cyan-200 transition hover:bg-cyan-400/25 disabled:opacity-50"
          >
            {saving ? "Saving…" : "Save"}
          </button>
        </div>
      </div>
    </form>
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
      ? `${lowProviders[0][0].toUpperCase() + lowProviders[0].slice(1)} `
      : "";

  return (
    <section className="space-y-5">
      <h2 className="mono text-[10px] uppercase tracking-[0.2em] text-slate-400">
        Cache &amp; Reasoning Lens
      </h2>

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
            style={{
              width: `${Math.min(100, Math.max(0, efficiency.cacheHitPercent))}%`,
            }}
          />
        </div>
        {!compact && (
          <div className="mono flex justify-between text-[10px] text-slate-500">
            <span>Cached {formatCompactTokens(efficiency.cachedInput)}</span>
            <span>Uncached {formatCompactTokens(efficiency.uncachedInput)}</span>
          </div>
        )}
      </div>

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

      {lowCount > 0 && (
        <div className="space-y-2.5 pt-1">
          <p
            data-testid="low-cache-notice"
            className="mono flex items-center gap-2 text-[11px] text-amber-300/90"
          >
            <span className="h-1.5 w-1.5 rounded-full bg-amber-400 shadow-[0_0_6px_rgba(251,191,36,0.7)]" />
            {lowCount} {lowLabel}{lowCount === 1 ? "session" : "sessions"} &lt; 40% cache hit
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
