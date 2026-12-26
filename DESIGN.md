# GravPulse — Design System (`DESIGN.md`)

## 1. Visual Direction & Persona
**Ambient Precision Instrument.** A borderless, whisper-quiet desktop telemetry instrument inspired by deep-space optical oscilloscopes and fine astronomical dials. Calm and sparse at rest; crisp, tabular, and informative on hover.

- **Never** turn GravPulse into a busy multi-widget SaaS dashboard.
- **One focal point:** the softly pulsing concentric ring canvas.
- **Zero visual noise:** no heavy opaque cards, no loud chrome, no marketing copy.

## 2. Color Tokens
`color-scheme: dark`

| Role | Token | Value | Usage |
| :--- | :--- | :--- | :--- |
| Void Background | `--bg-void` | `#05070c` | Borderless window root canvas |
| Core Glass Surface | `--surface-core` | `rgba(7, 11, 20, 0.75)` + `blur(12px)` | Central pulsing readout sphere |
| Track Surface (Input) | `--track-input` | `#0e1626` | Inactive outer ring track |
| Track Surface (Output) | `--track-output` | `#161226` | Inactive middle ring track |
| Track Surface (Model) | `--track-model` | `#0f172a` | Inactive inner ring track |
| Hairline Border | `--hairline` | `rgba(255, 255, 255, 0.04–0.12)` | Subtle dividers, cardinal ticks, resting pills |
| Active Hairline | `--hairline-active` | `rgba(255, 255, 255, 0.20–0.25)` | Selected filter pill, focused surface |
| Text Primary | `--text-primary` | `#ffffff` | Hero core metric |
| Text Secondary | `--text-secondary` | `#cbd5e1` / `#e2e8f0` | Legend labels, active pills |
| Text Muted | `--text-muted` | `#64748b` / `#94a3b8` | Subtitles, inactive items, units |

### Telemetry Accents & Bloom
- **Outer Ring (Input Tokens):** Cyan linear gradient `#22d3ee` → `#06b6d4`; ghost last-month arc `#155e75` at 40% opacity; Gaussian bloom (`stdDeviation` 5 / 12).
- **Middle Ring (Output + Reasoning Tokens):** Violet linear gradient `#c084fc` → `#8b5cf6`; ghost last-month arc `#581c87` at 45% opacity.
- **Cost & Positive Signal:** Emerald `#34d399`.
- **Warning / Budget Threshold:** Amber `#fbbf24` → Rose `#fb7185`.

### Provider Identity Dots
- **Antigravity:** `#22d3ee` (Cyan)
- **Claude:** `#fb923c` (Warm Coral/Orange)
- **Grok:** `#facc15` (Solar Yellow)
- **Codex:** `#2dd4bf` (Teal)

### Inner Ring Model Palette
- Known families use curated high-contrast hues (`#38bdf8`, `#34d399`, `#818cf8`, `#fbbf24`, `#f97316`, `#fb7185`, `#fb923c`, `#facc15`, `#2dd4bf`, `#60a5fa`, `#a78bfa`).
- Newly released / unlisted model slugs receive a deterministic FNV-1a hashed selection from the same 12-hue palette so they remain distinct without turning flat gray (`#94a3b8` reserved for `other`/`unknown`).

## 3. Typography
- **UI Sans:** `"Geist", ui-sans-serif, system-ui, -apple-system, sans-serif` — legend names, headings, tooltips.
- **Telemetry Mono:** `"Geist Mono", ui-monospace, SFMono-Regular, Menlo, monospace` with **`font-variant-numeric: tabular-nums`** on every token count, call count, percentage, dollar amount, and date label.
- **Micro-label treatment:** `10px–11px`, uppercase, `letter-spacing: 0.14em–0.22em`.
- **Hero metric treatment:** `36px–40px`, light weight (`300`), tight tracking (`-0.02em`), pure white.

## 4. Layout & Spatial Rhythm
- **Canvas:** `viewBox="0 0 560 560"` centered within the borderless viewport.
- **Ring Radii & Stroke Weights:**
  - Outer (Input): `r=230`, stroke `14px` (breathes `10px–20px`), `maxCoverage = 86%`.
  - Middle (Output): `r=182`, stroke `13px` (breathes `9px–18px`), `maxCoverage = 82%`.
  - Inner (Models / Providers): `r=136`, stroke `11px` (breathes `8px–16px`), `gap = 5px`.
  - Core Sphere: `176px × 176px` (`h-44 w-44`).
  - Hairline cardinal ticks at 12, 3, 6, 9 o'clock (`rgba(255,255,255,0.12)`).
- **8px grid** for footer legend, filter pills, and secondary popovers.

## 5. Motion & Interaction
- **Ping-pong concentric wave (`4.2s ease-in-out infinite`):** Core → Inner → Middle → Outer → Middle → Inner → Core.
- **Ambient glow drift (`7s ease-in-out infinite alternate`).**
- **Hover-to-freeze:** Hovering any ring or legend item pauses the wave immediately (`wave-paused`), dims non-focused rings to `25–35%` opacity, and morphs the center core readout cleanly.
- **Micro-transitions:** `150ms–300ms ease-out`.
- **Accessibility:** Honors `@media (prefers-reduced-motion: reduce)`, semantic `role="img"` / `role="status"` / `role="alert"`, visible `:focus-visible` outlines on interactive pills and buttons, `aria-live="polite"` on telemetry updates.

## 6. Roadmap Component Extensions
1. **Month Switcher & Sparkline:** Quiet `< Nov 2026 >` hairline pill + ultra-thin 12-bar monochrome/cyan sparkline tucked along the footer.
2. **Inner Ring Lens Toggle:** Subtle two-stop segmented pill (`Models | Providers`).
3. **Tray Mini-Pulse:** Compact `280px` glass popover anchored to the menu bar showing today's tokens, API-equivalent spend, and subscription multiplier (`4.1× plan value`).
4. **Pricing Editor (`pricing.json`):** Minimal popover triggered from any `est` badge allowing inline entry of Input / Cached / Output rates per 1M tokens.
5. **Project & Efficiency Lens:** Collapsible translucent drawer keeping the concentric rings visible on the left while surfacing repo token shares, cache hit bars, and reasoning ratios.
