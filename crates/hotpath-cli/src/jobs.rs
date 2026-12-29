use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use chrono::Utc;
use gravpulse_core::hotpath::entities::{
    GraduatedJob, HotPathCluster, JobRunRecord, JobStatus, ToolInvocation, ToolKind,
};
use gravpulse_core::hotpath::redactor::redact_secrets;
use gravpulse_core::hotpath::store::{
    get_graduated_job, record_job_run, set_job_status, update_job_schedule, upsert_graduated_job,
};

#[derive(Debug)]
pub struct CaptureOutcome {
    pub slug: String,
    pub bundle_dir: PathBuf,
    pub session_id: String,
    pub provider_label: String,
    pub step_count: usize,
    pub baseline_cost_usd: f64,
    pub baseline_tokens: u64,
    pub syntax_ok: bool,
    pub smoke_ok: bool,
}

#[derive(Debug)]
pub struct RunOutcome {
    pub slug: String,
    pub exit_code: i32,
    pub success: bool,
    pub duration_ms: u64,
    pub avoided_cost_usd: f64,
    pub avoided_tokens: u64,
    pub stdout: String,
    pub stderr_excerpt: Option<String>,
}

#[derive(Debug)]
pub struct ScheduleOutcome {
    pub slug: String,
    #[allow(dead_code)]
    pub cron: String,
    pub label: String,
    pub artifact_paths: Vec<PathBuf>,
    pub preview: String,
    pub dry_run: bool,
}

fn sanitize_slug(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "captured-job".to_string()
    } else {
        trimmed
    }
}

#[cfg(unix)]
fn set_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = fs::metadata(path) {
        let mut perms = meta.permissions();
        perms.set_mode(0o755);
        let _ = fs::set_permissions(path, perms);
    }
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) {}

