import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { DEMO_SNAPSHOT } from "@/application/telemetry/gateway";
import { currentMonthKey, shiftMonthKey } from "@/domain/telemetry/monthUtils";
import { ConcentricPulseCanvas } from "../ConcentricPulseCanvas";
import { InsightDrawer } from "../InsightDrawer";
import { MonthSwitcher } from "../MonthSwitcher";
import { PulseShareModal } from "../PulseShareModal";

describe("ConcentricPulseCanvas", () => {
  it("renders concentric rings and default center core readout", () => {
    render(<ConcentricPulseCanvas snapshot={DEMO_SNAPSHOT} />);

    expect(screen.getByTestId("ring-input")).toBeInTheDocument();
    expect(screen.getByTestId("ring-output")).toBeInTheDocument();
    expect(screen.getByTestId("ring-models")).toBeInTheDocument();
    expect(screen.getByTestId("core-readout")).toHaveTextContent("4.70B");
    expect(screen.getByTestId("core-readout")).toHaveTextContent("37,622");
  });

  it("reveals subtle detail in the core when hovering input, output, or model rings", () => {
    render(<ConcentricPulseCanvas snapshot={DEMO_SNAPSHOT} />);

    fireEvent.mouseEnter(screen.getByTestId("ring-input"));
    expect(screen.getByTestId("hover-detail-input")).toHaveTextContent("4.18B");
    expect(screen.getByTestId("hover-detail-input")).toHaveTextContent("+727%");

    fireEvent.mouseEnter(screen.getByTestId("ring-output"));
    expect(screen.getByTestId("hover-detail-output")).toHaveTextContent("17.6M");
    expect(screen.getByTestId("hover-detail-output")).toHaveTextContent("+809%");

    fireEvent.mouseEnter(screen.getByTestId("ring-model-gemini-4-neon"));
    expect(screen.getByTestId("hover-detail-model")).toHaveTextContent("Gemini 4 Neon");
    expect(screen.getByTestId("hover-detail-model")).toHaveTextContent("14.9%");
    expect(screen.getByTestId("hover-detail-model")).toHaveTextContent("$270.15");
  });

  it("applies consecutive back-and-forth wave classes and pauses on hover", () => {
    render(<ConcentricPulseCanvas snapshot={DEMO_SNAPSHOT} />);

    const stage = screen.getByTestId("pulse-stage");
    expect(stage).not.toHaveClass("wave-paused");
    expect(screen.getByTestId("core-readout")).toHaveClass("wave-core");
    expect(screen.getByTestId("ring-model-gemini-4-neon")).toHaveClass("wave-inner");
    expect(screen.getByTestId("ring-output-active")).toHaveClass("wave-middle");
    expect(screen.getByTestId("ring-input-active")).toHaveClass("wave-outer");

    fireEvent.mouseEnter(screen.getByTestId("ring-input"));
    expect(stage).toHaveClass("wave-paused");

    fireEvent.mouseLeave(stage);
    expect(stage).not.toHaveClass("wave-paused");
  });

  it("renders provider filter pills and notifies selection changes", () => {
    const onSelectProvider = vi.fn();
    render(
      <ConcentricPulseCanvas
        snapshot={DEMO_SNAPSHOT}
        selectedProvider={null}
        onSelectProvider={onSelectProvider}
      />
    );

    expect(screen.getByTestId("provider-filter")).toBeInTheDocument();
    fireEvent.click(screen.getByTestId("provider-pill-codex"));
    expect(onSelectProvider).toHaveBeenCalledWith("codex");
    fireEvent.click(screen.getByTestId("provider-pill-all"));
    expect(onSelectProvider).toHaveBeenCalledWith(null);
  });

  it("switches inner ring between Models and Providers lenses", () => {
    const onLensChange = vi.fn();
    render(
      <ConcentricPulseCanvas
        snapshot={DEMO_SNAPSHOT}
        lens="providers"
        onLensChange={onLensChange}
        showCompactLegend
      />
    );

    expect(screen.getByTestId("core-readout")).toHaveTextContent("All Tools");
    expect(screen.getByTestId("ring-provider-antigravity")).toBeInTheDocument();
    expect(screen.getByTestId("ring-provider-codex")).toBeInTheDocument();

    fireEvent.mouseEnter(screen.getByTestId("ring-provider-codex"));
    expect(screen.getByTestId("hover-detail-provider")).toHaveTextContent("Codex");
    expect(screen.getByTestId("hover-detail-provider")).toHaveTextContent("3.3%");

    fireEvent.click(screen.getByTestId("lens-btn-models"));
    expect(onLensChange).toHaveBeenCalledWith("models");
  });
});

