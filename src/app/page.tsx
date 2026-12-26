"use client";

import { useState } from "react";

import { defaultTelemetryGateway } from "@/application/telemetry/gateway";
import { useTelemetry } from "@/application/telemetry/useTelemetry";
import { ConcentricPulseCanvas } from "@/components/concentric/ConcentricPulseCanvas";
import { WindowChrome } from "@/components/concentric/WindowChrome";
import type { ProviderSlug } from "@/domain/telemetry/types";

export default function HomePage() {
  const [selectedProvider, setSelectedProvider] =
    useState<ProviderSlug | null>(null);
  const { snapshot, loading, error } = useTelemetry(
    defaultTelemetryGateway,
    undefined,
    selectedProvider
  );

  return (
    <div className="relative flex min-h-screen w-screen flex-col items-center justify-center overflow-hidden bg-[#05070C]">
      <div className="ambient-glow" aria-hidden="true" />
      <WindowChrome />

      <main className="relative z-10 flex w-full max-w-4xl flex-col items-center justify-center px-6">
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
          />
        )}
      </main>
    </div>
  );
}
