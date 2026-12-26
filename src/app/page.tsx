"use client";

import { useCallback, useEffect, useState } from "react";

import {
  defaultTelemetryGateway,
  type SavePricingOverrideInput,
} from "@/application/telemetry/gateway";
import { useTelemetry } from "@/application/telemetry/useTelemetry";
import { ConcentricPulseCanvas } from "@/components/concentric/ConcentricPulseCanvas";
import { InsightDrawer } from "@/components/concentric/InsightDrawer";
import { MonthSwitcher } from "@/components/concentric/MonthSwitcher";
import { PulseShareModal } from "@/components/concentric/PulseShareModal";
import { WindowChrome } from "@/components/concentric/WindowChrome";
import { currentMonthKey } from "@/domain/telemetry/monthUtils";
import type { ProviderSlug, RingLens } from "@/domain/telemetry/types";

export default function HomePage() {
  const [selectedProvider, setSelectedProvider] =
    useState<ProviderSlug | null>(null);
  const [selectedMonth, setSelectedMonth] = useState<string>(() =>
    currentMonthKey()
  );
  const [lens, setLens] = useState<RingLens>("providers");
  const [drawerOpen, setDrawerOpen] = useState(true);
  const [shareOpen, setShareOpen] = useState(false);

  const { snapshot, loading, error, setSnapshot } = useTelemetry(
    defaultTelemetryGateway,
    selectedMonth,
    selectedProvider
  );

  const handleSavePricing = useCallback(
    async (
      input: Omit<SavePricingOverrideInput, "referenceMonth" | "provider">
    ) => {
      const updated = await defaultTelemetryGateway.savePricingOverride({
        ...input,
        referenceMonth: selectedMonth,
        provider: selectedProvider,
      });
      setSnapshot(updated);
    },
    [selectedMonth, selectedProvider, setSnapshot]
  );

  // Keyboard shortcut: press `i` to toggle the Insight Drawer (skip while typing in inputs).
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.isContentEditable)
      ) {
        return;
      }
      if (
        e.key.toLowerCase() === "i" &&
        !e.metaKey &&
        !e.ctrlKey &&
        !e.altKey
      ) {
        setDrawerOpen((prev) => !prev);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  return (
    <div className="relative flex h-screen w-screen overflow-hidden bg-[#05070C]">
      <WindowChrome />

      {/* Quiet top-left wordmark matching Phase 2 layout */}
      <div className="pointer-events-none fixed top-4 left-6 z-20 flex flex-col">
        <span className="text-[15px] font-medium tracking-tight text-slate-100">
          GravPulse
        </span>
        <span className="mono text-[10px] tracking-[0.14em] text-slate-500">
          local telemetry
        </span>
      </div>

      {/* Show drawer button when collapsed */}
      {!drawerOpen && (
        <button
          type="button"
          data-testid="open-drawer-btn"
          onClick={() => setDrawerOpen(true)}
          className="mono fixed top-12 right-5 z-20 rounded-full border border-white/[0.08] bg-[#0a0e18]/75 px-3 py-1 text-[10px] uppercase tracking-[0.16em] text-slate-300 backdrop-blur-md transition hover:border-cyan-400/40 hover:text-white"
        >
          Insights
        </button>
      )}

      <main className="relative z-10 flex h-full w-full flex-col lg:flex-row">
        <div className="relative flex flex-1 flex-col items-center justify-center overflow-hidden px-6 py-8">
          <div className="ambient-glow" aria-hidden="true" />

          {/* Minimal month switcher centered above the rings */}
          <div className="mb-3">
            <MonthSwitcher month={selectedMonth} onChange={setSelectedMonth} />
          </div>

          {loading && (
            <div
              role="status"
              className="flex flex-col items-center gap-4 text-slate-500"
            >
              <div className="h-28 w-28 animate-pulse rounded-full border border-cyan-500/25 bg-cyan-500/5" />
              <span className="mono text-[11px] uppercase tracking-[0.22em]">
                Reading telemetry…
              </span>
            </div>
          )}

          {!loading && error && (
            <div
              role="alert"
              className="rounded-xl border border-rose-500/20 bg-rose-950/20 px-5 py-4 text-center"
            >
              <p className="mono text-xs uppercase tracking-widest text-rose-300">
                Telemetry Unavailable
              </p>
              <p className="mt-1.5 text-xs text-slate-400">{error}</p>
            </div>
          )}

          {!loading && !error && snapshot && (
            <ConcentricPulseCanvas
              snapshot={snapshot}
              selectedProvider={selectedProvider}
              onSelectProvider={setSelectedProvider}
              lens={lens}
              onLensChange={setLens}
              showCompactLegend={drawerOpen}
            />
          )}
        </div>

        {!loading && !error && snapshot && drawerOpen && (
          <InsightDrawer
            snapshot={snapshot}
            onClose={() => setDrawerOpen(false)}
            onOpenShare={() => setShareOpen(true)}
            onSavePricing={handleSavePricing}
          />
        )}
      </main>

      {snapshot && (
        <PulseShareModal
          open={shareOpen}
          onClose={() => setShareOpen(false)}
          snapshot={snapshot}
          lens={lens}
        />
      )}
    </div>
  );
}