/// Captures the successful shell commands from the latest (or specified) local agent session
/// into `.hotpath/skills/<slug>/{SKILL.md,run.sh,test.sh,manifest.json}` and registers it
/// as a graduated deterministic job in `telemetry.db`.
pub fn capture_session_to_bundle(
    repo_root: &Path,
    db_path: &Path,
    invocations: &[ToolInvocation],
    session_id_filter: Option<&str>,
    override_name: Option<&str>,
    run_tests: bool,
) -> Result<CaptureOutcome, String> {
    let shell_invocations: Vec<&ToolInvocation> = invocations
        .iter()
        .filter(|inv| inv.tool_kind == ToolKind::Shell && !inv.payload_redacted.trim().is_empty())
        .collect();

    if shell_invocations.is_empty() {
        return Err(
            "No local shell tool invocations found. Run `hotpath init` after an agent session first."
                .to_string(),
        );
    }

    let target_session_id = if let Some(sid) = session_id_filter {
        sid.to_string()
    } else {
        shell_invocations
            .iter()
            .max_by_key(|inv| inv.timestamp)
            .map(|inv| inv.session_id.clone())
            .ok_or_else(|| "Unable to determine latest agent session".to_string())?
    };

    let mut session_steps: Vec<&ToolInvocation> = shell_invocations
        .into_iter()
        .filter(|inv| inv.session_id == target_session_id)
        .collect();

    if session_steps.is_empty() {
        return Err(format!(
            "No shell commands found for session `{target_session_id}`."
        ));
    }

    session_steps.sort_by_key(|inv| inv.timestamp);

    let baseline_cost_usd: f64 = (session_steps
        .iter()
        .map(|s| s.attributed_cost_usd)
        .sum::<f64>()
        * 100.0)
        .round()
        / 100.0;
    let baseline_tokens: u64 = session_steps.iter().map(|s| s.estimated_tokens).sum();
    let provider_label = session_steps
        .first()
        .map(|s| s.provider.display_name().to_string())
        .unwrap_or_else(|| "Agent".to_string());

    // Keep successful commands; if all failed, fall back to the final attempted command.
    let mut commands: Vec<String> = session_steps
        .iter()
        .filter(|s| !s.is_error)
        .map(|s| s.payload_redacted.trim().to_string())
        .collect();
    if commands.is_empty() {
        if let Some(last) = session_steps.last() {
            commands.push(last.payload_redacted.trim().to_string());
        }
    }
    // Deduplicate adjacent identical commands.
    commands.dedup();

    let default_slug = commands
        .first()
        .and_then(|c| c.split_whitespace().next())
        .map(|bin| format!("{bin}-job"))
        .unwrap_or_else(|| "captured-job".to_string());
    let slug = sanitize_slug(override_name.unwrap_or(&default_slug));

    let bundle_dir = repo_root.join(".hotpath").join("skills").join(&slug);
    fs::create_dir_all(&bundle_dir).map_err(|e| format!("create bundle dir: {e}"))?;

    let steps_script = commands
        .iter()
        .enumerate()
        .map(|(idx, cmd)| format!("# Step {}\n{cmd}", idx + 1))
        .collect::<Vec<_>>()
        .join("\n\n");

    let run_sh = format!(
        "#!/usr/bin/env bash\n\
         set -euo pipefail\n\n\
         # Captured by Hotpath from {provider_label} session {target_session_id}\n\
         # Baseline agent cost: ${baseline_cost_usd:.2} ({baseline_tokens} tokens)\n\
         if [[ \"${{1:-}}\" == \"--dry-run\" ]]; then\n\
           echo \"[dry-run] {slug}: ready ({step_count} step(s))\"\n\
           exit 0\n\
         fi\n\n\
         {steps_script}\n",
        step_count = commands.len(),
    );

    let test_sh = format!(
        "#!/usr/bin/env bash\n\
         set -euo pipefail\n\
         DIR=\"$(cd \"$(dirname \"${{BASH_SOURCE[0]}}\")\" && pwd)\"\n\
         bash -n \"$DIR/run.sh\"\n\
         \"$DIR/run.sh\" --dry-run | grep -q \"\\[dry-run\\] {slug}: ready\"\n\
         echo \"smoke test passed: {slug}\"\n"
    );

    let skill_md = format!(
        "---\nname: {slug}\ndescription: Deterministic job captured from {provider_label} session {target_session_id} ({step_count} step(s)).\n---\n\n\
         # {slug}\n\n\
         Captured by `hotpath capture` from **{provider_label}** session `{target_session_id}` (baseline cost: **${baseline_cost_usd:.2}**, **{baseline_tokens}** tokens).\n\n\
         ## Run deterministically (0 tokens)\n\n\
         ```bash\n\
         hotpath run {slug}\n\
         ```\n\n\
         ## Schedule locally\n\n\
         ```bash\n\
         hotpath schedule {slug} --cron \"0 9 * * 1-5\"\n\
         ```\n",
        step_count = commands.len(),
    );

    let manifest = serde_json::json!({
        "version": "1.0.0",
        "slug": slug,
        "source": "session_capture",
        "session_id": target_session_id,
        "provider": provider_label,
        "step_count": commands.len(),
        "baseline_cost_usd": baseline_cost_usd,
        "baseline_tokens": baseline_tokens,
    });

    let skill_path = bundle_dir.join("SKILL.md");
    let run_path = bundle_dir.join("run.sh");
    let test_path = bundle_dir.join("test.sh");
    let manifest_path = bundle_dir.join("manifest.json");

    fs::write(&skill_path, skill_md).map_err(|e| format!("write SKILL.md: {e}"))?;
    fs::write(&run_path, run_sh).map_err(|e| format!("write run.sh: {e}"))?;
    fs::write(&test_path, test_sh).map_err(|e| format!("write test.sh: {e}"))?;
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).unwrap_or_default(),
    )
    .map_err(|e| format!("write manifest.json: {e}"))?;

    set_executable(&run_path);
    set_executable(&test_path);

    let mut syntax_ok = true;
    let mut smoke_ok = true;
    if run_tests {
        syntax_ok = Command::new("bash")
            .arg("-n")
            .arg(&run_path)
            .status()
            .is_ok_and(|s| s.success());
        smoke_ok = Command::new("bash")
            .arg(&test_path)
            .status()
            .is_ok_and(|s| s.success());
    }

    let job = GraduatedJob {
        slug: slug.clone(),
        bundle_dir: bundle_dir.to_string_lossy().to_string(),
        schedule_cron: None,
        schedule_label: None,
        baseline_cost_usd,
        baseline_tokens,
        status: JobStatus::Healthy,
        created_at: Utc::now(),
        last_run_at: None,
        last_exit_code: None,
        last_error_excerpt: None,
    };
    upsert_graduated_job(db_path, &job)?;

    Ok(CaptureOutcome {
        slug,
        bundle_dir,
        session_id: target_session_id,
        provider_label,
        step_count: commands.len(),
        baseline_cost_usd,
        baseline_tokens,
        syntax_ok,
        smoke_ok,
    })
}

