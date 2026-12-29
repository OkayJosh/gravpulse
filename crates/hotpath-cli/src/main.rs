mod jobs;
mod promote;
mod prune;
mod skills;
mod sync;
mod web;
mod wrap;

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use gravpulse_core::hotpath::{build_hotpath_report, build_hotpath_report_with_jobs};
use gravpulse_core::hotpath::entities::{JobStatus, ToolPolicy};
use gravpulse_core::hotpath::extractor::{extract_all_local_invocations, ExtractionOutput};
use gravpulse_core::hotpath::manifest_scanner::{default_hotpath_dir, detect_local_harnesses};
use gravpulse_core::hotpath::store::{
    default_telemetry_db_path, load_graduated_job_summaries, sync_and_load_local_invocations,
};
use gravpulse_core::infrastructure::pricing_config::load_default_pricing_catalog;

const CYAN: &str = "\x1b[36m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const RED: &str = "\x1b[31m";
const DIM: &str = "\x1b[2m";
const BOLD: &str = "\x1b[1m";
const RESET: &str = "\x1b[0m";

fn print_help() {
    println!(
        "{BOLD}{CYAN}hotpath{RESET} v{} — Local-first AI agent hot-path analyzer, skill compiler & context pruner\n",
        env!("CARGO_PKG_VERSION")
    );
    println!("USAGE:");
    println!("  hotpath <command> [options]\n");
    println!("COMMANDS:");
    println!("  init      Detect local harnesses, write ~/.hotpath/config.json, and populate SQLite cache");
    println!("  report    Display Graduated Jobs, Top Hot Paths & Dead-Weight MCP Tools (--web for UI)");
    println!("  capture   Compile the last agent session into a tested zero-token job bundle");
    println!("  run       Execute a graduated job with 0 LLM tokens and log avoided spend");
    println!("  schedule  Install an OS-native schedule for a graduated job (--cron \"0 9 * * 1-5\")");
    println!("  repair    Emit a focused repair prompt for a failing job (or --resume after fix)");
    println!("  promote   Compile a recurring cluster into .hotpath/skills/<slug>/ bundle");
    println!("  sync      Project .hotpath/skills/ across .claude/skills, .cursor/skills, .agents/skills");
    println!("  prune     Audit unused MCP tools/skills (--dry-run or --apply to defer_loading)");
    println!("  wrap      Transparent stdio JSON-RPC MCP proxy (`hotpath wrap --name srv -- <cmd>`)");
    println!("  archive   Move a skill (or `unused`) to ~/.hotpath/skill-library/ (0 tok/turn, reversible)");
    println!("  use       Activate a library skill globally or in current repo (`--repo`)");
    println!("  unuse     Deactivate a skill from current repo (`--repo`) or global skills/");
    println!("  library   List archived & active skills in ~/.hotpath/skill-library/");
    println!("  profile   Manage named skill profiles (`create|list|apply|delete`)\n");
    println!("OPTIONS:");
    println!("  --days <N>         Lookback window in days (default: 14 for report, 30 for prune)");
    println!("  --min-runs <N>     Minimum invocations to surface a hot path (default: 2)");
    println!("  --name <slug>      Override generated skill slug on promote");
    println!("  --targets <list>   Comma-separated sync targets (default: claude,cursor,agents)");
    println!("  --test             Run syntax & smoke test after promote");
    println!("  --web              Serve local web report at http://127.0.0.1:4190");
    println!("  --port <N>         Port for --web server (default: 4190)");
    println!("  --json             Emit machine-readable JSON output");
    println!("  --dry-run          Preview prune changes without mutating harness configs");
    println!("  --apply            Write `defer_loading: true` to unused JSON MCP manifests (with .bak)");
    println!("  -v, --version      Print version");
    println!("  -h, --help         Print this help");
}

fn parse_u32_flag(args: &[String], flag: &str, default: u32) -> u32 {
    args.windows(2)
        .find(|w| w[0] == flag)
        .and_then(|w| w[1].parse::<u32>().ok())
        .unwrap_or(default)
}

fn parse_str_flag<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].as_str())
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn load_cached_invocations() -> ExtractionOutput {
    let pricing = load_default_pricing_catalog();
    match default_telemetry_db_path() {
        Some(db_path) => sync_and_load_local_invocations(&db_path, &pricing)
            .unwrap_or_else(|_| extract_all_local_invocations(&pricing)),
        None => extract_all_local_invocations(&pricing),
    }
}

