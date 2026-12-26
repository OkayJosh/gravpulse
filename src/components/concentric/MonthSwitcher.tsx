"use client";

import {
  currentMonthKey,
  formatMonthLabel,
  shiftMonthKey,
} from "@/domain/telemetry/monthUtils";

interface MonthSwitcherProps {
  month: string;
  onChange: (nextMonth: string) => void;
}

/**
 * Minimal hairline month switcher (`< Dec 2026 >`) matching GravPulse's dark instrument chrome.
 */
export function MonthSwitcher({ month, onChange }: MonthSwitcherProps) {
  const maxMonth = currentMonthKey();
  const canGoNext = month < maxMonth;

  return (
    <div
      data-testid="month-switcher"
      className="inline-flex items-center gap-2 rounded-full border border-white/[0.08] bg-[#0a0e18]/75 px-2 py-1 backdrop-blur-md"
    >
      <button
        type="button"
        data-testid="month-prev-btn"
        aria-label="Previous month"
        onClick={() => onChange(shiftMonthKey(month, -1))}
        className="mono flex h-6 w-6 items-center justify-center rounded-full text-slate-400 transition hover:bg-white/[0.07] hover:text-white focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-cyan-400/60"
      >
        ‹
      </button>
      <span
        data-testid="month-label"
        className="mono min-w-[78px] text-center text-[11px] tracking-[0.08em] text-slate-200"
      >
        {formatMonthLabel(month)}
      </span>
      <button
        type="button"
        data-testid="month-next-btn"
        aria-label="Next month"
        disabled={!canGoNext}
        onClick={() => {
          if (canGoNext) onChange(shiftMonthKey(month, 1));
        }}
        className="mono flex h-6 w-6 items-center justify-center rounded-full text-slate-400 transition hover:bg-white/[0.07] hover:text-white focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-cyan-400/60 disabled:cursor-not-allowed disabled:opacity-25 disabled:hover:bg-transparent disabled:hover:text-slate-400"
      >
        ›
      </button>
    </div>
  );
}
