import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import {
  DEMO_HOTPATH_REPORT,
  DEMO_SNAPSHOT,
  type TelemetryGateway,
} from "@/application/telemetry/gateway";
import { useTelemetry } from "@/application/telemetry/useTelemetry";
import type { TelemetrySnapshot } from "@/domain/telemetry/types";

describe("useTelemetry", () => {
  it("loads snapshot from gateway and reacts to live updates", async () => {
    let listener: ((s: TelemetrySnapshot) => void) | null = null;
    const unlisten = vi.fn();

    const mockGateway: TelemetryGateway = {
      fetchSnapshot: vi.fn().mockResolvedValue(DEMO_SNAPSHOT),
      fetchHotPathReport: vi.fn().mockResolvedValue(DEMO_HOTPATH_REPORT),
      savePricingOverride: vi.fn().mockResolvedValue(DEMO_SNAPSHOT),
      subscribe: vi.fn().mockImplementation(async (cb) => {
        listener = cb;
        return unlisten;
      }),
    };

    const { result, unmount } = renderHook(() => useTelemetry(mockGateway));

    expect(result.current.loading).toBe(true);

    await waitFor(() => expect(result.current.loading).toBe(false));
    expect(result.current.snapshot?.totalCalls).toBe(DEMO_SNAPSHOT.totalCalls);
    expect(result.current.error).toBeNull();

    const updated: TelemetrySnapshot = {
      ...DEMO_SNAPSHOT,
      totalCalls: 40_000,
    };

    act(() => {
      listener?.(updated);
    });

    expect(result.current.snapshot?.totalCalls).toBe(40_000);

    unmount();
    expect(unlisten).toHaveBeenCalledTimes(1);
  });

  it("captures errors cleanly when gateway fails", async () => {
    const failingGateway: TelemetryGateway = {
      fetchSnapshot: vi
        .fn()
        .mockRejectedValue(new Error("conversations directory not found")),
      fetchHotPathReport: vi.fn().mockResolvedValue(DEMO_HOTPATH_REPORT),
      savePricingOverride: vi.fn().mockResolvedValue(DEMO_SNAPSHOT),
      subscribe: vi.fn().mockResolvedValue(() => {}),
    };

    const { result } = renderHook(() => useTelemetry(failingGateway));

    await waitFor(() => expect(result.current.loading).toBe(false));
    expect(result.current.snapshot).toBeNull();
    expect(result.current.error).toBe("conversations directory not found");
  });
});
