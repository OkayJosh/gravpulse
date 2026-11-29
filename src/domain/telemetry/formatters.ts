export function formatCompactTokens(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "0";
  if (value >= 1_000_000_000) {
    return `${(value / 1_000_000_000).toFixed(2)}B`;
  }
  if (value >= 1_000_000) {
    const m = value / 1_000_000;
    return m >= 100 ? `${Math.round(m)}M` : `${m.toFixed(1)}M`;
  }
  if (value >= 1_000) {
    const k = value / 1_000;
    return k >= 100 ? `${Math.round(k)}K` : `${k.toFixed(1)}K`;
  }
  return Math.round(value).toLocaleString("en-US");
}

export function formatDeltaPercent(delta: number | null): string {
  if (delta === null || !Number.isFinite(delta)) return "New";
  const rounded = Math.round(delta);
  if (rounded > 0) return `+${rounded}%`;
  return `${rounded}%`;
}

export function formatUsd(amount: number): string {
  if (!Number.isFinite(amount) || amount <= 0) return "$0.00";
  return `$${amount.toLocaleString("en-US", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  })}`;
}

export function formatCalls(calls: number): string {
  if (!Number.isFinite(calls) || calls <= 0) return "0";
  return Math.round(calls).toLocaleString("en-US");
}
