use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use chrono::Utc;
use gravpulse_core::hotpath::entities::{
    GraduatedJob, HotPathCluster, JobRunRecord, JobStatus, ToolInvocation, ToolKind,
};
use gravpulse_core::hotpath::extractor::unescape_harness_payload;
use gravpulse_core::hotpath::manifest_scanner::default_hotpath_dir;
use gravpulse_core::hotpath::redactor::redact_secrets;
use gravpulse_core::hotpath::store::{
    get_graduated_job, record_job_run, set_job_status, update_job_schedule, upsert_graduated_job,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default)]
pub struct CaptureOptions<'a> {
    pub session_id_filter: Option<&'a str>,
    pub override_name: Option<&'a str>,
    pub run_tests: bool,
    pub distill: bool,
    pub interactive: bool,
}

#[derive(Debug)]
pub struct CaptureOutcome {
    pub slug: String,
    pub bundle_dir: PathBuf,
    pub session_id: String,
    pub provider_label: String,
    pub raw_step_count: usize,
    pub step_count: usize,
    pub guarded_count: usize,
    pub distilled: bool,
    pub baseline_cost_usd: f64,
    pub baseline_tokens: u64,
    pub syntax_ok: bool,
    pub smoke_ok: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JobParamSpec {
    pub name: String,
    #[serde(default)]
    pub env: Option<String>,
    #[serde(default)]
    pub default: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub required: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JobSecretSpec {
    pub env: String,
    pub keychain_service: String,
    pub keychain_account: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JobManifest {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub step_count: Option<usize>,
    #[serde(default)]
    pub baseline_cost_usd: Option<f64>,
    #[serde(default)]
    pub baseline_tokens: Option<u64>,
    #[serde(default)]
    pub parameters: Vec<JobParamSpec>,
    #[serde(default)]
    pub env_file: Option<String>,
    #[serde(default)]
    pub secrets: Vec<JobSecretSpec>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NotifyConfig {
    #[serde(default)]
    pub desktop: bool,
    #[serde(default)]
    pub webhook_url: Option<String>,
    #[serde(default)]
    pub alert_exit_codes: Vec<i32>,
}

#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    pub dry_run: bool,
    pub param_overrides: BTreeMap<String, String>,
    pub extra_args: Vec<String>,
}

#[derive(Debug)]
pub struct RunOutcome {
    pub slug: String,
    pub exit_code: i32,
    pub success: bool,
    pub dry_run: bool,
    pub duration_ms: u64,
    pub avoided_cost_usd: f64,
    pub avoided_tokens: u64,
    pub stdout: String,
    pub stderr_excerpt: Option<String>,
    pub notified: bool,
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

fn param_name_to_env(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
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

/// Detects mutating or non-idempotent commands that should not blindly re-run in a captured job.
pub fn detect_destructive_guard(cmd: &str) -> Option<&'static str> {
    let lower = cmd.to_ascii_lowercase();
    let patterns: &[(&str, &str)] = &[
        ("git push", "git push"),
        ("git tag ", "git tag"),
        ("git reset --hard", "git reset --hard"),
        ("git clean -f", "git clean -f"),
        ("git branch -d", "git branch -D"),
        ("rm -rf", "rm -rf"),
        ("rm -fr", "rm -fr"),
        ("drop table", "DROP TABLE"),
        ("drop database", "DROP DATABASE"),
        ("truncate table", "TRUNCATE TABLE"),
        ("kubectl delete", "kubectl delete"),
        ("kubectl apply", "kubectl apply"),
        ("helm uninstall", "helm uninstall"),
        ("terraform destroy", "terraform destroy"),
        ("terraform apply", "terraform apply"),
        ("npm publish", "npm publish"),
        ("cargo publish", "cargo publish"),
        ("gh release create", "gh release create"),
        ("gh release delete", "gh release delete"),
    ];

    for (needle, label) in patterns {
        if lower.contains(needle) {
            return Some(label);
        }
    }

    // Match standalone `deploy` subcommands or `gcloud ... delete` / `aws ... delete-`
    if lower
        .split_whitespace()
        .any(|tok| tok == "deploy" || tok == "redeploy")
    {
        return Some("deploy");
    }
    if (lower.contains("gcloud ") && lower.contains(" delete"))
        || (lower.contains("aws ") && lower.contains(" delete-"))
    {
        return Some("cloud resource delete");
    }

    None
}

/// Returns true if a command is purely exploratory inspection chatter (e.g. `ls`, `pwd`,
/// `git status`, `cat foo`) that should be stripped during `--distill`.
fn is_exploratory_chatter(cmd: &str) -> bool {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return true;
    }
    // Keep commands that redirect/write output or chain multiple productive stages.
    if trimmed.contains(" >") || trimmed.contains("| tee") || trimmed.contains("&&") {
        return false;
    }
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    let Some(&first) = tokens.first() else {
        return true;
    };
    let second = tokens.get(1).copied().unwrap_or("");

    if matches!(
        first,
        "ls" | "ll" | "pwd" | "which" | "whoami" | "cat" | "head" | "tail" | "less" | "more"
            | "tree" | "wc" | "file" | "stat" | "env" | "printenv" | "history" | "true" | "clear"
    ) {
        return true;
    }
    if first == "git" && matches!(second, "status" | "diff" | "log" | "branch" | "show") {
        return true;
    }
    if first == "find" && !trimmed.contains("-exec") && !trimmed.contains("-delete") {
        return true;
    }
    false
}

/// Extracts a coarse command signature (`bin` or `bin subcmd`) so `--distill` keeps the final
/// refined version when an agent iterated on the same command multiple times.
fn command_signature(cmd: &str) -> String {
    let tokens: Vec<&str> = cmd.split_whitespace().collect();
    match (tokens.first(), tokens.get(1)) {
        (Some(a), Some(b)) if !b.starts_with('-') => format!("{a} {b}"),
        (Some(a), _) => (*a).to_string(),
        _ => String::new(),
    }
}

/// Distills a noisy exploratory session into a clean, compact sequence of core steps and
/// extracts common numeric flag parameters (e.g. `--window-hours 24`, `--days 7`).
pub fn distill_commands(raw_commands: &[String]) -> (Vec<String>, Vec<JobParamSpec>) {
    // 1. Strip pure exploratory chatter (fall back to raw if everything looked exploratory).
    let mut core: Vec<String> = raw_commands
        .iter()
        .filter(|c| !is_exploratory_chatter(c))
        .cloned()
        .collect();
    if core.is_empty() {
        core = raw_commands.to_vec();
    }

    // 2. When the agent iterated on the same command signature repeatedly, keep the LAST
    //    (most refined) version while preserving overall step order.
    let mut last_idx_by_sig: BTreeMap<String, usize> = BTreeMap::new();
    for (idx, cmd) in core.iter().enumerate() {
        let sig = command_signature(cmd);
        if !sig.is_empty() {
            last_idx_by_sig.insert(sig, idx);
        }
    }
    let mut distilled: Vec<String> = Vec::new();
    let mut seen_exact: HashSet<String> = HashSet::new();
    for (idx, cmd) in core.iter().enumerate() {
        let sig = command_signature(cmd);
        let is_latest_for_sig = last_idx_by_sig.get(&sig).copied() == Some(idx);
        if is_latest_for_sig && seen_exact.insert(cmd.clone()) {
            distilled.push(cmd.clone());
        }
    }

    // 3. Auto-extract obvious numeric CLI flags (e.g. `--days 14`, `--window-hours 12`, `--limit 50`)
    //    into parameterized env vars (`${DAYS:-14}`).
    let mut params: Vec<JobParamSpec> = Vec::new();
    let mut seen_params: HashSet<String> = HashSet::new();
    let candidate_flags = [
        "--window-hours",
        "--hours",
        "--days",
        "--limit",
        "--since",
        "--env",
    ];
    let parameterized: Vec<String> = distilled
        .into_iter()
        .map(|cmd| {
            let mut tokens: Vec<String> = cmd.split_whitespace().map(str::to_string).collect();
            let mut i = 0;
            while i + 1 < tokens.len() {
                let flag = tokens[i].as_str();
                if candidate_flags.contains(&flag) && !tokens[i + 1].starts_with('$') {
                    let param_name = flag.trim_start_matches('-').to_string();
                    let env_name = param_name_to_env(&param_name);
                    let default_val = tokens[i + 1].trim_matches('"').trim_matches('\'').to_string();
                    if seen_params.insert(param_name.clone()) {
                        params.push(JobParamSpec {
                            name: param_name,
                            env: Some(env_name.clone()),
                            default: Some(default_val.clone()),
                            description: Some(format!("Extracted from `{flag}` during distill")),
                            required: false,
                        });
                    }
                    tokens[i + 1] = format!("\"${{{env_name}:-{default_val}}}\"");
                    i += 2;
                } else {
                    i += 1;
                }
            }
            // Only replace single-line commands via token join; keep multiline untouched if no flags changed
            if cmd.contains('\n') {
                cmd
            } else {
                tokens.join(" ")
            }
        })
        .collect();

    (parameterized, params)
}

fn prompt_interactive_selection(commands: &[String]) -> Result<Vec<String>, String> {
    println!("\nCaptured {} candidate command(s):", commands.len());
    for (idx, cmd) in commands.iter().enumerate() {
        let first_line = cmd.lines().next().unwrap_or("");
        let preview: String = first_line.chars().take(78).collect();
        let guard_tag = if let Some(reason) = detect_destructive_guard(cmd) {
            format!(" [GUARD: {reason}]")
        } else {
            String::new()
        };
        println!("  {:>2}. {preview}{guard_tag}", idx + 1);
    }
    print!("\nSelect steps (e.g. 1,3,5-7 | all | distill) [distill]: ");
    io::stdout().flush().map_err(|e| e.to_string())?;

    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .map_err(|e| format!("read selection: {e}"))?;
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("distill") {
        return Ok(distill_commands(commands).0);
    }
    if trimmed.eq_ignore_ascii_case("all") {
        return Ok(commands.to_vec());
    }

    let mut chosen = Vec::new();
    for part in trimmed.split(',') {
        let part = part.trim();
        if let Some((start_s, end_s)) = part.split_once('-') {
            if let (Ok(s), Ok(e)) = (start_s.trim().parse::<usize>(), end_s.trim().parse::<usize>())
            {
                for n in s..=e {
                    if n >= 1 && n <= commands.len() {
                        chosen.push(commands[n - 1].clone());
                    }
                }
            }
        } else if let Ok(n) = part.parse::<usize>() {
            if n >= 1 && n <= commands.len() {
                chosen.push(commands[n - 1].clone());
            }
        }
    }
    if chosen.is_empty() {
        return Err("No valid step numbers selected.".to_string());
    }
    Ok(chosen)
}

/// Captures the successful shell commands from the latest (or specified) local agent session
/// into `.hotpath/skills/<slug>/{SKILL.md,run.sh,test.sh,manifest.json}` and registers it
/// as a graduated deterministic job in `telemetry.db`.
pub fn capture_session_to_bundle(
    repo_root: &Path,
    db_path: &Path,
    invocations: &[ToolInvocation],
    opts: &CaptureOptions<'_>,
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

    let target_session_id = if let Some(sid) = opts.session_id_filter {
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

    // Keep successful commands; defensively unescape in case older cached rows exist.
    let mut raw_commands: Vec<String> = session_steps
        .iter()
        .filter(|s| !s.is_error)
        .map(|s| unescape_harness_payload(s.payload_redacted.trim()).trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if raw_commands.is_empty() {
        if let Some(last) = session_steps.last() {
            let cleaned = unescape_harness_payload(last.payload_redacted.trim())
                .trim()
                .to_string();
            if !cleaned.is_empty() {
                raw_commands.push(cleaned);
            }
        }
    }
    raw_commands.dedup();
    let raw_step_count = raw_commands.len();

    let (commands, extracted_params) = if opts.interactive {
        let picked = prompt_interactive_selection(&raw_commands)?;
        if opts.distill {
            distill_commands(&picked)
        } else {
            (picked, Vec::new())
        }
    } else if opts.distill {
        distill_commands(&raw_commands)
    } else {
        (raw_commands, Vec::new())
    };

    let default_slug = commands
        .first()
        .and_then(|c| c.split_whitespace().next())
        .map(|bin| format!("{bin}-job"))
        .unwrap_or_else(|| "captured-job".to_string());
    let slug = sanitize_slug(opts.override_name.unwrap_or(&default_slug));

    let bundle_dir = repo_root.join(".hotpath").join("skills").join(&slug);
    fs::create_dir_all(&bundle_dir).map_err(|e| format!("create bundle dir: {e}"))?;

    let mut guarded_count = 0usize;
    let steps_script = commands
        .iter()
        .enumerate()
        .map(|(idx, cmd)| {
            if let Some(reason) = detect_destructive_guard(cmd) {
                guarded_count += 1;
                let commented = cmd
                    .lines()
                    .map(|l| format!("# {l}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                format!(
                    "# Step {} [HOTPATH GUARD: mutating/non-idempotent `{reason}` commented out — review before uncommenting]\n{commented}",
                    idx + 1
                )
            } else {
                format!("# Step {}\n{cmd}", idx + 1)
            }
        })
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

    let manifest = JobManifest {
        version: "1.0.0".to_string(),
        slug: slug.clone(),
        source: Some(if opts.distill {
            "session_capture_distilled".to_string()
        } else {
            "session_capture".to_string()
        }),
        session_id: Some(target_session_id.clone()),
        provider: Some(provider_label.clone()),
        step_count: Some(commands.len()),
        baseline_cost_usd: Some(baseline_cost_usd),
        baseline_tokens: Some(baseline_tokens),
        parameters: extracted_params,
        env_file: None,
        secrets: Vec::new(),
    };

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
    if opts.run_tests {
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
        raw_step_count,
        step_count: commands.len(),
        guarded_count,
        distilled: opts.distill,
        baseline_cost_usd,
        baseline_tokens,
        syntax_ok,
        smoke_ok,
    })
}

/// Loads `manifest.json` from a job bundle directory if present.
pub fn load_job_manifest(bundle_dir: &Path) -> Option<JobManifest> {
    let raw = fs::read_to_string(bundle_dir.join("manifest.json")).ok()?;
    serde_json::from_str::<JobManifest>(&raw).ok()
}

/// Loads the optional `notify` section from `~/.hotpath/config.json`.
pub fn load_notify_config() -> NotifyConfig {
    let Some(dir) = default_hotpath_dir() else {
        return NotifyConfig::default();
    };
    load_notify_config_from(&dir.join("config.json"))
}

pub fn load_notify_config_from(path: &Path) -> NotifyConfig {
    let Ok(raw) = fs::read_to_string(path) else {
        return NotifyConfig::default();
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return NotifyConfig::default();
    };
    val.get("notify")
        .and_then(|n| serde_json::from_value::<NotifyConfig>(n.clone()).ok())
        .unwrap_or_default()
}

pub fn should_trigger_notify(cfg: &NotifyConfig, exit_code: i32, success: bool) -> bool {
    if !cfg.desktop && cfg.webhook_url.as_deref().unwrap_or("").is_empty() {
        return false;
    }
    !success || cfg.alert_exit_codes.contains(&exit_code)
}

fn dispatch_notifications(
    cfg: &NotifyConfig,
    slug: &str,
    exit_code: i32,
    stderr_excerpt: Option<&str>,
) -> bool {
    if !should_trigger_notify(cfg, exit_code, exit_code == 0) {
        return false;
    }
    let summary = format!("Hotpath alert: `{slug}` exited with code {exit_code}");
    let detail = stderr_excerpt
        .map(|s| s.chars().take(240).collect::<String>())
        .unwrap_or_else(|| format!("Run `hotpath repair {slug}` or `hotpath logs {slug}` to inspect."));
    let mut sent = false;

    if cfg.desktop {
        #[cfg(target_os = "linux")]
        {
            if Command::new("notify-send")
                .args(["-u", "normal", &summary, &detail])
                .output()
                .is_ok_and(|o| o.status.success())
            {
                sent = true;
            }
        }
        #[cfg(target_os = "macos")]
        {
            let script = format!(
                "display notification \"{}\" with title \"{}\"",
                detail.replace('"', "'"),
                summary.replace('"', "'")
            );
            if Command::new("osascript")
                .args(["-e", &script])
                .output()
                .is_ok_and(|o| o.status.success())
            {
                sent = true;
            }
        }
    }

    if let Some(url) = cfg.webhook_url.as_deref().filter(|u| !u.trim().is_empty()) {
        let payload = serde_json::json!({
            "text": format!("{summary}\n```{detail}```"),
            "content": format!("{summary}\n```{detail}```"),
        });
        if Command::new("curl")
            .args([
                "-fsS",
                "-m",
                "5",
                "-X",
                "POST",
                "-H",
                "Content-Type: application/json",
                "-d",
                &payload.to_string(),
                url,
            ])
            .output()
            .is_ok_and(|o| o.status.success())
        {
            sent = true;
        }
    }

    sent
}

/// Parses a `.env` file into key-value pairs (skipping comments and blank lines).
pub fn parse_env_file(path: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(raw) = fs::read_to_string(path) else {
        return out;
    };
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let cleaned = trimmed.strip_prefix("export ").unwrap_or(trimmed);
        if let Some((k, v)) = cleaned.split_once('=') {
            let key = k.trim().to_string();
            let val = v
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_string();
            if !key.is_empty() {
                out.insert(key, val);
            }
        }
    }
    out
}

fn lookup_os_keychain_secret(service: &str, account: &str) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let out = Command::new("secret-tool")
            .args(["lookup", "service", service, "account", account])
            .output()
            .ok()?;
        if out.status.success() {
            let val = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !val.is_empty() {
                return Some(val);
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("security")
            .args(["find-generic-password", "-s", service, "-a", account, "-w"])
            .output()
            .ok()?;
        if out.status.success() {
            let val = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !val.is_empty() {
                return Some(val);
            }
        }
    }
    let _ = (service, account);
    None
}

/// Resolves declared manifest parameters, `.env` file, and OS keychain secrets into an env map.
pub fn resolve_job_env(
    manifest: Option<&JobManifest>,
    bundle_dir: &Path,
    repo_root: &Path,
    overrides: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, String> {
    let mut env_map = BTreeMap::new();

    if let Some(m) = manifest {
        // 1. Load declared env_file (prefer bundle_dir-relative, fallback to repo_root-relative)
        if let Some(ref ef) = m.env_file {
            let candidate = if Path::new(ef).is_absolute() {
                PathBuf::from(ef)
            } else if bundle_dir.join(ef).is_file() {
                bundle_dir.join(ef)
            } else {
                repo_root.join(ef)
            };
            for (k, v) in parse_env_file(&candidate) {
                if std::env::var_os(&k).is_none() {
                    env_map.insert(k, v);
                }
            }
        }

        // 2. Resolve OS keychain secrets (only when not already set in process environment)
        for sec in &m.secrets {
            if std::env::var_os(&sec.env).is_none() && !env_map.contains_key(&sec.env) {
                if let Some(val) =
                    lookup_os_keychain_secret(&sec.keychain_service, &sec.keychain_account)
                {
                    env_map.insert(sec.env.clone(), val);
                }
            }
        }

        // 3. Resolve declared parameters (override -> process env -> default -> required check)
        for p in &m.parameters {
            let env_key = p
                .env
                .clone()
                .unwrap_or_else(|| param_name_to_env(&p.name));
            let val = overrides
                .get(&p.name)
                .cloned()
                .or_else(|| std::env::var(&env_key).ok())
                .or_else(|| env_map.get(&env_key).cloned())
                .or_else(|| p.default.clone());
            match val {
                Some(v) => {
                    env_map.insert(env_key.clone(), v.clone());
                    env_map.insert(format!("HOTPATH_PARAM_{}", param_name_to_env(&p.name)), v);
                }
                None if p.required => {
                    return Err(format!(
                        "Missing required parameter `--{}` (env `{env_key}`).",
                        p.name
                    ));
                }
                None => {}
            }
        }
    }

    // 4. Also bind any ad-hoc `--key value` overrides passed to `hotpath run`
    for (k, v) in overrides {
        let env_key = param_name_to_env(k);
        env_map.entry(env_key.clone()).or_insert_with(|| v.clone());
        env_map.insert(format!("HOTPATH_PARAM_{env_key}"), v.clone());
    }

    Ok(env_map)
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

/// Executes a graduated job's `run.sh` with 0 LLM tokens, logs the execution to SQLite
/// (unless `dry_run` is active), and triggers configured notifications on failure/drift.
pub fn run_graduated_job(
    db_path: &Path,
    repo_root: &Path,
    slug: &str,
    opts: &RunOptions,
) -> Result<RunOutcome, String> {
    let job = resolve_job_for_run(db_path, repo_root, slug)?;
    let bundle_dir = PathBuf::from(&job.bundle_dir);
    let run_path = bundle_dir.join("run.sh");
    if !run_path.is_file() {
        return Err(format!("Missing script at {}", run_path.display()));
    }

    let manifest = load_job_manifest(&bundle_dir);
    let is_dry_run = opts.dry_run || opts.extra_args.iter().any(|a| a == "--dry-run");
    let resolved_env = if is_dry_run {
        // Still apply overrides/defaults in dry-run without blocking on missing secrets
        resolve_job_env(manifest.as_ref(), &bundle_dir, repo_root, &opts.param_overrides)
            .unwrap_or_default()
    } else {
        resolve_job_env(manifest.as_ref(), &bundle_dir, repo_root, &opts.param_overrides)?
    };

    let mut script_args = opts.extra_args.clone();
    if is_dry_run && !script_args.iter().any(|a| a == "--dry-run") {
        script_args.insert(0, "--dry-run".to_string());
    }

    let started_at = Utc::now();
    let timer = Instant::now();
    let output = Command::new("bash")
        .arg(&run_path)
        .args(&script_args)
        .envs(&resolved_env)
        .output()
        .map_err(|e| format!("failed to execute {}: {e}", run_path.display()))?;
    let duration_ms = timer.elapsed().as_millis() as u64;

    let exit_code = output.status.code().unwrap_or(-1);
    let success = output.status.success();
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr_raw = String::from_utf8_lossy(&output.stderr).trim().to_string();

    let stdout_excerpt = if stdout.trim().is_empty() {
        None
    } else {
        let redacted = redact_secrets(stdout.trim()).text;
        Some(redacted.chars().take(600).collect())
    };
    let stderr_excerpt = if stderr_raw.is_empty() {
        None
    } else {
        let redacted = redact_secrets(&stderr_raw).text;
        Some(redacted.chars().take(600).collect())
    };

    if is_dry_run {
        return Ok(RunOutcome {
            slug: job.slug,
            exit_code,
            success,
            dry_run: true,
            duration_ms,
            avoided_cost_usd: 0.0,
            avoided_tokens: 0,
            stdout,
            stderr_excerpt,
            notified: false,
        });
    }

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
            stdout_excerpt,
            stderr_excerpt: stderr_excerpt.clone(),
        },
    )?;

    let notify_cfg = load_notify_config();
    let notified = dispatch_notifications(&notify_cfg, &job.slug, exit_code, stderr_excerpt.as_deref());

    Ok(RunOutcome {
        slug: job.slug,
        exit_code,
        success,
        dry_run: false,
        duration_ms,
        avoided_cost_usd,
        avoided_tokens,
        stdout,
        stderr_excerpt,
        notified,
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
    use gravpulse_core::hotpath::store::{load_graduated_job_summaries, load_job_run_history};
    use tempfile::TempDir;

    #[cfg(unix)]
    #[test]
    fn capture_run_fail_and_repair_end_to_end() {
        let tmp = TempDir::new().unwrap();
        let db_path = tmp.path().join("telemetry.db");

        let invocations = vec![ToolInvocation {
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
        }];

        // Day 1: Capture
        let cap = capture_session_to_bundle(
            tmp.path(),
            &db_path,
            &invocations,
            &CaptureOptions {
                override_name: Some("ci-triage"),
                run_tests: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(cap.slug, "ci-triage");
        assert!(cap.syntax_ok);
        assert!(cap.smoke_ok);
        assert!((cap.baseline_cost_usd - 0.42).abs() < 0.001);

        // Dry run must NOT pollute telemetry.db or avoided spend
        let dry = run_graduated_job(
            &db_path,
            tmp.path(),
            "ci-triage",
            &RunOptions {
                dry_run: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(dry.dry_run);
        assert_eq!(dry.avoided_cost_usd, 0.0);
        assert_eq!(dry.avoided_tokens, 0);
        assert_eq!(load_job_run_history(&db_path, "ci-triage", 10).unwrap().len(), 0);

        // Also `-- --dry-run` in extra_args must NOT pollute telemetry.db
        let dry2 = run_graduated_job(
            &db_path,
            tmp.path(),
            "ci-triage",
            &RunOptions {
                extra_args: vec!["--dry-run".to_string()],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(dry2.dry_run);
        assert_eq!(load_job_run_history(&db_path, "ci-triage", 10).unwrap().len(), 0);

        // Day 2: Zero-token run
        let run1 = run_graduated_job(&db_path, tmp.path(), "ci-triage", &RunOptions::default())
            .unwrap();
        assert!(run1.success);
        assert!(!run1.dry_run);
        assert!(run1.stdout.contains("all PRs green"));
        assert!((run1.avoided_cost_usd - 0.42).abs() < 0.001);
        assert_eq!(run1.avoided_tokens, 38_200);

        // Verify stdout_excerpt was persisted for `hotpath logs`
        let hist = load_job_run_history(&db_path, "ci-triage", 5).unwrap();
        assert_eq!(hist.len(), 1);
        assert!(hist[0].stdout_excerpt.as_deref().unwrap().contains("all PRs green"));

        // Day 14: Inject drift failure into run.sh
        let run_sh_path = cap.bundle_dir.join("run.sh");
        fs::write(
            &run_sh_path,
            "#!/usr/bin/env bash\necho 'jq: error on sk-ant-secret1234567890' >&2\nexit 5\n",
        )
        .unwrap();

        let run_fail =
            run_graduated_job(&db_path, tmp.path(), "ci-triage", &RunOptions::default()).unwrap();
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

    #[cfg(unix)]
    #[test]
    fn capture_distill_strips_chatter_guards_mutating_cmds_and_extracts_params() {
        let tmp = TempDir::new().unwrap();
        let db_path = tmp.path().join("telemetry.db");
        let now = Utc::now();

        let cmds = [
            "ls -la",
            "git status",
            "cat Cargo.toml",
            "gcloud logging read --window-hours 6",
            "gcloud logging read --window-hours 24",
            "git tag v0.3.0",
            "git push origin main --tags",
        ];
        let invocations: Vec<ToolInvocation> = cmds
            .iter()
            .enumerate()
            .map(|(i, c)| ToolInvocation {
                provider: Provider::Antigravity,
                session_id: "sess-exp".to_string(),
                project: Some("expedier".to_string()),
                timestamp: Some(now + chrono::Duration::seconds(i as i64)),
                tool_kind: ToolKind::Shell,
                tool_name: "run_command".to_string(),
                payload_redacted: (*c).to_string(),
                is_error: false,
                attributed_cost_usd: 0.25,
                estimated_tokens: 5_000,
            })
            .collect();

        let cap = capture_session_to_bundle(
            tmp.path(),
            &db_path,
            &invocations,
            &CaptureOptions {
                override_name: Some("auth-triage"),
                run_tests: true,
                distill: true,
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(cap.raw_step_count, 7);
        assert_eq!(cap.step_count, 3); // latest gcloud + guarded tag + guarded push
        assert_eq!(cap.guarded_count, 2);
        assert!(cap.syntax_ok);
        assert!(cap.smoke_ok);

        let run_sh = fs::read_to_string(cap.bundle_dir.join("run.sh")).unwrap();
        assert!(run_sh.contains("[HOTPATH GUARD"));
        assert!(run_sh.contains("# git push origin main --tags"));
        assert!(run_sh.contains("${WINDOW_HOURS:-24}"));

        let manifest = load_job_manifest(&cap.bundle_dir).unwrap();
        assert_eq!(manifest.parameters.len(), 1);
        assert_eq!(manifest.parameters[0].name, "window-hours");
        assert_eq!(manifest.parameters[0].default.as_deref(), Some("24"));
    }

    #[cfg(unix)]
    #[test]
    fn run_binds_declared_parameters_and_env_file() {
        let tmp = TempDir::new().unwrap();
        let db_path = tmp.path().join("telemetry.db");
        let bundle = tmp.path().join(".hotpath/skills/param-demo");
        fs::create_dir_all(&bundle).unwrap();

        fs::write(tmp.path().join(".env"), "API_HOST=staging.example.com\n").unwrap();
        fs::write(
            bundle.join("manifest.json"),
            r#"{
                "version": "1.0.0",
                "slug": "param-demo",
                "baseline_cost_usd": 0.50,
                "baseline_tokens": 10000,
                "env_file": ".env",
                "parameters": [
                    { "name": "window-hours", "env": "WINDOW_HOURS", "default": "24", "required": true }
                ]
            }"#,
        )
        .unwrap();
        let run_sh = bundle.join("run.sh");
        fs::write(
            &run_sh,
            "#!/usr/bin/env bash\necho \"host=$API_HOST hours=$WINDOW_HOURS\"\n",
        )
        .unwrap();
        set_executable(&run_sh);

        let mut overrides = BTreeMap::new();
        overrides.insert("window-hours".to_string(), "12".to_string());
        let res = run_graduated_job(
            &db_path,
            tmp.path(),
            "param-demo",
            &RunOptions {
                param_overrides: overrides,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(res.success);
        assert!(res.stdout.contains("host=staging.example.com hours=12"));
    }

    #[test]
    fn notify_config_triggers_on_failure_and_custom_exit_codes() {
        let cfg = NotifyConfig {
            desktop: true,
            webhook_url: None,
            alert_exit_codes: vec![2, 42],
        };
        assert!(!should_trigger_notify(&cfg, 0, true));
        assert!(should_trigger_notify(&cfg, 1, false));
        assert!(should_trigger_notify(&cfg, 42, false));

        let disabled = NotifyConfig::default();
        assert!(!should_trigger_notify(&disabled, 1, false));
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
