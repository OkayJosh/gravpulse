const MONTH_NAMES = [
  "Jan",
  "Feb",
  "Mar",
  "Apr",
  "May",
  "Jun",
  "Jul",
  "Aug",
  "Sep",
  "Oct",
  "Nov",
  "Dec",
] as const;

export function currentMonthKey(now: Date = new Date()): string {
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, "0");
  return `${y}-${m}`;
}

export function shiftMonthKey(ym: string, deltaMonths: number): string {
  const [yStr, mStr] = ym.split("-");
  const y = Number.parseInt(yStr ?? "", 10);
  const m = Number.parseInt(mStr ?? "", 10);
  if (!Number.isFinite(y) || !Number.isFinite(m) || m < 1 || m > 12) {
    return currentMonthKey();
  }
  const total = y * 12 + (m - 1) + deltaMonths;
  const nextY = Math.floor(total / 12);
  const nextM = (total % 12 + 12) % 12 + 1;
  return `${nextY}-${String(nextM).padStart(2, "0")}`;
}

export function formatMonthLabel(ym: string): string {
  const [yStr, mStr] = ym.split("-");
  const y = Number.parseInt(yStr ?? "", 10);
  const m = Number.parseInt(mStr ?? "", 10);
  if (!Number.isFinite(y) || !Number.isFinite(m) || m < 1 || m > 12) {
    return ym;
  }
  return `${MONTH_NAMES[m - 1]} ${y}`;
}

/**
 * Derives a short prefix pattern for newly released models (e.g. `gpt-6-codex` -> `gpt-6`,
 * `claude-sonnet-6-0` -> `claude-sonnet-6`).
 */
export function derivePrefixPattern(slug: string): string {
  const parts = slug.trim().toLowerCase().split("-").filter(Boolean);
  if (parts.length <= 2) return parts.join("-");
  return parts.slice(0, -1).join("-");
}
