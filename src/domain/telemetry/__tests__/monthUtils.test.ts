import { describe, expect, it } from "vitest";

import {
  currentMonthKey,
  derivePrefixPattern,
  formatMonthLabel,
  shiftMonthKey,
} from "../monthUtils";

describe("monthUtils", () => {
  it("formats currentMonthKey with zero-padded month", () => {
    expect(currentMonthKey(new Date(2026, 0, 5))).toBe("2026-01");
    expect(currentMonthKey(new Date(2026, 11, 26))).toBe("2026-12");
  });

  it("shifts months across year boundaries", () => {
    expect(shiftMonthKey("2027-01", -1)).toBe("2026-12");
    expect(shiftMonthKey("2026-12", 1)).toBe("2027-01");
    expect(shiftMonthKey("2026-06", -6)).toBe("2025-12");
  });

  it("formats month labels and falls back for invalid keys", () => {
    expect(formatMonthLabel("2026-12")).toBe("Dec 2026");
    expect(formatMonthLabel("2027-01")).toBe("Jan 2027");
    expect(formatMonthLabel("invalid")).toBe("invalid");
  });

  it("derives short prefix patterns for model slugs", () => {
    expect(derivePrefixPattern("gpt-6-codex")).toBe("gpt-6");
    expect(derivePrefixPattern("claude-sonnet-6-0")).toBe("claude-sonnet-6");
    expect(derivePrefixPattern("grok-4")).toBe("grok-4");
  });
});