/// Registers a promoted HotPathCluster bundle in `graduated_jobs` so `hotpath run` and
/// `hotpath schedule` work immediately after `hotpath promote`.
pub fn register_promoted_cluster_job(
    db_path: &Path,
    slug: &str,
    bundle_dir: &Path,
    cluster: &HotPathCluster,
) -> Result<(), String> {
    let per_run_cost = if cluster.invocations > 0 {
        ((cluster.attributed_cost_usd / cluster.invocations as f64) * 100.0).round() / 100.0
    } else {
        cluster.attributed_cost_usd
    };
    // Approximate per-run tokens if not tracked per cluster (~$3/1M blended input+output).
    let per_run_tokens = ((per_run_cost / 3.0) * 1_000_000.0).round().max(0.0) as u64;

    let job = GraduatedJob {
        slug: slug.to_string(),
        bundle_dir: bundle_dir.to_string_lossy().to_string(),
        schedule_cron: None,
        schedule_label: None,
        baseline_cost_usd: per_run_cost,
        baseline_tokens: per_run_tokens,
        status: JobStatus::Healthy,
        created_at: Utc::now(),
        last_run_at: None,
        last_exit_code: None,
        last_error_excerpt: None,
    };
    upsert_graduated_job(db_path, &job)
}

fn resolve_job_for_run(
    db_path: &Path,
    repo_root: &Path,
    slug: &str,
) -> Result<GraduatedJob, String> {
    if let Some(job) = get_graduated_job(db_path, slug)? {
        return Ok(job);
    }

    let local_bundle = repo_root.join(".hotpath").join("skills").join(slug);
    let run_sh = local_bundle.join("run.sh");
    if !run_sh.is_file() {
        return Err(format!(
            "Job `{slug}` not found in telemetry.db or {}. Run `hotpath capture` or `hotpath promote` first.",
            local_bundle.display()
        ));
    }

    let mut baseline_cost_usd = 0.0;
    let mut baseline_tokens = 0u64;
    if let Ok(raw) = fs::read_to_string(local_bundle.join("manifest.json")) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            baseline_cost_usd = v
                .get("baseline_cost_usd")
                .and_then(|x| x.as_f64())
                .or_else(|| {
                    let total = v.get("attributed_cost_usd")?.as_f64()?;
                    let runs = v.get("invocations")?.as_f64()?.max(1.0);
                    Some(((total / runs) * 100.0).round() / 100.0)
                })
                .unwrap_or(0.0);
            baseline_tokens = v
                .get("baseline_tokens")
                .and_then(|x| x.as_u64())
                .unwrap_or(0);
        }
    }

    let job = GraduatedJob {
        slug: slug.to_string(),
        bundle_dir: local_bundle.to_string_lossy().to_string(),
        schedule_cron: None,
        schedule_label: None,
        baseline_cost_usd,
        baseline_tokens,
        status: JobStatus::Healthy,
        created_at: Utc::now(),
        last_run_at: None,
        last_exit_code: None,
        last_error_excerpt: None,
    };
    upsert_graduated_job(db_path, &job)?;
    Ok(job)
}

