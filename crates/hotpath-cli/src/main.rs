mod promote;
mod prune;
mod sync;
mod web;
mod wrap;

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use gravpulse_core::hotpath::build_hotpath_report;
use gravpulse_core::hotpath::entities::ToolPolicy;
use gravpulse_core::hotpath::extractor::{extract_all_local_invocations, ExtractionOutput};
use gravpulse_core::hotpath::manifest_scanner::{default_hotpath_dir, detect_local_harnesses};
use gravpulse_core::hotpath::store::{default_telemetry_db_path, sync_and_load_local_invocations};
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
    println!("  report    Display Top Hot Paths & Dead-Weight MCP Tools (add --web for 127.0.0.1 UI)");
    println!("  promote   Compile a recurring cluster into .hotpath/skills/<slug>/ bundle");
    println!("  sync      Project .hotpath/skills/ across .claude/skills, .cursor/skills, .agents/skills");
    println!("  prune     Audit unused MCP tools/skills (--dry-run or --apply to defer_loading)");
    println!("  wrap      Transparent stdio JSON-RPC MCP proxy (`hotpath wrap --name srv -- <cmd>`)\n");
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
    let report = build_hotpath_report(
        &extracted.invocations,
        extracted.redacted_secrets,
        days,
        min_runs,
        cwd.as_deref(),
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
    let report = build_hotpath_report(
        &extracted.invocations,
        extracted.redacted_secrets,
        days,
        2,
        Some(&cwd),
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
                "\n{DIM}Next:{RESET}  {CYAN}hotpath sync --targets claude,cursor,agents{RESET}"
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
    let report = build_hotpath_report(
        &extracted.invocations,
        extracted.redacted_secrets,
        days,
        2,
        cwd.as_deref(),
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
        "promote" => cmd_promote(&args[1..]),
        "sync" => cmd_sync(&args[1..]),
        "prune" => cmd_prune(&args[1..]),
        "wrap" => cmd_wrap(&args[1..]),
        other => {
            eprintln!("{RED}Unknown command:{RESET} {other}\n");
            print_help();
            ExitCode::FAILURE
        }
    }
}