describe("InsightDrawer", () => {
  it("renders projects, efficiency, and pricing tabs", () => {
    render(<InsightDrawer snapshot={DEMO_SNAPSHOT} />);

    expect(screen.getByTestId("drawer-panel-projects")).toHaveTextContent("gravpulse");
    expect(screen.getByTestId("drawer-panel-projects")).toHaveTextContent("Cache Hit Rate");
    expect(screen.getByTestId("low-cache-notice")).toHaveTextContent("< 40% cache hit");

    fireEvent.click(screen.getByTestId("drawer-tab-efficiency"));
    expect(screen.getByTestId("drawer-panel-efficiency")).toHaveTextContent("Reasoning / Output");
    expect(screen.getByTestId("drawer-panel-efficiency")).toHaveTextContent("38.4%");

    fireEvent.click(screen.getByTestId("drawer-tab-pricing"));
    expect(screen.getByTestId("drawer-panel-pricing")).toHaveTextContent("Active Model Rates");
    expect(screen.getByTestId("drawer-panel-pricing")).toHaveTextContent("Gemini 3.8 Flash");
  });

  it("renders the read-only Hot Paths tab and cluster detail drill-down", async () => {
    render(<InsightDrawer snapshot={DEMO_SNAPSHOT} />);

    fireEvent.click(screen.getByTestId("drawer-tab-hotpaths"));
    await waitFor(() => {
      expect(screen.getByTestId("drawer-panel-hotpaths")).toHaveTextContent("pg-migration-check");
    });
    expect(screen.getByTestId("graduated-jobs-section")).toHaveTextContent("Running on Hotpath");
    expect(screen.getByTestId("graduated-job-ci-triage")).toHaveTextContent("Healthy");
    expect(screen.getByTestId("graduated-job-ci-triage")).toHaveTextContent("Mon–Fri 09:00");
    expect(screen.getByTestId("graduated-job-nightly-schema-audit")).toHaveTextContent("Needs Repair");
    expect(screen.getByTestId("graduated-job-nightly-schema-audit")).toHaveTextContent(
      "hotpath repair nightly-schema-audit"
    );
    expect(screen.getByTestId("drawer-panel-hotpaths")).toHaveTextContent("18 unused tools");
    expect(screen.getByTestId("drawer-panel-hotpaths")).toHaveTextContent("Read-only");

    fireEvent.click(screen.getByText("pg-migration-check"));
    expect(screen.getByTestId("drawer-panel-hotpaths-detail")).toHaveTextContent(
      "hotpath promote cluster-01 --test"
    );
    expect(screen.getByTestId("drawer-panel-hotpaths-detail")).toHaveTextContent(
      "0 secrets · redacted"
    );
  });

  it("shows post-intro rate impact alert and saves inline pricing overrides", async () => {
    const onSavePricing = vi.fn().mockResolvedValue(undefined);
    const onOpenShare = vi.fn();

    render(
      <InsightDrawer
        snapshot={DEMO_SNAPSHOT}
        onOpenShare={onOpenShare}
        onSavePricing={onSavePricing}
      />
    );

    fireEvent.click(screen.getByTestId("open-share-btn"));
    expect(onOpenShare).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByTestId("drawer-tab-pricing"));
    expect(screen.getByTestId("post-intro-alert")).toHaveTextContent(
      "Post-intro rate impact"
    );

    const targetModel = DEMO_SNAPSHOT.modelShares[0];
    fireEvent.click(screen.getByTestId(`pricing-card-${targetModel.slug}`));
    expect(screen.getByTestId("inline-rate-editor")).toBeInTheDocument();

    fireEvent.change(screen.getByTestId("rate-input-in"), {
      target: { value: "2.5" },
    });
    fireEvent.change(screen.getByTestId("rate-input-cached"), {
      target: { value: "0.25" },
    });
    fireEvent.change(screen.getByTestId("rate-input-out"), {
      target: { value: "12" },
    });
    fireEvent.click(screen.getByRole("checkbox"));
    fireEvent.click(screen.getByTestId("rate-save-btn"));

    await waitFor(() => expect(onSavePricing).toHaveBeenCalledTimes(1));
    expect(onSavePricing).toHaveBeenCalledWith({
      pattern: targetModel.slug.split("-").slice(0, -1).join("-"),
      inputPerM: 2.5,
      cachedPerM: 0.25,
      outputPerM: 12,
    });
    await waitFor(() =>
      expect(screen.queryByTestId("inline-rate-editor")).not.toBeInTheDocument()
    );
  });
});