/// Executes a graduated job's `run.sh` with 0 LLM tokens, logs the execution to SQLite,
/// and marks the job `needs_repair` with a secret-redacted stderr excerpt on failure.
pub fn run_graduated_job(
    db_path: &Path,
    repo_root: &Path,
    slug: &str,
    extra_args: &[String],
) -> Result<RunOutcome, String> {
    let job = resolve_job_for_run(db_path, repo_root, slug)?;
    let run_path = PathBuf::from(&job.bundle_dir).join("run.sh");
    if !run_path.is_file() {
        return Err(format!("Missing script at {}", run_path.display()));
    }

    let started_at = Utc::now();
    let timer = Instant::now();
    let output = Command::new("bash")
        .arg(&run_path)
        .args(extra_args)
        .output()
        .map_err(|e| format!("failed to execute {}: {e}", run_path.display()))?;
    let duration_ms = timer.elapsed().as_millis() as u64;

    let exit_code = output.status.code().unwrap_or(-1);
    let success = output.status.success();
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr_raw = String::from_utf8_lossy(&output.stderr).trim().to_string();

    let stderr_excerpt = if stderr_raw.is_empty() {
        None
    } else {
        let redacted = redact_secrets(&stderr_raw).text;
        let truncated: String = redacted.chars().take(600).collect();
        Some(truncated)
    };

    let avoided_cost_usd = if success { job.baseline_cost_usd } else { 0.0 };
    let avoided_tokens = if success { job.baseline_tokens } else { 0 };

    record_job_run(
        db_path,
        &JobRunRecord {
            slug: job.slug.clone(),
            started_at,
            duration_ms,
            exit_code,
            success,
            avoided_cost_usd,
            avoided_tokens,
            stderr_excerpt: stderr_excerpt.clone(),
        },
    )?;

    Ok(RunOutcome {
        slug: job.slug,
        exit_code,
        success,
        duration_ms,
        avoided_cost_usd,
        avoided_tokens,
        stdout,
        stderr_excerpt,
    })
}

/// Converts a standard 5-field cron expression (`min hour dom mon dow`) into a human-readable
/// label and a systemd `OnCalendar` string.
pub fn describe_cron(cron: &str) -> Result<(String, String), String> {
    let fields: Vec<&str> = cron.split_whitespace().collect();
    if fields.len() != 5 {
        return Err(format!(
            "Invalid cron expression `{cron}`: expected 5 fields (min hour dom mon dow), e.g. \"0 9 * * 1-5\""
        ));
    }
    let (min, hour, dom, mon, dow) = (fields[0], fields[1], fields[2], fields[3], fields[4]);

    let time_label = match (hour.parse::<u32>(), min.parse::<u32>()) {
        (Ok(h), Ok(m)) if h < 24 && m < 60 => format!("{h:02}:{m:02}"),
        _ => format!("{hour}:{min}"),
    };

    let (day_label, systemd_dow) = match dow {
        "1-5" | "MON-FRI" => ("Mon–Fri".to_string(), "Mon..Fri ".to_string()),
        "*" if dom == "*" && mon == "*" => ("Daily".to_string(), String::new()),
        "0" | "7" | "SUN" => ("Sun".to_string(), "Sun ".to_string()),
        "1" | "MON" => ("Mon".to_string(), "Mon ".to_string()),
        other => (format!("cron({other})"), String::new()),
    };

    let label = format!("{day_label} {time_label}");
    let systemd_time = match (hour.parse::<u32>(), min.parse::<u32>()) {
        (Ok(h), Ok(m)) if h < 24 && m < 60 => format!("{h:02}:{m:02}:00"),
        _ => format!("{hour}:{min}:00"),
    };
    let on_calendar = format!("{systemd_dow}*-{mon}-{dom} {systemd_time}");

    Ok((label, on_calendar))
}

/// Installs (or previews with `dry_run`) an OS-native user schedule for a graduated job
/// without requiring any background daemon.
pub fn schedule_graduated_job(
    db_path: &Path,
    repo_root: &Path,
    slug: &str,
    cron: &str,
    dry_run: bool,
) -> Result<ScheduleOutcome, String> {
    let job = resolve_job_for_run(db_path, repo_root, slug)?;
    let (label, on_calendar) = describe_cron(cron)?;
    let hotpath_bin = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "hotpath".to_string());

    let unit_base = format!("hotpath-{}", job.slug);
    let service_body = format!(
        "[Unit]\n\
         Description=Hotpath deterministic job ({slug})\n\n\
         [Service]\n\
         Type=oneshot\n\
         WorkingDirectory={cwd}\n\
         ExecStart={hotpath_bin} run {slug}\n",
        slug = job.slug,
        cwd = repo_root.display(),
    );
    let timer_body = format!(
        "[Unit]\n\
         Description=Schedule for Hotpath job ({slug}) [{label}]\n\n\
         [Timer]\n\
         OnCalendar={on_calendar}\n\
         Persistent=true\n\n\
         [Install]\n\
         WantedBy=timers.target\n",
        slug = job.slug,
    );

    let preview = format!(
        "# {unit_base}.service\n{service_body}\n# {unit_base}.timer\n{timer_body}"
    );

    let mut artifact_paths = Vec::new();
    if !dry_run {
        let systemd_dir = dirs::config_dir()
            .ok_or_else(|| "Unable to resolve user config directory".to_string())?
            .join("systemd")
            .join("user");
        fs::create_dir_all(&systemd_dir)
            .map_err(|e| format!("create systemd user dir: {e}"))?;
        let service_path = systemd_dir.join(format!("{unit_base}.service"));
        let timer_path = systemd_dir.join(format!("{unit_base}.timer"));
        fs::write(&service_path, &service_body)
            .map_err(|e| format!("write {}: {e}", service_path.display()))?;
        fs::write(&timer_path, &timer_body)
            .map_err(|e| format!("write {}: {e}", timer_path.display()))?;
        artifact_paths.push(service_path);
        artifact_paths.push(timer_path);

        // Best-effort enable via systemd user daemon if available.
        let _ = Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .output();
        let _ = Command::new("systemctl")
            .args(["--user", "enable", "--now", &format!("{unit_base}.timer")])
            .output();

        update_job_schedule(db_path, &job.slug, Some(cron), Some(&label))?;
    }

    Ok(ScheduleOutcome {
        slug: job.slug,
        cron: cron.to_string(),
        label,
        artifact_paths,
        preview,
        dry_run,
    })
}

