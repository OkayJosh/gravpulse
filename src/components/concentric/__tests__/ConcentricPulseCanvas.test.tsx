import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { DEMO_SNAPSHOT } from "@/application/telemetry/gateway";
import { ConcentricPulseCanvas } from "../ConcentricPulseCanvas";
import { InsightDrawer } from "../InsightDrawer";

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
});