fn cmd_init(args: &[String]) -> ExitCode {
    let start = Instant::now();
    let days = parse_u32_flag(args, "--days", 14);
    let cwd = env::current_dir().ok();
    let harnesses = detect_local_harnesses(cwd.as_deref());
    let extracted = load_cached_invocations();

    if let Some(dir) = default_hotpath_dir() {
        let _ = fs::create_dir_all(&dir);
        let cfg = serde_json::json!({
            "version": env!("CARGO_PKG_VERSION"),
            "harnesses": harnesses,
            "redaction": "strict_pre_write",
            "default_window_days": days
        });
        let cfg_path = dir.join("config.json");
        let _ = fs::write(
            &cfg_path,
            serde_json::to_string_pretty(&cfg).unwrap_or_default(),
        );
    }

    let elapsed = start.elapsed().as_secs_f64();
    println!(
        "{GREEN}✓{RESET} Detected harnesses: {}",
        if harnesses.is_empty() {
            "none found yet".to_string()
        } else {
            harnesses.join(", ")
        }
    );
    println!(
        "{GREEN}✓{RESET} Pre-write secret redactor active ({} secrets scrubbed)",
        extracted.redacted_secrets
    );
    println!(
        "{GREEN}✓{RESET} Cached {} local tool invocations in {:.2}s → {CYAN}~/.hotpath/telemetry.db{RESET}",
        extracted.invocations.len(),
        elapsed
    );
    println!(
        "\n{DIM}Next:{RESET}  {CYAN}hotpath report --days {days}{RESET}   ·   {CYAN}hotpath prune --dry-run{RESET}   ·   {CYAN}hotpath report --web{RESET}"
    );
    ExitCode::SUCCESS
}

fn cmd_report(args: &[String]) -> ExitCode {
    let days = parse_u32_flag(args, "--days", 14);
    let min_runs = u64::from(parse_u32_flag(args, "--min-runs", 2));
    let as_json = has_flag(args, "--json");
    let open_web = has_flag(args, "--web");
    let port = parse_u32_flag(args, "--port", 4190) as u16;
    let cwd: Option<PathBuf> = env::current_dir().ok();
    let repo_label = cwd
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("local");

    let extracted = load_cached_invocations();
    let graduated_jobs = default_telemetry_db_path()
        .and_then(|p| load_graduated_job_summaries(&p).ok())
        .unwrap_or_default();
    let report = build_hotpath_report_with_jobs(
        &extracted.invocations,
        extracted.redacted_secrets,
        days,
        min_runs,
        cwd.as_deref(),
        graduated_jobs,
    );

    if open_web {
        if let Err(e) = web::serve_local_report(&report, port) {
            eprintln!("{RED}Web UI error:{RESET} {e}");
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }

    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".to_string())
        );
        return ExitCode::SUCCESS;
    }

    println!(
        "\n{BOLD}HOTPATH REPORT{RESET}  ·  {repo_label}  ·  {days}d window  ·  100% local ({} secrets redacted)\n",
        report.total_redacted_secrets
    );

    if !report.graduated_jobs.is_empty() {
        println!(
            "{DIM}RUNNING ON HOTPATH (0-TOKEN JOBS){RESET}  ·  {GREEN}{} runs · ${:.2} saved{RESET}",
            report.total_zero_token_runs, report.total_avoided_cost_usd
        );
        println!(
            "{DIM}{:<22} {:<14} {:<15} {:>7} {:>9}{RESET}",
            "JOB SLUG", "STATUS", "SCHEDULE", "STREAK", "SAVED"
        );
        println!("{DIM}{}{RESET}", "─".repeat(71));
        for job in &report.graduated_jobs {
            let (status_color, status_label) = match job.status {
                JobStatus::Healthy => (GREEN, "● healthy"),
                JobStatus::NeedsRepair => (YELLOW, "▲ repair"),
                JobStatus::Paused => (DIM, "○ paused"),
            };
            let sched = job.schedule_label.as_deref().unwrap_or("manual");
            println!(
                "{CYAN}{:<22}{RESET} {status_color}{:<14}{RESET} {:<15} {:>6}× {GREEN}${:>7.2}{RESET}",
                job.slug.chars().take(20).collect::<String>(),
                status_label,
                sched.chars().take(14).collect::<String>(),
                job.streak_runs,
                job.total_avoided_cost_usd
            );
        }
        println!();
    }

    println!("{DIM}TOP HOT PATHS (REPEATED SCRIPTS){RESET}");
    println!(
        "{DIM}{:<12} {:<28} {:>6} {:>7} {:>9}{RESET}",
        "CLUSTER", "SCRIPT SLUG", "RUNS", "RETRY", "COST"
    );
    println!("{DIM}{}{RESET}", "─".repeat(66));

    if report.hot_paths.is_empty() {
        println!(
            "{DIM}No repeated shell scripts with >= {min_runs} runs found in the last {days} days.{RESET}"
        );
    } else {
        for cluster in report.hot_paths.iter().take(10) {
            let retry_color = if cluster.retry_rate >= 35.0 {
                RED
            } else if cluster.retry_rate >= 15.0 {
                YELLOW
            } else {
                DIM
            };
            let slug_display: String = cluster.slug.chars().take(26).collect();
            println!(
                "{CYAN}{:<12}{RESET} {:<28} {:>5}× {retry_color}{:>6.0}%{RESET} {:>8.2}",
                cluster.cluster_id,
                slug_display,
                cluster.invocations,
                cluster.retry_rate,
                cluster.attributed_cost_usd
            );
        }
    }

    println!("\n{DIM}DEAD-WEIGHT MCP TOOLS & SKILLS ({days}D){RESET}");
    println!(
        "{} unused tools (0 calls)  ·  Reclaimable: {GREEN}-{} tok/turn (-${:.2}/mo){RESET}",
        report.dead_tool_count,
        report.reclaimable_tokens_per_turn,
        report.estimated_monthly_prompt_savings_usd
    );

    if let Some(top) = report.hot_paths.first() {
        println!(
            "\n{DIM}Next:{RESET}  {CYAN}hotpath promote {} --test{RESET}   ·   {CYAN}hotpath prune --dry-run{RESET}   ·   {CYAN}hotpath report --web{RESET}",
            top.cluster_id
        );
    } else {
        println!(
            "\n{DIM}Next:{RESET}  {CYAN}hotpath prune --dry-run{RESET}   ·   {CYAN}hotpath report --web{RESET}"
        );
    }

    ExitCode::SUCCESS
}

