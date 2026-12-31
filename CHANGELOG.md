# Changelog

All notable changes to **Hotpath CLI** and **GravPulse** are documented in this file.

## [0.3.2] — 2026-12-31

### Added
- **Shareable Audit Card Image Export (`hotpath report --card --out <path>`)**:
  - Exports a 1200×675 (16:9) dark-theme audit card directly to `.svg` (zero external dependencies) or `.png` (auto-detecting `rsvg-convert`, `resvg`, ImageMagick `magick`/`convert`, `inkscape`, or headless Chrome/Chromium).
  - Passing `--out <path>` automatically implies `--card` and includes XML escaping for repo names and cluster slugs.
- **POSIX One-Line Installer (`https://hotpath.etentlabs.com/install.sh`)**:
  - Downloads the matching platform binary from `OkayJosh/hotpath-releases/releases/latest` into `~/.local/bin/hotpath` with zero Node/npm dependency.

### Fixed
- **Audit Card Terminal Border Alignment (`hotpath report --card`)**:
  - Replaced hardcoded padding with ANSI-aware dynamic width calculation (`card_row`) so right-hand box borders align cleanly across arbitrary token/cost widths.
- **CLI Flag & Copy Alignment**:
  - Explicitly accepted `--last-session` on `hotpath capture`, updated the `--help` tagline to lead with cutting AI coding bills, and clarified Antigravity lazy-MCP schema note in `hotpath prune --dry-run`.

## [0.3.1] — 2026-12-31

### Added
- **Session Distillation & Interactive Capture (`hotpath capture --distill` / `--interactive`)**:
  - `--distill` strips exploratory read-only chatter (`ls`, `pwd`, `cat`, `git status`, etc.), keeps the final refined command when an agent iterates on a command, and auto-extracts common CLI flags (`--window-hours`, `--days`, `--limit`, `--since`, `--env`) into `manifest.json` parameters.
  - `--interactive` prints candidate steps with safety tags and lets you select exact step numbers or ranges before generating `run.sh`.
- **Non-Idempotent / Destructive Command Guard**:
  - `hotpath capture` automatically detects and comments out mutating commands (`git push`, `git tag`, `git reset --hard`, `rm -rf`, `deploy`, `DROP TABLE`, `kubectl delete`, `terraform destroy`, cloud deletes) with a `[HOTPATH GUARD]` warning header so captured sessions cannot accidentally re-run destructively.
- **Global Job Inspection (`hotpath list`, `hotpath show <slug>`, `hotpath logs <slug>`)**:
  - Inspect any graduated job's bundle path, schedule, parameters, streak, avoided spend, and recent redacted stdout/stderr run logs from **any** working directory.
  - Persists redacted `stdout_excerpt` in `job_runs` with automatic SQLite migration for existing `~/.hotpath/telemetry.db` files.
- **Native Push Notifications (`notify` in `~/.hotpath/config.json`)**:
  - Supports desktop notifications (`notify-send` on Linux, `osascript` on macOS), Slack/Discord `webhook_url`, and custom `alert_exit_codes`, triggered automatically on failure/drift (never on `--dry-run`).
- **First-Class Job Parameters, `.env`, & OS Keychain Binding**:
  - Declare `parameters`, `env_file`, and `secrets` in `manifest.json` and pass overrides directly via `hotpath run <slug> --window-hours 12`.
  - Secrets resolve from process environment first, then the OS credential vault (`secret-tool` on Linux / `security` on macOS) so graduated runbooks stay portable across teammates without leaking credentials into Git.
- **Screenshot-Ready Audit Card (`hotpath report --card`)**:
  - Emits a compact, bordered terminal card summarizing dead MCP/skill prompt tax, top 3 repeated agent loops, 0-token job savings, and pre-write secret redaction count.

### Fixed
- **Antigravity Capture Unescaping & Multiline Bash Preservation**:
  - Properly decodes JSON-encoded `CommandLine` payloads from Antigravity `transcript.jsonl` files and preserves newlines/indentation in `redact_secrets()` so multi-line bash scripts pass `bash -n` out of the box.
  - Automatically invalidates stale `scanned_files` cache entries on upgrade so existing `~/.hotpath/telemetry.db` caches heal immediately.
- **Bulletproof `--dry-run` ROI Accounting**:
  - Made `hotpath run --dry-run <slug>` a first-class flag (and also detects `hotpath run <slug> -- --dry-run`) so dry runs **never** write to `job_runs`, increment streaks, log avoided spend/tokens, or fire failure alerts.
- **Exact MCP Tool Schema Token Sizing & Eager vs. Lazy Distinction (`hotpath prune`)**:
  - Measures actual local MCP tool schema JSON sizes from disk where available instead of falling back to a flat `1200 tok` estimate (clearly marking estimates with `~`).
  - Normalizes MCP server name aliases (`github` ↔ `github-mcp-server`, `mcp_atlassian` ↔ `atlassian-mcp-server`, hyphen/underscore variants) so invoked servers are accurately counted.
  - Distinguishes already-deferred (`defer_loading: true`) MCPs as `deferred` and excludes them from reclaimable eager token savings.

## [0.3.0] — 2026-12-30

- Unified GravPulse Desktop + Hotpath CLI monorepo versioning.
- Added `hotpath capture`, `hotpath run`, `hotpath schedule`, and `hotpath repair` zero-token daily workflow.
- Added Hotpath landing page and story demo.

## [0.2.0] — 2026-12-29

- Initial public Hotpath CLI release (`init`, `report`, `promote`, `sync`, `prune`, `wrap`, `archive`, `use`, `unuse`, `library`, `profile`).