describe("MonthSwitcher", () => {
  it("disables next month at current calendar month and emits shifted months", () => {
    const onChange = vi.fn();
    const now = currentMonthKey();
    const { rerender } = render(
      <MonthSwitcher month={now} onChange={onChange} />
    );

    expect(screen.getByTestId("month-next-btn")).toBeDisabled();
    fireEvent.click(screen.getByTestId("month-prev-btn"));
    expect(onChange).toHaveBeenCalledWith(shiftMonthKey(now, -1));

    rerender(
      <MonthSwitcher month={shiftMonthKey(now, -1)} onChange={onChange} />
    );
    expect(screen.getByTestId("month-next-btn")).not.toBeDisabled();
    fireEvent.click(screen.getByTestId("month-next-btn"));
    expect(onChange).toHaveBeenLastCalledWith(now);
  });
});

describe("PulseShareModal", () => {
  it("renders export SVG and toggles repository anonymization", () => {
    render(
      <PulseShareModal
        open
        onClose={vi.fn()}
        snapshot={DEMO_SNAPSHOT}
        lens="providers"
      />
    );

    const modal = screen.getByTestId("share-modal");
    const preview = screen.getByTestId("share-modal-preview");
    const topRepo = DEMO_SNAPSHOT.projects[0]?.name ?? "";
    expect(modal).toBeInTheDocument();
    expect(preview).toHaveClass("[&>svg]:w-full", "[&>svg]:h-auto");
    expect(modal.innerHTML).toContain("ALL TOOLS");
    expect(modal.innerHTML).not.toContain(`Top repo: ${topRepo}`);

    fireEvent.click(screen.getByRole("checkbox", { name: /anonymize repos/i }));
    expect(modal.innerHTML).toContain(`Top repo: ${topRepo}`);
  });

  it("uses a CSP-safe data URL and shows explicit feedback when PNG export fails", async () => {
    const OriginalImage = globalThis.Image;
    let capturedSrc = "";

    class MockImage {
      onload: (() => void) | null = null;
      onerror: (() => void) | null = null;
      set src(val: string) {
        capturedSrc = val;
        queueMicrotask(() => this.onerror?.());
      }
    }
    vi.stubGlobal("Image", MockImage);

    try {
      render(
        <PulseShareModal
          open
          onClose={vi.fn()}
          snapshot={DEMO_SNAPSHOT}
          lens="providers"
        />
      );

      fireEvent.click(screen.getByTestId("save-png-btn"));
      await waitFor(() =>
        expect(screen.getByTestId("save-png-error")).toHaveTextContent(
          "Could not render card preview to PNG."
        )
      );
      expect(capturedSrc.startsWith("data:image/svg+xml;charset=utf-8,")).toBe(
        true
      );
    } finally {
      vi.stubGlobal("Image", OriginalImage);
    }
  });
});