/// Disables and removes the local schedule for a graduated job.
pub fn disable_job_schedule(db_path: &Path, slug: &str) -> Result<(), String> {
    let unit_base = format!("hotpath-{slug}");
    let _ = Command::new("systemctl")
        .args(["--user", "disable", "--now", &format!("{unit_base}.timer")])
        .output();

    if let Some(cfg) = dirs::config_dir() {
        let dir = cfg.join("systemd").join("user");
        let _ = fs::remove_file(dir.join(format!("{unit_base}.timer")));
        let _ = fs::remove_file(dir.join(format!("{unit_base}.service")));
    }

    update_job_schedule(db_path, slug, None, None)?;
    set_job_status(db_path, slug, JobStatus::Paused)
}

/// Builds a minimal, secret-redacted repair prompt for an agent when a graduated job fails.
pub fn build_repair_prompt(db_path: &Path, slug: &str) -> Result<String, String> {
    let job = get_graduated_job(db_path, slug)?
        .ok_or_else(|| format!("Graduated job `{slug}` not found in telemetry.db."))?;
    let bundle_dir = PathBuf::from(&job.bundle_dir);
    let run_sh = fs::read_to_string(bundle_dir.join("run.sh"))
        .unwrap_or_else(|_| "# (run.sh not found)".to_string());
    let test_sh = fs::read_to_string(bundle_dir.join("test.sh"))
        .unwrap_or_else(|_| "# (test.sh not found)".to_string());
    let error_excerpt = job
        .last_error_excerpt
        .unwrap_or_else(|| "(no captured stderr excerpt)".to_string());

    Ok(format!(
        "Hotpath job `{slug}` failed (exit code: {code}) and needs a targeted fix.\n\
         Patch ONLY `{run_path}` so `{test_path}` and `hotpath run {slug}` pass again.\n\n\
         ### Last Error (redacted)\n\
         ```\n{error_excerpt}\n```\n\n\
         ### Current `run.sh`\n\
         ```bash\n{run_sh}\n```\n\n\
         ### Current `test.sh`\n\
         ```bash\n{test_sh}\n```\n\n\
         After patching, verify and resume with:\n\
         `hotpath repair {slug} --resume`\n",
        slug = job.slug,
        code = job
            .last_exit_code
            .map(|c| c.to_string())
            .unwrap_or_else(|| "unknown".to_string()),
        run_path = bundle_dir.join("run.sh").display(),
        test_path = bundle_dir.join("test.sh").display(),
    ))
}

