"use client";

import { useEffect, useMemo, useRef, useState } from "react";

import {
  formatCalls,
  formatCompactTokens,
  formatUsd,
} from "@/domain/telemetry/formatters";
import {
  colorForProvider,
  computeComparisonArcs,
  computeModelSegments,
} from "@/domain/telemetry/ringGeometry";
import type { RingLens, TelemetrySnapshot } from "@/domain/telemetry/types";

interface PulseShareModalProps {
  open: boolean;
  onClose: () => void;
  snapshot: TelemetrySnapshot;
  lens: RingLens;
}

function escapeXml(raw: string): string {
  return raw
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function buildPulseCardSvg(
  snapshot: TelemetrySnapshot,
  lens: RingLens,
  includeTopRepo: boolean
): string {
  const inputArcs = computeComparisonArcs(
    146,
    snapshot.inputComparison.currentTokens,
    snapshot.inputComparison.previousTokens,
    0.85
  );
  const outputArcs = computeComparisonArcs(
    118,
    snapshot.outputComparison.currentTokens,
    snapshot.outputComparison.previousTokens,
    0.81
  );

  const innerInput =
    lens === "providers"
      ? snapshot.providers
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
          }))
      : snapshot.modelShares;

  const segments = computeModelSegments(92, innerInput, 6).map((s) => ({
    ...s,
    color: lens === "providers" ? colorForProvider(s.slug) : s.color,
  }));

  const topProvider =
    [...snapshot.providers]
      .filter((p) => p.totalTokens > 0)
      .sort((a, b) => b.totalTokens - a.totalTokens)[0]?.displayName ?? "Local";
  const topRepo = includeTopRepo ? snapshot.projects[0]?.name : null;

  const segXml = segments
    .map(
      (s) =>
        `<circle cx="280" cy="285" r="92" fill="none" stroke="${s.color}" stroke-width="10" stroke-linecap="${
          lens === "providers" ? "round" : "butt"
        }" stroke-dasharray="${s.dashArray}" stroke-dashoffset="${
          s.dashOffset
        }" transform="rotate(-90 280 285)" filter="url(#gpGlow)" />`
    )
    .join("\n  ");

  const coreTopLabel =
    lens === "providers" ? "ALL TOOLS" : "TOTAL PULSE";
  const footText = topRepo
    ? `Top repo: ${escapeXml(topRepo)} · gravpulse.etentlabs.com`
    : "gravpulse.etentlabs.com · 100% local telemetry";

  return `<svg xmlns="http://www.w3.org/2000/svg" width="560" height="610" viewBox="0 0 560 610">
  <defs>
    <radialGradient id="gpBg" cx="50%" cy="44%" r="72%">
      <stop offset="0%" stop-color="#0b1824" />
      <stop offset="45%" stop-color="#090a16" />
      <stop offset="100%" stop-color="#05070c" />
    </radialGradient>
    <linearGradient id="gpCyan" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#22d3ee" />
      <stop offset="100%" stop-color="#06b6d4" />
    </linearGradient>
    <linearGradient id="gpViolet" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#c084fc" />
      <stop offset="100%" stop-color="#8b5cf6" />
    </linearGradient>
    <filter id="gpGlow" x="-25%" y="-25%" width="150%" height="150%">
      <feGaussianBlur stdDeviation="4.5" result="blur" />
      <feMerge><feMergeNode in="blur" /><feMergeNode in="SourceGraphic" /></feMerge>
    </filter>
  </defs>
  <rect x="0.5" y="0.5" width="559" height="609" rx="24" fill="url(#gpBg)" stroke="rgba(255,255,255,0.12)" />
  <circle cx="48" cy="46" r="11" fill="none" stroke="#22d3ee" stroke-width="2" />
  <circle cx="48" cy="46" r="7" fill="none" stroke="#c084fc" stroke-width="1.6" />
  <circle cx="48" cy="46" r="3" fill="#22d3ee" />
  <text x="68" y="51" fill="#f8fafc" font-family="Geist, system-ui, sans-serif" font-size="16" font-weight="500">GravPulse</text>
  <text x="524" y="50" text-anchor="end" fill="#94a3b8" font-family="Geist Mono, monospace" font-size="11" letter-spacing="2">${escapeXml(
    snapshot.currentMonthLabel.toUpperCase()
  )}</text>

  <circle cx="280" cy="285" r="146" fill="none" stroke="#0e1626" stroke-width="11" />
  <circle cx="280" cy="285" r="118" fill="none" stroke="#161226" stroke-width="10" />
  <circle cx="280" cy="285" r="92" fill="none" stroke="#0f172a" stroke-width="9" />
  ${
    inputArcs.ghostLength > 0
      ? `<circle cx="280" cy="285" r="146" fill="none" stroke="#155e75" stroke-width="11" stroke-linecap="round" stroke-dasharray="${inputArcs.ghostDashArray}" transform="rotate(-90 280 285)" opacity="0.4" />`
      : ""
  }
  ${
    outputArcs.ghostLength > 0
      ? `<circle cx="280" cy="285" r="118" fill="none" stroke="#581c87" stroke-width="10" stroke-linecap="round" stroke-dasharray="${outputArcs.ghostDashArray}" transform="rotate(-90 280 285)" opacity="0.4" />`
      : ""
  }
  ${
    inputArcs.activeLength > 0
      ? `<circle cx="280" cy="285" r="146" fill="none" stroke="url(#gpCyan)" stroke-width="11" stroke-linecap="round" stroke-dasharray="${inputArcs.activeDashArray}" transform="rotate(-90 280 285)" filter="url(#gpGlow)" />`
      : ""
  }
  ${
    outputArcs.activeLength > 0
      ? `<circle cx="280" cy="285" r="118" fill="none" stroke="url(#gpViolet)" stroke-width="10" stroke-linecap="round" stroke-dasharray="${outputArcs.activeDashArray}" transform="rotate(-90 280 285)" filter="url(#gpGlow)" />`
      : ""
  }
  ${segXml}

  <line x1="280" y1="119" x2="280" y2="128" stroke="rgba(255,255,255,0.14)" />
  <line x1="280" y1="442" x2="280" y2="451" stroke="rgba(255,255,255,0.14)" />
  <line x1="114" y1="285" x2="123" y2="285" stroke="rgba(255,255,255,0.14)" />
  <line x1="437" y1="285" x2="446" y2="285" stroke="rgba(255,255,255,0.14)" />

  <circle cx="280" cy="285" r="76" fill="rgba(7,11,20,0.82)" stroke="rgba(34,211,238,0.28)" />
  <text x="280" y="256" text-anchor="middle" fill="#22d3ee" font-family="Geist Mono, monospace" font-size="9.5" letter-spacing="2">${coreTopLabel}</text>
  <text x="280" y="295" text-anchor="middle" fill="#ffffff" font-family="Geist Mono, monospace" font-size="34" font-weight="300">${escapeXml(
    formatCompactTokens(snapshot.totalTokens)
  )}</text>
  <text x="280" y="317" text-anchor="middle" fill="#94a3b8" font-family="Geist Mono, monospace" font-size="11">${escapeXml(
    formatCalls(snapshot.totalCalls)
  )} calls</text>

  <line x1="36" y1="490" x2="524" y2="490" stroke="rgba(255,255,255,0.08)" />
  <text x="115" y="518" text-anchor="middle" fill="#64748b" font-family="Geist Mono, monospace" font-size="10" letter-spacing="1.6">CACHE HIT</text>
  <text x="115" y="544" text-anchor="middle" fill="#34d399" font-family="Geist Mono, monospace" font-size="20">${snapshot.cacheHitPercent.toFixed(
    1
  )}%</text>
  <text x="280" y="518" text-anchor="middle" fill="#64748b" font-family="Geist Mono, monospace" font-size="10" letter-spacing="1.6">API VALUE</text>
  <text x="280" y="544" text-anchor="middle" fill="#f8fafc" font-family="Geist Mono, monospace" font-size="20">${escapeXml(
    formatUsd(snapshot.estimatedCostUsd)
  )}</text>
  <text x="445" y="518" text-anchor="middle" fill="#64748b" font-family="Geist Mono, monospace" font-size="10" letter-spacing="1.6">TOP TOOL</text>
  <text x="445" y="544" text-anchor="middle" fill="#22d3ee" font-family="Geist, system-ui, sans-serif" font-size="19" font-weight="500">${escapeXml(
    topProvider
  )}</text>
  <text x="280" y="582" text-anchor="middle" fill="#64748b" font-family="Geist Mono, monospace" font-size="10.5" letter-spacing="0.8">${footText}</text>
</svg>`;
}