fn cmd_promote(args: &[String]) -> ExitCode {
    let Some(target) = args.iter().find(|a| !a.starts_with('-')) else {
        eprintln!("{RED}Usage:{RESET} hotpath promote <cluster-id|slug> [--days N] [--name slug] [--test]");
        return ExitCode::FAILURE;
    };
    let days = parse_u32_flag(args, "--days", 365);
    let override_name = parse_str_flag(args, "--name");
    let run_tests = has_flag(args, "--test");
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

    let extracted = load_cached_invocations();
    let report = build_hotpath_report_with_jobs(
        &extracted.invocations,
        extracted.redacted_secrets,
        days,
        2,
        Some(&cwd),
        Vec::new(),
    );

    let Some(cluster) = report
        .hot_paths
        .iter()
        .find(|c| c.cluster_id.eq_ignore_ascii_case(target) || c.slug.eq_ignore_ascii_case(target))
    else {
        eprintln!("{RED}Cluster not found:{RESET} {target} (run `hotpath report --days {days}` to list IDs)");
        return ExitCode::FAILURE;
    };

    match promote::write_skill_bundle(&cwd, cluster, override_name, run_tests) {
        Ok(res) => {
            if let Some(db_path) = default_telemetry_db_path() {
                let _ = jobs::register_promoted_cluster_job(
                    &db_path,
                    &res.slug,
                    &res.bundle_dir,
                    cluster,
                );
            }
            println!(
                "Scaffolded skill bundle at {BOLD}.hotpath/skills/{}/{RESET}:",
                res.slug
            );
            println!("  {GREEN}+{RESET} SKILL.md       {DIM}(cross-harness instructions){RESET}");
            println!("  {GREEN}+{RESET} run.sh         {DIM}(deterministic bash script, chmod +x){RESET}");
            println!("  {GREEN}+{RESET} test.sh        {DIM}(fixture smoke test){RESET}");
            println!(
                "  {GREEN}+{RESET} manifest.json  {DIM}(v1.0.0 · {} · est. -${:.2}/mo){RESET}",
                cluster.cluster_id, cluster.estimated_monthly_savings_usd
            );
            if run_tests {
                println!(
                    "  {} bash -n syntax check",
                    if res.syntax_ok { format!("{GREEN}✓{RESET}") } else { format!("{RED}✗{RESET}") }
                );
                println!(
                    "  {} smoke test fixture",
                    if res.smoke_ok { format!("{GREEN}✓{RESET}") } else { format!("{RED}✗{RESET}") }
                );
            }
            println!(
                "\n{DIM}Next:{RESET}  {CYAN}hotpath run {slug}{RESET}   ·   {CYAN}hotpath schedule {slug} --cron \"0 9 * * 1-5\"{RESET}   ·   {CYAN}hotpath sync{RESET}",
                slug = res.slug
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{RED}Promote failed:{RESET} {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_sync(args: &[String]) -> ExitCode {
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let raw_targets = parse_str_flag(args, "--targets").unwrap_or("claude,cursor,agents");
    let targets: Vec<String> = raw_targets
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    match sync::sync_skill_bundles(&cwd, &targets) {
        Ok(entries) if entries.is_empty() => {
            println!("{DIM}No skill bundles found in .hotpath/skills/ yet. Run `hotpath promote <cluster-id>` first.{RESET}");
            ExitCode::SUCCESS
        }
        Ok(entries) => {
            println!("Projected {} skill links across harnesses:", entries.len());
            for e in entries {
                println!(
                    "  {GREEN}✓{RESET} {}  {DIM}→ ({}){RESET}",
                    e.dest_path.display(),
                    e.target_name
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{RED}Sync failed:{RESET} {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_prune(args: &[String]) -> ExitCode {
    let days = parse_u32_flag(args, "--days", 30);
    let as_json = has_flag(args, "--json");
    let apply = has_flag(args, "--apply") && !has_flag(args, "--dry-run");
    let cwd: Option<PathBuf> = env::current_dir().ok();

    let extracted = load_cached_invocations();
    let report = build_hotpath_report_with_jobs(
        &extracted.invocations,
        extracted.redacted_secrets,
        days,
        2,
        cwd.as_deref(),
        Vec::new(),
    );

    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report.installed_tools)
                .unwrap_or_else(|_| "[]".to_string())
        );
        return ExitCode::SUCCESS;
    }

    if apply {
        match prune::apply_prune_to_json_manifests(&report.installed_tools) {
            Ok(applied) if applied.is_empty() => {
                println!("{DIM}No JSON MCP manifests needed updates (already deferred or skills-only).{RESET}");
                return ExitCode::SUCCESS;
            }
            Ok(applied) => {
                for res in applied {
                    println!(
                        "  {GREEN}✓{RESET} Updated {} (deferred: {})  {DIM}[backup: {}]{RESET}",
                        res.config_path.display(),
                        res.deferred_servers.join(", "),
                        res.backup_path.display()
                    );
                }
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("{RED}Prune apply failed:{RESET} {e}");
                return ExitCode::FAILURE;
            }
        }
    }

    println!(
        "\n{BOLD}HOTPATH PRUNE (DRY RUN){RESET}  ·  {} installed tools audited ({days}d window)\n",
        report.installed_tools.len()
    );
    println!(
        "{DIM}{:<34} {:>10} {:>14} {:>10}{RESET}",
        "TOOL / SKILL", "CALLS", "PROMPT TAX", "POLICY"
    );
    println!("{DIM}{}{RESET}", "─".repeat(72));

    for tool in report.installed_tools.iter().take(15) {
        let (policy_str, color) = match tool.policy {
            ToolPolicy::Prune => ("→ prune", RED),
            ToolPolicy::Lazy => ("→ lazy", CYAN),
            ToolPolicy::Eager => ("eager", GREEN),
        };
        let name_display: String = tool.tool_name.chars().take(32).collect();
        println!(
            "{:<34} {:>10} {YELLOW}{:>10} tok{RESET} {color}{:>10}{RESET}",
            name_display, tool.calls_in_window, tool.schema_token_tax, policy_str
        );
    }

    if report.installed_tools.len() > 15 {
        println!(
            "{DIM}... +{} more installed tools{RESET}",
            report.installed_tools.len() - 15
        );
    }

    println!(
        "\n{GREEN}Reclaimed: -{} tokens/turn  ·  Est. savings: -${:.2}/mo{RESET}",
        report.reclaimable_tokens_per_turn, report.estimated_monthly_prompt_savings_usd
    );
    ExitCode::SUCCESS
}

fn cmd_wrap(args: &[String]) -> ExitCode {
    let server_name = parse_str_flag(args, "--name").unwrap_or("mcp-server");
    let Some(sep_idx) = args.iter().position(|a| a == "--") else {
        eprintln!("{RED}Usage:{RESET} hotpath wrap [--name <server>] -- <command> [args...]");
        return ExitCode::FAILURE;
    };
    let wrapped = &args[sep_idx + 1..];
    match wrap::run_mcp_wrap(server_name, wrapped) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(code) => ExitCode::from((code & 0xff) as u8),
        Err(e) => {
            eprintln!("{RED}Wrap error:{RESET} {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_archive(args: &[String]) -> ExitCode {
    let Some(target) = args.iter().find(|a| !a.starts_with('-')) else {
        eprintln!("{RED}Usage:{RESET} hotpath archive <skill-slug|unused> [--days 30] [--dry-run]");
        return ExitCode::FAILURE;
    };
    let dry_run = has_flag(args, "--dry-run");
    let days = parse_u32_flag(args, "--days", 30);
    let Ok(roots) = skills::SkillRoots::default_local() else {
        eprintln!("{RED}Unable to resolve local skill directories.{RESET}");
        return ExitCode::FAILURE;
    };

    let slugs: Vec<String> = if target.eq_ignore_ascii_case("unused") {
        let cwd = env::current_dir().ok();
        let extracted = load_cached_invocations();
        let report = build_hotpath_report(
            &extracted.invocations,
            extracted.redacted_secrets,
            days,
            2,
            cwd.as_deref(),
        );
        report
            .installed_tools
            .into_iter()
            .filter(|t| t.policy == ToolPolicy::Prune && t.server_name == "local-skill")
            .map(|t| {
                t.tool_name
                    .strip_prefix("skill:")
                    .unwrap_or(&t.tool_name)
                    .to_string()
            })
            .collect()
    } else {
        vec![target.clone()]
    };

    if slugs.is_empty() {
        println!("{DIM}No matching skills to archive.{RESET}");
        return ExitCode::SUCCESS;
    }

    let mut total = 0usize;
    for slug in slugs {
        match skills::archive_skill(&roots, &slug, dry_run) {
            Ok(paths) if !paths.is_empty() => {
                total += 1;
                let verb = if dry_run { "Would park" } else { "Parked" };
                println!(
                    "  {GREEN}✓{RESET} {verb} {BOLD}{slug}{RESET} → ~/.hotpath/skill-library/{slug}  {DIM}({} active path(s)){RESET}",
                    paths.len()
                );
            }
            Ok(_) => {
                if !target.eq_ignore_ascii_case("unused") {
                    println!("{DIM}Skill `{slug}` is not active in global skills directories.{RESET}");
                }
            }
            Err(e) => {
                eprintln!("{RED}Archive `{slug}` failed:{RESET} {e}");
                return ExitCode::FAILURE;
            }
        }
    }

    if dry_run {
        println!(
            "\n{DIM}Dry run: {total} skill(s) would move to ~/.hotpath/skill-library/ (-{} tok/turn). Re-run without --dry-run to apply.{RESET}",
            total * 260
        );
    } else {
        println!(
            "\n{GREEN}Archived {total} skill(s) (-{} tok/turn). Restore anytime with:{RESET} {CYAN}hotpath use <slug>{RESET}",
            total * 260
        );
    }
    ExitCode::SUCCESS
}

fn cmd_use(args: &[String]) -> ExitCode {
    let Some(slug) = args.iter().find(|a| !a.starts_with('-')) else {
        eprintln!("{RED}Usage:{RESET} hotpath use <skill-slug> [--repo] [--targets antigravity,claude,cursor,agents]");
        return ExitCode::FAILURE;
    };
    let in_repo = has_flag(args, "--repo");
    let explicit_targets: Option<Vec<String>> = parse_str_flag(args, "--targets").map(|raw| {
        raw.split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    });
    let Ok(roots) = skills::SkillRoots::default_local() else {
        eprintln!("{RED}Unable to resolve local skill directories.{RESET}");
        return ExitCode::FAILURE;
    };
    let repo_root = if in_repo {
        env::current_dir().ok()
    } else {
        None
    };

    match skills::use_skill(
        &roots,
        slug,
        repo_root.as_deref(),
        explicit_targets.as_deref(),
    ) {
        Ok(links) => {
            println!("Activated {BOLD}{slug}{RESET}:");
            for p in links {
                println!("  {GREEN}✓{RESET} {}", p.display());
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{RED}Use failed:{RESET} {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_unuse(args: &[String]) -> ExitCode {
    let Some(slug) = args.iter().find(|a| !a.starts_with('-')) else {
        eprintln!("{RED}Usage:{RESET} hotpath unuse <skill-slug> [--repo]");
        return ExitCode::FAILURE;
    };
    let in_repo = has_flag(args, "--repo");
    let Ok(roots) = skills::SkillRoots::default_local() else {
        eprintln!("{RED}Unable to resolve local skill directories.{RESET}");
        return ExitCode::FAILURE;
    };
    let repo_root = if in_repo {
        env::current_dir().ok()
    } else {
        None
    };

    match skills::unuse_skill(&roots, slug, repo_root.as_deref()) {
        Ok(removed) if removed.is_empty() => {
            println!("{DIM}Skill `{slug}` was not active in target scope.{RESET}");
            ExitCode::SUCCESS
        }
        Ok(removed) => {
            println!("Deactivated {BOLD}{slug}{RESET} ({} path(s)):", removed.len());
            for p in removed {
                println!("  {GREEN}✓{RESET} {}", p.display());
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{RED}Unuse failed:{RESET} {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_library() -> ExitCode {
    let Ok(roots) = skills::SkillRoots::default_local() else {
        eprintln!("{RED}Unable to resolve ~/.hotpath/skill-library.{RESET}");
        return ExitCode::FAILURE;
    };
    let items = skills::list_library(&roots);
    if items.is_empty() {
        println!("{DIM}Skill library (~/.hotpath/skill-library/) is empty. Run `hotpath archive unused --dry-run` to preview parking unused skills.{RESET}");
        return ExitCode::SUCCESS;
    }
    println!("\n{BOLD}HOTPATH SKILL LIBRARY{RESET}  ·  ~/.hotpath/skill-library/\n");
    for (slug, active, harnesses) in items {
        if active {
            println!(
                "  {GREEN}● active{RESET}   {:<30} {DIM}({}){RESET}",
                slug,
                harnesses.join(", ")
            );
        } else {
            println!("  {DIM}○ parked{RESET}   {:<30} {DIM}(0 tok/turn){RESET}", slug);
        }
    }
    ExitCode::SUCCESS
}

fn cmd_profile(args: &[String]) -> ExitCode {
    let Ok(roots) = skills::SkillRoots::default_local() else {
        eprintln!("{RED}Unable to resolve ~/.hotpath.{RESET}");
        return ExitCode::FAILURE;
    };
    let sub = args.first().map(String::as_str).unwrap_or("list");
    match sub {
        "list" => {
            let store = skills::load_profiles(&roots);
            if store.profiles.is_empty() {
                println!("{DIM}No profiles saved yet. Create one with:{RESET} {CYAN}hotpath profile create writing personal-writing-voice ai-detector-eval{RESET}");
                return ExitCode::SUCCESS;
            }
            println!("\n{BOLD}HOTPATH SKILL PROFILES{RESET}  ·  ~/.hotpath/profiles.json\n");
            for (name, list) in store.profiles {
                println!("  {CYAN}{:<16}{RESET} {}", name, list.join(", "));
            }
            ExitCode::SUCCESS
        }
        "create" => {
            let Some(name) = args.get(1) else {
                eprintln!("{RED}Usage:{RESET} hotpath profile create <name> <skill1> [skill2 ...]");
                return ExitCode::FAILURE;
            };
            let list: Vec<String> = args
                .iter()
                .skip(2)
                .filter(|a| !a.starts_with('-'))
                .cloned()
                .collect();
            if list.is_empty() {
                eprintln!("{RED}Provide at least one skill slug.{RESET}");
                return ExitCode::FAILURE;
            }
            let mut store = skills::load_profiles(&roots);
            store.profiles.insert(name.clone(), list.clone());
            if let Err(e) = skills::save_profiles(&roots, &store) {
                eprintln!("{RED}Save profile failed:{RESET} {e}");
                return ExitCode::FAILURE;
            }
            println!(
                "{GREEN}✓{RESET} Saved profile {CYAN}{name}{RESET} ({} skills): {}",
                list.len(),
                list.join(", ")
            );
            ExitCode::SUCCESS
        }
        "apply" => {
            let Some(name) = args.get(1) else {
                eprintln!("{RED}Usage:{RESET} hotpath profile apply <name> [--repo] [--exclusive]");
                return ExitCode::FAILURE;
            };
            let in_repo = has_flag(args, "--repo");
            let exclusive = has_flag(args, "--exclusive");
            let repo_root = if in_repo {
                env::current_dir().ok()
            } else {
                None
            };
            match skills::apply_profile(&roots, name, repo_root.as_deref(), exclusive) {
                Ok((activated, parked)) => {
                    println!(
                        "{GREEN}✓{RESET} Applied profile {CYAN}{name}{RESET}: activated {} skill(s){}",
                        activated.len(),
                        if parked.is_empty() {
                            String::new()
                        } else {
                            format!(", parked {} other global skill(s)", parked.len())
                        }
                    );
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("{RED}Apply profile failed:{RESET} {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "delete" => {
            let Some(name) = args.get(1) else {
                eprintln!("{RED}Usage:{RESET} hotpath profile delete <name>");
                return ExitCode::FAILURE;
            };
            let mut store = skills::load_profiles(&roots);
            if store.profiles.remove(name).is_none() {
                println!("{DIM}Profile `{name}` not found.{RESET}");
                return ExitCode::SUCCESS;
            }
            if let Err(e) = skills::save_profiles(&roots, &store) {
                eprintln!("{RED}Delete profile failed:{RESET} {e}");
                return ExitCode::FAILURE;
            }
            println!("{GREEN}✓{RESET} Deleted profile {CYAN}{name}{RESET}");
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("{RED}Unknown profile subcommand:{RESET} {other} (use create|list|apply|delete)");
            ExitCode::FAILURE
        }
    }
}

fn cmd_capture(args: &[String]) -> ExitCode {
    let session_id = parse_str_flag(args, "--session");
    let override_name = parse_str_flag(args, "--name");
    let run_tests = has_flag(args, "--test");
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let Some(db_path) = default_telemetry_db_path() else {
        eprintln!("{RED}Unable to resolve ~/.hotpath/telemetry.db.{RESET}");
        return ExitCode::FAILURE;
    };

    let extracted = load_cached_invocations();
    match jobs::capture_session_to_bundle(
        &cwd,
        &db_path,
        &extracted.invocations,
        session_id,
        override_name,
        run_tests,
    ) {
        Ok(res) => {
            println!(
                "{GREEN}✓{RESET} Captured {BOLD}{} step(s){RESET} from {} session {DIM}{}{RESET}",
                res.step_count, res.provider_label, res.session_id
            );
            println!(
                "{GREEN}✓{RESET} Created {BOLD}{}{RESET}",
                res.bundle_dir.display()
            );
            println!(
                "{GREEN}✓{RESET} Baseline agent cost recorded: {YELLOW}${:.2} / run{RESET} ({} tokens)",
                res.baseline_cost_usd, res.baseline_tokens
            );
            if run_tests {
                println!(
                    "  {} bash -n syntax check",
                    if res.syntax_ok { format!("{GREEN}✓{RESET}") } else { format!("{RED}✗{RESET}") }
                );
                println!(
                    "  {} smoke test fixture",
                    if res.smoke_ok { format!("{GREEN}✓{RESET}") } else { format!("{RED}✗{RESET}") }
                );
            }
            println!(
                "\n{DIM}Next:{RESET}  {CYAN}hotpath run {slug}{RESET}   ·   {CYAN}hotpath schedule {slug} --cron \"0 9 * * 1-5\"{RESET}",
                slug = res.slug
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{RED}Capture failed:{RESET} {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_run(args: &[String]) -> ExitCode {
    let Some(slug) = args.iter().find(|a| !a.starts_with('-')) else {
        eprintln!("{RED}Usage:{RESET} hotpath run <slug> [-- <args...>]");
        return ExitCode::FAILURE;
    };
    let extra_args: Vec<String> = match args.iter().position(|a| a == "--") {
        Some(idx) => args[idx + 1..].to_vec(),
        None => Vec::new(),
    };
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let Some(db_path) = default_telemetry_db_path() else {
        eprintln!("{RED}Unable to resolve ~/.hotpath/telemetry.db.{RESET}");
        return ExitCode::FAILURE;
    };

    match jobs::run_graduated_job(&db_path, &cwd, slug, &extra_args) {
        Ok(res) => {
            if !res.stdout.is_empty() {
                print!("{}", res.stdout);
            }
            if res.success {
                println!(
                    "{GREEN}✓{RESET} {BOLD}{}{RESET} completed in {:.2}s · {CYAN}0 tokens · $0.00{RESET} {DIM}(saved ~${:.2} · {} tok avoided){RESET}",
                    res.slug,
                    res.duration_ms as f64 / 1000.0,
                    res.avoided_cost_usd,
                    res.avoided_tokens
                );
                ExitCode::SUCCESS
            } else {
                eprintln!(
                    "{RED}✗{RESET} {BOLD}{}{RESET} failed (exit {}) — marked {YELLOW}needs_repair{RESET}",
                    res.slug, res.exit_code
                );
                if let Some(err) = res.stderr_excerpt {
                    eprintln!("{DIM}{err}{RESET}");
                }
                eprintln!(
                    "\n{DIM}Next:{RESET}  {CYAN}hotpath repair {}{RESET}",
                    res.slug
                );
                ExitCode::FAILURE
            }
        }
        Err(e) => {
            eprintln!("{RED}Run failed:{RESET} {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_schedule(args: &[String]) -> ExitCode {
    let Some(slug) = args.iter().find(|a| !a.starts_with('-')) else {
        eprintln!("{RED}Usage:{RESET} hotpath schedule <slug> --cron \"0 9 * * 1-5\" [--dry-run] [--disable]");
        return ExitCode::FAILURE;
    };
    let Some(db_path) = default_telemetry_db_path() else {
        eprintln!("{RED}Unable to resolve ~/.hotpath/telemetry.db.{RESET}");
        return ExitCode::FAILURE;
    };

    if has_flag(args, "--disable") {
        return match jobs::disable_job_schedule(&db_path, slug) {
            Ok(()) => {
                println!("{GREEN}✓{RESET} Disabled schedule and paused {BOLD}{slug}{RESET}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{RED}Disable schedule failed:{RESET} {e}");
                ExitCode::FAILURE
            }
        };
    }

    let Some(cron) = parse_str_flag(args, "--cron") else {
        eprintln!("{RED}Missing --cron expression.{RESET} Example: hotpath schedule {slug} --cron \"0 9 * * 1-5\"");
        return ExitCode::FAILURE;
    };
    let dry_run = has_flag(args, "--dry-run");
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

    match jobs::schedule_graduated_job(&db_path, &cwd, slug, cron, dry_run) {
        Ok(res) => {
            if res.dry_run {
                println!(
                    "{YELLOW}[dry-run]{RESET} Schedule preview for {BOLD}{}{RESET} ({}):\n\n{}",
                    res.slug, res.label, res.preview
                );
            } else {
                println!(
                    "{GREEN}✓{RESET} Scheduled {BOLD}{}{RESET} ({}) via native OS timer",
                    res.slug, res.label
                );
                for p in res.artifact_paths {
                    println!("  {DIM}→ {}{RESET}", p.display());
                }
                println!(
                    "{GREEN}✓{RESET} Estimated ongoing cost: {CYAN}$0.00 / run (0 tokens){RESET}"
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{RED}Schedule failed:{RESET} {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_repair(args: &[String]) -> ExitCode {
    let Some(slug) = args.iter().find(|a| !a.starts_with('-')) else {
        eprintln!("{RED}Usage:{RESET} hotpath repair <slug> [--resume]");
        return ExitCode::FAILURE;
    };
    let Some(db_path) = default_telemetry_db_path() else {
        eprintln!("{RED}Unable to resolve ~/.hotpath/telemetry.db.{RESET}");
        return ExitCode::FAILURE;
    };

    if has_flag(args, "--resume") {
        return match jobs::resume_repaired_job(&db_path, slug) {
            Ok(()) => {
                println!(
                    "{GREEN}✓{RESET} Smoke test passed — {BOLD}{slug}{RESET} is back to {GREEN}healthy{RESET} ($0.00 runs resumed)"
                );
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{RED}Resume failed:{RESET} {e}");
                ExitCode::FAILURE
            }
        };
    }

    match jobs::build_repair_prompt(&db_path, slug) {
        Ok(prompt) => {
            println!("{prompt}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{RED}Repair failed:{RESET} {e}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || has_flag(&args, "-h") || has_flag(&args, "--help") {
        print_help();
        return ExitCode::SUCCESS;
    }
    if has_flag(&args, "-v") || has_flag(&args, "--version") {
        println!("hotpath {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    match args[0].as_str() {
        "init" => cmd_init(&args[1..]),
        "report" => cmd_report(&args[1..]),
        "capture" => cmd_capture(&args[1..]),
        "run" => cmd_run(&args[1..]),
        "schedule" => cmd_schedule(&args[1..]),
        "repair" => cmd_repair(&args[1..]),
        "promote" => cmd_promote(&args[1..]),
        "sync" => cmd_sync(&args[1..]),
        "prune" => cmd_prune(&args[1..]),
        "wrap" => cmd_wrap(&args[1..]),
        "archive" => cmd_archive(&args[1..]),
        "use" => cmd_use(&args[1..]),
        "unuse" => cmd_unuse(&args[1..]),
        "library" => cmd_library(),
        "profile" => cmd_profile(&args[1..]),
        other => {
            eprintln!("{RED}Unknown command:{RESET} {other}\n");
            print_help();
            ExitCode::FAILURE
        }
    }
}
