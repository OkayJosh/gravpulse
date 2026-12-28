# GravPulse

A minimalist, borderless **Tauri v2** desktop application built with **Rust** and **Next.js** that visualizes your local AI token telemetry (**Antigravity**, **Claude Code**, **Grok Build**, and **Codex CLI**) as softly pulsing concentric rings.

- **Outer Ring (Cyan):** Input tokens — This Month vs. Last Month ghost arc
- **Middle Ring (Violet):** Output tokens (including thinking/reasoning tokens) — This Month vs. Last Month ghost arc
- **Inner Ring (Multi-tone):** Token share by model vs. total API calls
- **Pulsing Core:** Total token volume & unique API call count at rest; whisper-quiet detail readout on hover (exact token counts, cache hit %, call share, and standard API cost)
- **Provider Filter:** Switch seamlessly between **All**, **Antigravity**, **Claude**, **Grok**, and **Codex**
- **Automatic New Model Tracking:** Unrecognized / newly released model IDs are automatically normalized, given a human-readable label and deterministic ring color, and priced via smart tier fallbacks or optional local overrides
- **100% Local & Read-Only:** Zero network calls. Live-refreshes via recursive filesystem watcher across all installed providers:
  - **Antigravity:** `~/.gemini/antigravity/conversations/*.db` (SQLite read-only, deduplicated by server request ID)
  - **Claude Code:** `~/.claude/projects/**/*.jsonl` (deduplicated streaming `message.id` rows, skips `<synthetic>`)
  - **Grok Build:** `~/.grok/logs/unified.jsonl` + `~/.grok/sessions/**/summary.json` / `events.jsonl`
  - **Codex CLI:** `~/.codex/sessions/**/*.jsonl` (incremental `total_token_usage` deltas, skips repeated snapshots)

---

## Architecture (Domain-Driven Design)

```text
src-tauri/src/
├── domain/          # Pure Rust business logic (zero I/O, zero Tauri/SQLite)
│   ├── value_objects.rs   # TokenCount, RequestId, ModelId, ModelFamily, MonthKey, UsdAmount
│   ├── entities.rs        # ApiCallRecord, MonthlyComparison, ModelShare, TelemetrySnapshot
│   ├── aggregator.rs      # Deduplication, month-over-month deltas, model shares + proptest
│   ├── pricing.rs         # Standard & post-intro API pricing calculator
│   └── repository.rs      # ConversationRepository port trait
├── application/     # Use cases & IPC DTOs (GetTelemetrySnapshotUseCase)
├── infrastructure/  # Concrete adapters (protobuf_decoder, sqlite_repository, fs_watcher)
└── presentation/    # Thin Tauri v2 IPC commands & app wiring

src/                 # Next.js App Router (static export)
├── domain/telemetry/      # Pure SVG ring geometry & compact formatters
├── application/telemetry/ # TelemetryGateway (Tauri IPC + browser fallback) & useTelemetry hook
└── components/concentric/ # ConcentricPulseCanvas, MinimalLegend, borderless WindowChrome
```

---

## Installation

**Download the latest installer for your OS:**
👉 **[https://github.com/OkayJosh/gravpulse-releases/releases/latest](https://github.com/OkayJosh/gravpulse-releases/releases/latest)**

Pre-built installers for Fedora, Ubuntu/Debian, Linux AppImage, macOS (Apple Silicon & Intel), and Windows are built automatically by [GitHub Actions Releases](.github/workflows/release.yml):

### Fedora / RHEL (`.rpm`)
```bash
sudo dnf install ./GravPulse-0.1.0-1.x86_64.rpm
```

### Ubuntu / Debian (`.deb`)
```bash
sudo apt install ./GravPulse_0.1.0_amd64.deb
```

### Any Linux (`.AppImage`)
```bash
chmod +x GravPulse_0.1.0_amd64.AppImage
./GravPulse_0.1.0_amd64.AppImage
```

### macOS (`.dmg` — Apple Silicon & Intel)
1. Download the `.dmg` for your architecture (`aarch64` for Apple Silicon or `x64` for Intel).
2. Open the `.dmg` and drag **GravPulse** into `/Applications`.
3. *(If unsigned)* Right-click **GravPulse** → **Open** on first launch.

### Windows (`.msi` or `.exe`)
1. Download either `GravPulse_0.1.0_x64-setup.exe` (NSIS) or `GravPulse_0.1.0_x64_en-US.msi`.
2. Run the installer — **GravPulse** will appear in your Start Menu.

---

## Getting Started (Build from Source)

### Prerequisites
- **Node.js** 20+ and **npm**
- **Rust** 1.90+ (`rustup`)
- **Tauri v2 system dependencies** (see [Tauri v2 Prerequisites](https://v2.tauri.app/start/prerequisites/))

### Install & Run

```bash
npm install

# Run the native borderless Tauri v2 desktop app (with Next.js hot reload)
npm run tauri:dev

# Or preview the UI standalone in your browser (uses built-in demo snapshot)
npm run dev
```

### Custom Directories & Pricing Overrides

All provider directories are optional — any missing folder is skipped quietly. Override paths via environment variables:

```bash
ANTIGRAVITY_CONVERSATIONS_DIR=/path/to/conversations
CLAUDE_PROJECTS_DIR=/path/to/claude/projects   # or CLAUDE_CONFIG_DIR
GROK_HOME=/path/to/.grok
CODEX_SESSIONS_DIR=/path/to/codex/sessions     # or CODEX_HOME
GRAVPULSE_PRICING_FILE=/path/to/pricing.json
```

To set exact API rates for brand-new models (or override built-in rates) without rebuilding, create `~/.config/gravpulse/pricing.json`:

```json
{
  "gpt-6-codex": { "inputPerM": 3.0, "cachedPerM": 0.3, "outputPerM": 15.0 },
  "claude-sonnet-6": { "inputPerM": 2.5, "cachedPerM": 0.125, "outputPerM": 12.5 }
}
```

Keys match exact normalized slugs first, then longest substring prefix. Changes hot-reload automatically.

---

## Testing & Verification

```bash
# Frontend unit, geometry, hook & React component tests (Vitest)
npm test

# TypeScript typecheck + Next.js static export
npm run lint
npm run build

# Rust domain unit tests, proptest invariants & SQLite WAL integration tests
cd src-tauri && cargo test

# Build release desktop bundle
npm run tauri:build
```

---

## Cutting a New Release

Use the built-in version bump script to update `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json` in one step:

```bash
# Supports patch, minor, major, or an explicit semver (e.g. 0.2.0)
npm run release:bump -- patch

git add package.json src-tauri/Cargo.toml src-tauri/tauri.conf.json
git commit -m "chore(release): bump version to v0.1.1"
git tag v0.1.1
git push origin main --tags
```

Pushing a `v*` tag triggers [`.github/workflows/release.yml`](.github/workflows/release.yml), which builds all platform installers and uploads them to a draft GitHub Release. Publish it with:

```bash
gh release edit v0.1.1 --draft=false
```

---

## License

[MIT](./LICENSE)