export function PulseShareModal({
  open,
  onClose,
  snapshot,
  lens,
}: PulseShareModalProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);
  const [anonymizeRepos, setAnonymizeRepos] = useState(true);
  const [savingPng, setSavingPng] = useState(false);
  const [savedPath, setSavedPath] = useState<string | null>(null);
  const [copiedSvg, setCopiedSvg] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const svgMarkup = useMemo(
    () => buildPulseCardSvg(snapshot, lens, !anonymizeRepos),
    [snapshot, lens, anonymizeRepos]
  );

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;
    if (open && !dialog.open) {
      setSavedPath(null);
      setCopiedSvg(false);
      setErrorMsg(null);
      if (typeof dialog.showModal === "function") dialog.showModal();
      else dialog.setAttribute("open", "");
    } else if (!open && dialog.open) {
      if (typeof dialog.close === "function") dialog.close();
      else dialog.removeAttribute("open");
    }
  }, [open]);

  if (!open) return null;

  const handleCopySvg = async () => {
    setErrorMsg(null);
    try {
      await navigator.clipboard.writeText(svgMarkup);
      setCopiedSvg(true);
      setTimeout(() => setCopiedSvg(false), 2000);
    } catch {
      setErrorMsg("Could not copy SVG to clipboard.");
    }
  };

  const handleSavePng = () => {
    setSavingPng(true);
    setSavedPath(null);
    setErrorMsg(null);

    // Use a data URL (not blob:) so Tauri's CSP `img-src 'self' data:` allows loading the SVG.
    const dataUrl = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(
      svgMarkup
    )}`;
    const filename = `gravpulse-${snapshot.currentMonth}.png`;
    const img = new Image();

    img.onerror = () => {
      setSavingPng(false);
      setErrorMsg("Could not render card preview to PNG.");
    };

    img.onload = () => {
      const canvas = document.createElement("canvas");
      canvas.width = 1120;
      canvas.height = 1220;
      const ctx = canvas.getContext("2d");
      if (!ctx) {
        setSavingPng(false);
        setErrorMsg("Canvas context is unavailable.");
        return;
      }
      ctx.drawImage(img, 0, 0, canvas.width, canvas.height);

      canvas.toBlob(async (png) => {
        if (!png) {
          setSavingPng(false);
          setErrorMsg("PNG encoding failed.");
          return;
        }
        try {
          if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
            const bytes = Array.from(new Uint8Array(await png.arrayBuffer()));
            const { invoke } = await import("@tauri-apps/api/core");
            const path = await invoke<string>("save_pulse_card_png", {
              filename,
              pngBytes: bytes,
            });
            setSavedPath(path);
          } else {
            const pngUrl = URL.createObjectURL(png);
            const a = document.createElement("a");
            a.href = pngUrl;
            a.download = filename;
            document.body.appendChild(a);
            a.click();
            a.remove();
            setTimeout(() => URL.revokeObjectURL(pngUrl), 1000);
            setSavedPath(`Downloads/${filename}`);
          }
        } catch (err: unknown) {
          setErrorMsg(
            err instanceof Error ? err.message : `Failed to save ${filename}`
          );
        } finally {
          setSavingPng(false);
        }
      }, "image/png");
    };

    img.src = dataUrl;
  };

  return (
    <dialog
      ref={dialogRef}
      data-testid="share-modal"
      aria-label="Export Monthly Pulse Card"
      onCancel={onClose}
      onClick={(e) => {
        if (e.target === dialogRef.current) onClose();
      }}
      className="m-auto w-[min(500px,calc(100vw-32px))] rounded-2xl border border-white/[0.1] bg-[#070b14]/95 p-5 text-slate-200 shadow-[0_32px_96px_rgba(0,0,0,0.85)] backdrop:bg-[#020408]/75 backdrop:backdrop-blur-sm"
    >
      <div className="mb-3 flex items-center justify-between">
        <span className="mono text-[10px] uppercase tracking-[0.2em] text-slate-400">
          Export Monthly Pulse Card
        </span>
        <button
          type="button"
          onClick={onClose}
          aria-label="Close export modal"
          className="flex h-7 w-7 items-center justify-center rounded-full bg-white/[0.06] text-sm text-slate-300 transition hover:bg-white/[0.12] hover:text-white"
        >
          ×
        </button>
      </div>

      <div
        data-testid="share-modal-preview"
        className="w-full overflow-hidden rounded-3xl [&>svg]:block [&>svg]:h-auto [&>svg]:w-full"
        dangerouslySetInnerHTML={{ __html: svgMarkup }}
      />

      <div className="mt-4 flex flex-wrap items-center justify-between gap-3 rounded-xl border border-white/[0.08] bg-[#0a0e18]/85 px-3.5 py-2.5">
        <label className="flex cursor-pointer items-center gap-2 text-xs text-slate-300">
          <input
            type="checkbox"
            checked={anonymizeRepos}
            onChange={(e) => setAnonymizeRepos(e.target.checked)}
            className="h-3.5 w-3.5 accent-cyan-400"
          />
          <span>Anonymize repos</span>
        </label>

        <div className="flex items-center gap-2">
          <button
            type="button"
            data-testid="copy-svg-btn"
            onClick={handleCopySvg}
            className={`rounded-lg border px-3 py-1.5 text-xs transition ${
              copiedSvg
                ? "border-emerald-400/40 bg-emerald-400/10 text-emerald-300"
                : "border-white/[0.12] bg-white/[0.04] text-slate-200 hover:border-white/25 hover:text-white"
            }`}
          >
            {copiedSvg ? "Copied ✓" : "Copy SVG"}
          </button>
          <button
            type="button"
            data-testid="save-png-btn"
            disabled={savingPng}
            onClick={handleSavePng}
            className={`rounded-lg px-3.5 py-1.5 text-xs font-semibold transition disabled:opacity-60 ${
              savedPath
                ? "bg-emerald-400 text-[#041410] shadow-[0_0_20px_rgba(52,211,153,0.3)] hover:bg-emerald-300"
                : "bg-cyan-400 text-[#041016] shadow-[0_0_20px_rgba(34,211,238,0.28)] hover:bg-cyan-300"
            }`}
          >
            {savingPng ? "Saving…" : savedPath ? "Saved ✓" : "Save PNG"}
          </button>
        </div>
      </div>

      {savedPath && (
        <p
          role="status"
          data-testid="save-png-status"
          className="mono mt-2.5 truncate rounded-lg border border-emerald-400/20 bg-emerald-400/[0.06] px-3 py-1.5 text-[11px] text-emerald-300"
          title={savedPath}
        >
          Saved PNG to {savedPath}
        </p>
      )}
      {errorMsg && (
        <p
          role="alert"
          data-testid="save-png-error"
          className="mono mt-2.5 rounded-lg border border-rose-400/25 bg-rose-500/[0.08] px-3 py-1.5 text-[11px] text-rose-300"
        >
          {errorMsg}
        </p>
      )}
    </dialog>
  );
}