/// Verifies a repaired job's `test.sh` and restores its status to `healthy`.
pub fn resume_repaired_job(db_path: &Path, slug: &str) -> Result<(), String> {
    let job = get_graduated_job(db_path, slug)?
        .ok_or_else(|| format!("Graduated job `{slug}` not found in telemetry.db."))?;
    let test_path = PathBuf::from(&job.bundle_dir).join("test.sh");
    if test_path.is_file() {
        let status = Command::new("bash")
            .arg(&test_path)
            .status()
            .map_err(|e| format!("failed to run {}: {e}", test_path.display()))?;
        if !status.success() {
            return Err(format!(
                "Smoke test failed ({}). Fix the script before resuming.",
                test_path.display()
            ));
        }
    }
    set_job_status(db_path, slug, JobStatus::Healthy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gravpulse_core::domain::value_objects::Provider;
    use gravpulse_core::hotpath::store::load_graduated_job_summaries;
    use tempfile::TempDir;

    #[cfg(unix)]
    #[test]
    fn capture_run_fail_and_repair_end_to_end() {
        let tmp = TempDir::new().unwrap();
        let db_path = tmp.path().join("telemetry.db");

        let invocations = vec![
            ToolInvocation {
                provider: Provider::Claude,
                session_id: "sess-ci-01".to_string(),
                project: Some("gravpulse".to_string()),
                timestamp: Some(Utc::now()),
                tool_kind: ToolKind::Shell,
                tool_name: "Bash".to_string(),
                payload_redacted: "echo 'all PRs green'".to_string(),
                is_error: false,
                attributed_cost_usd: 0.42,
                estimated_tokens: 38_200,
            },
        ];

        // Day 1: Capture
        let cap = capture_session_to_bundle(
            tmp.path(),
            &db_path,
            &invocations,
            None,
            Some("ci-triage"),
            true,
        )
        .unwrap();
        assert_eq!(cap.slug, "ci-triage");
        assert!(cap.syntax_ok);
        assert!(cap.smoke_ok);
        assert!((cap.baseline_cost_usd - 0.42).abs() < 0.001);

        // Day 2: Zero-token run
        let run1 = run_graduated_job(&db_path, tmp.path(), "ci-triage", &[]).unwrap();
        assert!(run1.success);
        assert!(run1.stdout.contains("all PRs green"));
        assert!((run1.avoided_cost_usd - 0.42).abs() < 0.001);
        assert_eq!(run1.avoided_tokens, 38_200);

        // Day 14: Inject drift failure into run.sh
        let run_sh_path = cap.bundle_dir.join("run.sh");
        fs::write(
            &run_sh_path,
            "#!/usr/bin/env bash\necho 'jq: error on sk-ant-secret1234567890' >&2\nexit 5\n",
        )
        .unwrap();

        let run_fail = run_graduated_job(&db_path, tmp.path(), "ci-triage", &[]).unwrap();
        assert!(!run_fail.success);
        assert_eq!(run_fail.exit_code, 5);
        assert_eq!(run_fail.avoided_cost_usd, 0.0);
        let err_text = run_fail.stderr_excerpt.unwrap();
        assert!(err_text.contains("[REDACTED_ANTHROPIC_KEY]"));
        assert!(!err_text.contains("sk-ant-secret"));

        // Repair prompt contains redacted stderr & script
        let prompt = build_repair_prompt(&db_path, "ci-triage").unwrap();
        assert!(prompt.contains("exit code: 5"));
        assert!(prompt.contains("[REDACTED_ANTHROPIC_KEY]"));

        // Patch run.sh back and resume
        fs::write(
            &run_sh_path,
            "#!/usr/bin/env bash\nif [[ \"${1:-}\" == \"--dry-run\" ]]; then echo \"[dry-run] ci-triage: ready (1 step(s))\"; exit 0; fi\necho 'fixed'\n",
        )
        .unwrap();
        resume_repaired_job(&db_path, "ci-triage").unwrap();

        let summaries = load_graduated_job_summaries(&db_path).unwrap();
        assert_eq!(summaries[0].status, JobStatus::Healthy);
        assert_eq!(summaries[0].total_runs, 2);
        assert_eq!(summaries[0].successful_runs, 1);
    }

    #[test]
    fn describes_weekday_and_daily_cron_expressions() {
        let (label, cal) = describe_cron("0 9 * * 1-5").unwrap();
        assert_eq!(label, "Mon–Fri 09:00");
        assert_eq!(cal, "Mon..Fri *-*-* 09:00:00");

        let (daily_label, daily_cal) = describe_cron("30 7 * * *").unwrap();
        assert_eq!(daily_label, "Daily 07:30");
        assert_eq!(daily_cal, "*-*-* 07:30:00");

        assert!(describe_cron("bad cron").is_err());
    }
}
