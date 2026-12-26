"use client";

import { useCallback, useEffect, useState } from "react";

import type {
  ProviderSlug,
  TelemetrySnapshot,
} from "@/domain/telemetry/types";
import {
  defaultTelemetryGateway,
  type TelemetryGateway,
} from "@/application/telemetry/gateway";

export interface TelemetryState {
  snapshot: TelemetrySnapshot | null;
  loading: boolean;
  error: string | null;
  setSnapshot: (next: TelemetrySnapshot) => void;
}

export function useTelemetry(
  gateway: TelemetryGateway = defaultTelemetryGateway,
  referenceMonth?: string,
  provider: ProviderSlug | null = null
): TelemetryState {
  const [state, setState] = useState<{
    snapshot: TelemetrySnapshot | null;
    loading: boolean;
    error: string | null;
  }>({
    snapshot: null,
    loading: true,
    error: null,
  });

  const setSnapshot = useCallback((next: TelemetrySnapshot) => {
    setState({ snapshot: next, loading: false, error: null });
  }, []);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    gateway
      .fetchSnapshot(referenceMonth, provider)
      .then((snapshot) => {
        if (!active) return;
        setState({ snapshot, loading: false, error: null });
      })
      .catch((err: unknown) => {
        if (!active) return;
        const message =
          err instanceof Error ? err.message : String(err);
        setState({ snapshot: null, loading: false, error: message });
      });

    gateway
      .subscribe((updated) => {
        if (!active) return;
        setState({ snapshot: updated, loading: false, error: null });
      })
      .then((fn) => {
        if (active) {
          unlisten = fn;
        } else {
          fn();
        }
      })
      .catch(() => {
        // Live watcher subscription is best-effort
      });

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [gateway, referenceMonth, provider]);

  return { ...state, setSnapshot };
}
