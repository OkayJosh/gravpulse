# User Story: "Your agent does the job once. Hotpath runs it every day after."

## Vision

AI coding agents are great at figuring out a workflow once—discovering flags, debugging `jq` filters, verifying exit codes, and wiring APIs. Paying an LLM to re-execute that same workflow every morning burns tokens, adds latency, and introduces nondeterminism.

**Hotpath + GravPulse** closes the loop from **agent exploration → deterministic daily execution → measurable token & dollar savings → agent-assisted repair only on drift**:

- **Hotpath (`hotpath-cli`)** captures a working agent session (or repeated cluster), compiles it into a tested `.hotpath/skills/<slug>/` bundle, runs it locally with **0 tokens ($0.00)**, schedules it via OS-native timers (zero daemon), and escalates back to the agent *only* when a run breaks.
- **GravPulse Desktop** surfaces both what you spent and what you automated away—showing graduated jobs, streaks, health status, and cumulative dollars & tokens avoided right inside the **Hot Paths** drawer.

---

## End-to-End User Story

### Act 1 — Day 1: Agent does the job once
A developer asks Claude Code, Antigravity, or Codex:
> *"Check open PRs in this repo, list any with failing GitHub Actions or >48h without review, and post a short summary to Slack."*

The agent spends ~45s, ~38k tokens (~$0.42), and 3 retries before getting the exact command sequence right.

Instead of repeating that prompt tomorrow, the developer locks it in:

```bash
# Compile the working shell steps from the latest agent session into a tested bundle
hotpath capture --last-session --name ci-triage --test

# Schedule locally using OS-native timers (systemd user timer / launchd / cron — zero daemon)
hotpath schedule ci-triage --cron "0 9 * * 1-5"
```

### Act 2 — Days 2–13: Hotpath runs it every day after ($0.00)
Every weekday at 09:00, the OS timer invokes:

```bash
hotpath run ci-triage
```

- Executes `.hotpath/skills/ci-triage/run.sh` directly with **0 LLM tokens** and **$0.00 cost**.
- Records execution status, duration, stderr (if any), avoided tokens, and avoided USD in `~/.hotpath/telemetry.db` (`job_runs` + `graduated_jobs`).
- Updates the consecutive passing streak.

### Act 3 — GravPulse Desktop ROI Feedback Loop
In GravPulse's **Hot Paths** drawer:
- **Running on Hotpath (Graduated)** lists every graduated job with:
  - Status pill (`Healthy` green, `Needs Repair` amber, `Paused` muted)
  - Schedule label (e.g. `Mon–Fri 09:00` or `Manual`)
  - Consecutive passing streak (`12d streak · $0.00`)
  - Cumulative avoided spend & avoided tokens (`$5.04 saved · 458k tok avoided`)
- **Ready to Graduate (Candidates)** continues to show repeated shell clusters and dead-weight MCP tools/skills.

### Act 4 — Day 14: Drift & Escalate-to-Agent Repair
When an upstream CLI or API changes and `hotpath run ci-triage` exits non-zero:
1. Hotpath records the failure (`exit_code`, redacted `stderr_excerpt`), sets the job status to `needs_repair`, and pauses scheduled execution so it does not spam failing alerts.
2. GravPulse flags `ci-triage` as **Needs Repair** with a one-click copy button for `hotpath repair ci-triage`.
3. Running `hotpath repair ci-triage` emits a minimal, secret-redacted repair prompt containing only `run.sh`, `test.sh`, and the failing `stderr` diff—so the agent fixes just the broken line, verifies with `test.sh`, and Day 15+ returns to **$0.00** deterministic runs.

---

## Architecture & Data Contract

### 1. Shared Core (`crates/gravpulse-core`)
- **Entities (`crates/gravpulse-core/src/hotpath/entities.rs`)**:
  - `JobStatus`: `Healthy | NeedsRepair | Paused`
  - `GraduatedJob`: persisted job metadata (`slug`, `bundle_dir`, `schedule_cron`, `schedule_label`, `baseline_cost_usd`, `baseline_tokens`, `status`, `created_at`, `last_run_at`, `last_exit_code`, `last_error_excerpt`)
  - `JobRunRecord`: per-execution telemetry (`slug`, `started_at`, `duration_ms`, `exit_code`, `success`, `avoided_cost_usd`, `avoided_tokens`, `stderr_excerpt`)
  - `GraduatedJobSummary`: aggregated view included in `HotPathReport` (`slug`, `bundle_dir`, `schedule_cron`, `schedule_label`, `status`, `total_runs`, `successful_runs`, `streak_days`, `baseline_cost_usd`, `baseline_tokens`, `total_avoided_cost_usd`, `total_avoided_tokens`, `last_run_at`, `last_exit_code`, `last_error_excerpt`)
  - `HotPathReport` adds:
    - `graduated_jobs: Vec<GraduatedJobSummary>`
    - `total_zero_token_runs: u64`
    - `total_avoided_cost_usd: f64`
    - `total_avoided_tokens: u64`
- **SQLite Store (`crates/gravpulse-core/src/hotpath/store.rs`)**:
  - Adds `graduated_jobs` and `job_runs` tables to `~/.hotpath/telemetry.db` (WAL mode, zero daemon).
  - Provides `upsert_graduated_job`, `record_job_run`, `update_job_schedule`, `set_job_status`, and `load_graduated_job_summaries`.

### 2. CLI Commands (`crates/hotpath-cli`)
- `hotpath capture [--last-session] [--session <id>] [--name <slug>] [--test]`:
  - Extracts successful shell commands from the most recent (or specified) local agent session, redacts secrets, computes baseline session cost & tokens, writes `.hotpath/skills/<slug>/{SKILL.md, run.sh, test.sh, manifest.json}`, and registers the job in `graduated_jobs`.
- `hotpath run <slug> [-- <args...>]`:
  - Runs `.hotpath/skills/<slug>/run.sh` directly with zero LLM tokens, records a `job_runs` entry, increments streak on success, or marks `needs_repair` with redacted stderr on failure.
- `hotpath schedule <slug> --cron "<expr>" [--disable] [--dry-run]`:
  - Installs (or removes) an OS-native schedule (`systemd --user` timer on Linux, `launchd` plist on macOS, or `--dry-run` preview) invoking `hotpath run <slug>`, and updates `graduated_jobs`.
- `hotpath repair <slug> [--resume]`:
  - Prints a focused, secret-redacted repair prompt with `run.sh`, `test.sh`, and the last failing `stderr_excerpt` ready for any agent; with `--resume`, runs `test.sh` and restores job status to `healthy`.
- `hotpath promote <cluster-id>` also registers the promoted bundle in `graduated_jobs` so `hotpath run` works immediately after promotion.

### 3. GravPulse Desktop UI (`src/domain/telemetry/types.ts`, `src/components/concentric/InsightDrawer.tsx`)
- Renders a **Running on Hotpath** section at the top of the **Hot Paths** drawer whenever graduated jobs exist, showing total zero-token runs, total avoided USD/tokens, per-job health pill, schedule, streak, and quick copy for `hotpath run <slug>` or `hotpath repair <slug>`.
