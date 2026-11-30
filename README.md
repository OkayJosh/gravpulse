# GravPulse

A minimalist, borderless **Tauri v2** desktop application built with **Rust** and **Next.js** that visualizes your local Antigravity AI token telemetry as softly pulsing concentric rings.

- **Outer Ring (Cyan):** Input tokens — This Month vs. Last Month ghost arc
- **Middle Ring (Violet):** Output tokens (including thinking tokens) — This Month vs. Last Month ghost arc
- **Inner Ring (Multi-tone):** Token share by model vs. total API calls
- **Pulsing Core:** Total token volume & unique API call count at rest; whisper-quiet detail readout on hover (exact token counts, cache hit %, call share, and standard API cost)
- **100% Local & Read-Only:** Reads `~/.gemini/antigravity/conversations/*.db` in SQLite read-only mode, deduplicates forked conversations by server request ID, and refreshes live via filesystem watcher. Zero network calls.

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
👉 **[https://github.com/OkayJosh/gravpulse/releases/latest](https://github.com/OkayJosh/gravpulse/releases/latest)**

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

### Custom Conversations Directory

By default, the Rust backend reads `~/.gemini/antigravity/conversations`. You can override this with an environment variable:

```bash
ANTIGRAVITY_CONVERSATIONS_DIR=/path/to/conversations npm run tauri:dev
```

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
