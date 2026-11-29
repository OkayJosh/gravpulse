import { describe, expect, it } from "vitest";
import {
  formatCalls,
  formatCompactTokens,
  formatDeltaPercent,
  formatUsd,
} from "../formatters";

describe("telemetry formatters", () => {
  it("formats token counts cleanly across scales", () => {
    expect(formatCompactTokens(0)).toBe("0");
    expect(formatCompactTokens(-5)).toBe("0");
    expect(formatCompactTokens(950)).toBe("950");
    expect(formatCompactTokens(12_400)).toBe("12.4K");
    expect(formatCompactTokens(571_000)).toBe("571K");
    expect(formatCompactTokens(17_564_509)).toBe("17.6M");
    expect(formatCompactTokens(505_439_438)).toBe("505M");
    expect(formatCompactTokens(4_178_113_315)).toBe("4.18B");
  });

  it("formats monthly delta percentages including null baselines", () => {
    expect(formatDeltaPercent(null)).toBe("New");
    expect(formatDeltaPercent(726.6)).toBe("+727%");
    expect(formatDeltaPercent(-14.2)).toBe("-14%");
    expect(formatDeltaPercent(0)).toBe("0%");
  });

  it("formats USD currency and call counts", () => {
    expect(formatUsd(821.2)).toBe("$821.20");
    expect(formatUsd(1272.68)).toBe("$1,272.68");
    expect(formatUsd(0)).toBe("$0.00");
    expect(formatCalls(37622)).toBe("37,622");
    expect(formatCalls(0)).toBe("0");
  });
});
