mod jobs;
mod promote;
mod prune;
mod skills;
mod sync;
mod web;
mod wrap;

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

use gravpulse_core::hotpath::{build_hotpath_report, build_hotpath_report_with_jobs};
use gravpulse_core::hotpath::entities::{HotPathReport, JobStatus, ToolPolicy};
use gravpulse_core::hotpath::extractor::{extract_all_local_invocations, ExtractionOutput};
use gravpulse_core::hotpath::manifest_scanner::{default_hotpath_dir, detect_local_harnesses};
use gravpulse_core::hotpath::store::{
    default_telemetry_db_path, get_graduated_job, load_graduated_job_summaries,
    load_job_run_history, sync_and_load_local_invocations,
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
        "{BOLD}{CYAN}hotpath{RESET} v{} — Cut AI coding bills: graduate repeat agent work to $0 jobs & prune dead MCP tax\n",
        env!("CARGO_PKG_VERSION")
    );
    println!("USAGE:");
    println!("  hotpath <command> [options]\n");
    println!("COMMANDS:");
    println!("  init      Detect local harnesses, write ~/.hotpath/config.json, and populate SQLite cache");
    println!("  report    Display Graduated Jobs, Top Hot Paths & Dead-Weight MCP Tools (--card | --out <file> | --web)");
    println!("  capture   Compile the last agent session into a tested zero-token job (--distill | --interactive)");
    println!("  run       Execute a graduated job with 0 LLM tokens (--dry-run | --<param> <val>)");
    println!("  list      List all graduated jobs, schedules, streaks, and bundle paths from any directory");
    println!("  show      Inspect a graduated job's full config, parameters, and bundle path");
    println!("  logs      Show recent run history and redacted stdout/stderr output for a job");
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
    println!("  --name <slug>      Override generated skill slug on promote/capture");
    println!("  --distill          Distill exploratory session chatter into clean parameterized steps");
    println!("  --last-session     Explicitly target the latest local agent session (default on capture)");
    println!("  --interactive      Interactively choose which captured steps to include");
    println!("  --card             Emit a compact, screenshot-ready audit summary card in `report`");
    println!("  --out <path>       Export the `report --card` graphic to an `.svg` or `.png` file");
    println!("  --targets <list>   Comma-separated sync targets (default: claude,cursor,agents)");
    println!("  --test             Run syntax & smoke test after promote/capture");
    println!("  --web              Serve local web report at http://127.0.0.1:4190");
    println!("  --port <N>         Port for --web server (default: 4190)");
    println!("  --json             Emit machine-readable JSON output");
    println!("  --dry-run          Preview run/schedule/prune without mutating state or telemetry");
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
        let cfg_path = dir.join("config.json");
        let existing_notify = jobs::load_notify_config_from(&cfg_path);
        let cfg = serde_json::json!({
            "version": env!("CARGO_PKG_VERSION"),
            "harnesses": harnesses,
            "redaction": "strict_pre_write",
            "default_window_days": days,
            "notify": existing_notify,
        });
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

const CARD_INNER_WIDTH: usize = 66;

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for nc in chars.by_ref() {
                if nc.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn card_row(styled_inner: &str) -> String {
    let visible_len = strip_ansi(styled_inner).chars().count();
    let pad = CARD_INNER_WIDTH.saturating_sub(visible_len);
    format!("{CYAN}│{RESET}{styled_inner}{}{CYAN}│{RESET}", " ".repeat(pad))
}

fn format_viral_audit_card(report: &HotPathReport, repo_label: &str) -> String {
    let monthly_loop_waste: f64 = report
        .hot_paths
        .iter()
        .take(3)
        .map(|c| c.estimated_monthly_savings_usd)
        .sum();
    let total_monthly_waste = report.estimated_monthly_prompt_savings_usd + monthly_loop_waste;
    let bar = "─".repeat(CARD_INNER_WIDTH);
    let repo_short: String = repo_label.chars().take(18).collect();

    let mut lines = Vec::with_capacity(14);
    lines.push(format!("{CYAN}╭{bar}╮{RESET}"));
    lines.push(card_row(&format!(
        " {BOLD}HOTPATH AI WASTE AUDIT{RESET}  ·  {:<18}  ·  {:>2}d window",
        repo_short, report.window_days
    )));
    lines.push(format!("{CYAN}├{bar}┤{RESET}"));
    lines.push(card_row(&format!(
        "  Dead MCP/Skill Tax : {YELLOW}-{} tok/turn{RESET} ({GREEN}-${:.2}/mo{RESET}) [{} unused]",
        report.reclaimable_tokens_per_turn,
        report.estimated_monthly_prompt_savings_usd,
        report.dead_tool_count
    )));
    lines.push(card_row(&format!(
        "  0-Token Jobs Saved : {GREEN}${:.2}{RESET} ({} runs · 0 LLM tokens)",
        report.total_avoided_cost_usd, report.total_zero_token_runs
    )));
    lines.push(card_row(&format!(
        "  Est. Monthly Waste : {RED}-${:.2}/mo{RESET} reclaimable locally",
        total_monthly_waste
    )));
    lines.push(format!("{CYAN}├{bar}┤{RESET}"));
    lines.push(card_row(&format!("  {DIM}TOP 3 REPEATED AGENT LOOPS{RESET}")));
    if report.hot_paths.is_empty() {
        lines.push(card_row(&format!(
            "  {DIM}(No repeated loops >= min-runs in this window){RESET}"
        )));
    } else {
        for (i, c) in report.hot_paths.iter().take(3).enumerate() {
            let slug: String = c.slug.chars().take(28).collect();
            lines.push(card_row(&format!(
                "  {}. {:<28} {:>4}×  retry {:>3.0}%  ${:>7.2}",
                i + 1,
                slug,
                c.invocations,
                c.retry_rate,
                c.attributed_cost_usd
            )));
        }
    }
    lines.push(format!("{CYAN}├{bar}┤{RESET}"));
    lines.push(card_row(&format!(
        "  {GREEN}100% local{RESET} · {} secrets redacted · 0 cloud uploads",
        report.total_redacted_secrets
    )));
    lines.push(card_row(&format!(
        "  {DIM}Run yours in 10s: hotpath.etentlabs.com · hotpath report --card{RESET}"
    )));
    lines.push(format!("{CYAN}╰{bar}╯{RESET}"));
    lines.join("\n")
}

fn print_viral_audit_card(report: &HotPathReport, repo_label: &str) {
    println!("\n{}\n", format_viral_audit_card(report, repo_label));
}

fn xml_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

fn render_audit_card_svg(report: &HotPathReport, repo_label: &str) -> String {
    let monthly_loop_waste: f64 = report
        .hot_paths
        .iter()
        .take(3)
        .map(|c| c.estimated_monthly_savings_usd)
        .sum();
    let total_monthly_waste = report.estimated_monthly_prompt_savings_usd + monthly_loop_waste;
    let repo_short: String = repo_label.chars().take(24).collect();
    let repo_xml = xml_escape(&repo_short);

    let mut loop_rows = String::new();
    if report.hot_paths.is_empty() {
        loop_rows.push_str(
            r##"  <text x="86" y="420" fill="#64748b" font-family="'IBM Plex Mono', 'JetBrains Mono', ui-monospace, monospace" font-size="18">(No repeated loops &gt;= min-runs in this window)</text>"##,
        );
    } else {
        for (i, c) in report.hot_paths.iter().take(3).enumerate() {
            let y = 396 + (i as u32) * 48;
            let slug_short: String = c.slug.chars().take(34).collect();
            let slug_xml = xml_escape(&slug_short);
            let bg = if i % 2 == 0 {
                format!(
                    r##"  <rect x="74" y="{}" width="1052" height="40" rx="8" fill="#0f172a" fill-opacity="0.65"/>"##,
                    y - 26
                )
            } else {
                String::new()
            };
            loop_rows.push_str(&format!(
                "{bg}\n  \
                 <text x=\"92\" y=\"{y}\" fill=\"#22d3ee\" font-family=\"'IBM Plex Mono', 'JetBrains Mono', ui-monospace, monospace\" font-size=\"17\" font-weight=\"600\">{rank}.</text>\n  \
                 <text x=\"126\" y=\"{y}\" fill=\"#f1f5f9\" font-family=\"'IBM Plex Mono', 'JetBrains Mono', ui-monospace, monospace\" font-size=\"17\">{slug_xml}</text>\n  \
                 <text x=\"760\" y=\"{y}\" text-anchor=\"end\" fill=\"#e2e8f0\" font-family=\"'IBM Plex Mono', 'JetBrains Mono', ui-monospace, monospace\" font-size=\"17\" font-weight=\"600\">{runs}×</text>\n  \
                 <text x=\"920\" y=\"{y}\" text-anchor=\"end\" fill=\"#94a3b8\" font-family=\"'IBM Plex Mono', 'JetBrains Mono', ui-monospace, monospace\" font-size=\"16\">retry {retry:.0}%</text>\n  \
                 <text x=\"1104\" y=\"{y}\" text-anchor=\"end\" fill=\"#fbbf24\" font-family=\"'IBM Plex Mono', 'JetBrains Mono', ui-monospace, monospace\" font-size=\"17\" font-weight=\"600\">${cost:.2}</text>\n",
                rank = i + 1,
                runs = c.invocations,
                retry = c.retry_rate,
                cost = c.attributed_cost_usd,
            ));
        }
    }

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="675" viewBox="0 0 1200 675">
  <defs>
    <linearGradient id="bg-grad" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#05070c"/>
      <stop offset="55%" stop-color="#070c17"/>
      <stop offset="100%" stop-color="#090d1a"/>
    </linearGradient>
    <radialGradient id="glow-cyan" cx="18%" cy="12%" r="55%">
      <stop offset="0%" stop-color="#22d3ee" stop-opacity="0.18"/>
      <stop offset="100%" stop-color="#22d3ee" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="glow-violet" cx="85%" cy="88%" r="50%">
      <stop offset="0%" stop-color="#a855f7" stop-opacity="0.16"/>
      <stop offset="100%" stop-color="#a855f7" stop-opacity="0"/>
    </radialGradient>
  </defs>

  <rect width="1200" height="675" fill="url(#bg-grad)"/>
  <rect width="1200" height="675" fill="url(#glow-cyan)"/>
  <rect width="1200" height="675" fill="url(#glow-violet)"/>

  <!-- Main Card -->
  <rect x="42" y="34" width="1116" height="607" rx="20" fill="#0b101b" stroke="#1e293b" stroke-width="1.5"/>

  <!-- Top Bar -->
  <circle cx="80" cy="74" r="6.5" fill="#f87171"/>
  <circle cx="102" cy="74" r="6.5" fill="#fbbf24"/>
  <circle cx="124" cy="74" r="6.5" fill="#34d399"/>
  <text x="152" y="80" fill="#f8fafc" font-family="'IBM Plex Mono', 'JetBrains Mono', ui-monospace, monospace" font-size="18" font-weight="700" letter-spacing="0.8">HOTPATH AI WASTE AUDIT</text>
  <text x="456" y="80" fill="#475569" font-family="'IBM Plex Mono', ui-monospace, monospace" font-size="18">·</text>
  <text x="478" y="80" fill="#22d3ee" font-family="'IBM Plex Mono', 'JetBrains Mono', ui-monospace, monospace" font-size="17" font-weight="600">{repo_xml}</text>

  <rect x="990" y="55" width="136" height="36" rx="18" fill="#0f172a" stroke="#1e293b" stroke-width="1"/>
  <text x="1058" y="79" text-anchor="middle" fill="#94a3b8" font-family="'IBM Plex Mono', ui-monospace, monospace" font-size="14" font-weight="600">{days}d window</text>
  <line x1="42" y1="108" x2="1158" y2="108" stroke="#1e293b" stroke-width="1"/>

  <!-- KPI Tile 1: Dead MCP / Skill Tax -->
  <rect x="74" y="132" width="336" height="136" rx="14" fill="#0f172a" stroke="#1e293b" stroke-width="1"/>
  <text x="98" y="164" fill="#94a3b8" font-family="'IBM Plex Mono', ui-monospace, monospace" font-size="13" font-weight="600" letter-spacing="0.8">DEAD MCP / SKILL TAX</text>
  <text x="98" y="212" fill="#fbbf24" font-family="'IBM Plex Mono', 'JetBrains Mono', ui-monospace, monospace" font-size="31" font-weight="700">-{dead_tok} tok</text>
  <text x="98" y="244" fill="#cbd5e1" font-family="'IBM Plex Mono', ui-monospace, monospace" font-size="15">per turn · <tspan fill="#34d399">-${prompt_usd:.2}/mo</tspan> · {dead_count} unused</text>

  <!-- KPI Tile 2: 0-Token Jobs Saved -->
  <rect x="432" y="132" width="336" height="136" rx="14" fill="#0f172a" stroke="#1e293b" stroke-width="1"/>
  <text x="456" y="164" fill="#94a3b8" font-family="'IBM Plex Mono', ui-monospace, monospace" font-size="13" font-weight="600" letter-spacing="0.8">0-TOKEN JOBS SAVED</text>
  <text x="456" y="212" fill="#34d399" font-family="'IBM Plex Mono', 'JetBrains Mono', ui-monospace, monospace" font-size="34" font-weight="700">${saved_usd:.2}</text>
  <text x="456" y="244" fill="#cbd5e1" font-family="'IBM Plex Mono', ui-monospace, monospace" font-size="15">{zero_runs} graduated run(s) · 0 LLM tokens</text>

  <!-- KPI Tile 3: Est. Monthly Reclaimable -->
  <rect x="790" y="132" width="336" height="136" rx="14" fill="#0f172a" stroke="#22d3ee" stroke-opacity="0.45" stroke-width="1.2"/>
  <text x="814" y="164" fill="#94a3b8" font-family="'IBM Plex Mono', ui-monospace, monospace" font-size="13" font-weight="600" letter-spacing="0.8">EST. MONTHLY WASTE</text>
  <text x="814" y="212" fill="#f87171" font-family="'IBM Plex Mono', 'JetBrains Mono', ui-monospace, monospace" font-size="34" font-weight="700">-${total_waste:.2}/mo</text>
  <text x="814" y="244" fill="#22d3ee" font-family="'IBM Plex Mono', ui-monospace, monospace" font-size="15">reclaimable 100% locally</text>

  <!-- Top 3 Repeated Agent Loops -->
  <text x="74" y="316" fill="#94a3b8" font-family="'IBM Plex Mono', ui-monospace, monospace" font-size="14" font-weight="700" letter-spacing="1.0">TOP 3 REPEATED AGENT LOOPS</text>
  <text x="760" y="316" text-anchor="end" fill="#64748b" font-family="'IBM Plex Mono', ui-monospace, monospace" font-size="13">RUNS</text>
  <text x="920" y="316" text-anchor="end" fill="#64748b" font-family="'IBM Plex Mono', ui-monospace, monospace" font-size="13">RETRY</text>
  <text x="1104" y="316" text-anchor="end" fill="#64748b" font-family="'IBM Plex Mono', ui-monospace, monospace" font-size="13">ATTRIBUTED</text>
  <line x1="74" y1="332" x2="1126" y2="332" stroke="#1e293b" stroke-width="1"/>
{loop_rows}

  <!-- Footer -->
  <line x1="42" y1="566" x2="1158" y2="566" stroke="#1e293b" stroke-width="1"/>
  <circle cx="84" cy="604" r="5" fill="#34d399"/>
  <text x="100" y="610" fill="#cbd5e1" font-family="'IBM Plex Mono', ui-monospace, monospace" font-size="15"><tspan fill="#34d399" font-weight="600">100% local</tspan> · {secrets} secrets redacted · 0 cloud uploads</text>
  <text x="1126" y="610" text-anchor="end" fill="#64748b" font-family="'IBM Plex Mono', ui-monospace, monospace" font-size="15">hotpath.etentlabs.com · <tspan fill="#22d3ee">hotpath report --card</tspan></text>
</svg>
"##,
        days = report.window_days,
        dead_tok = report.reclaimable_tokens_per_turn,
        prompt_usd = report.estimated_monthly_prompt_savings_usd,
        dead_count = report.dead_tool_count,
        saved_usd = report.total_avoided_cost_usd,
        zero_runs = report.total_zero_token_runs,
        total_waste = total_monthly_waste,
        secrets = report.total_redacted_secrets,
    )
}

fn export_audit_card_image(
    report: &HotPathReport,
    repo_label: &str,
    out_path: &Path,
) -> Result<(), String> {
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("create output directory {}: {e}", parent.display()))?;
        }
    }

    let svg = render_audit_card_svg(report, repo_label);
    let ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("svg")
        .to_ascii_lowercase();

    if ext == "svg" {
        fs::write(out_path, svg).map_err(|e| format!("write {}: {e}", out_path.display()))?;
        return Ok(());
    }

    if ext != "png" {
        return Err(format!(
            "Unsupported --out extension `.{ext}`. Use `.svg` or `.png`."
        ));
    }

    let tmp_svg = env::temp_dir().join(format!("hotpath-card-{}.svg", std::process::id()));
    fs::write(&tmp_svg, &svg).map_err(|e| format!("write temp svg: {e}"))?;

    let tmp_svg_str = tmp_svg.to_string_lossy().to_string();
    let out_str = out_path.to_string_lossy().to_string();
    let chrome_url = format!("file://{tmp_svg_str}");

    let attempts: &[(&str, Vec<String>)] = &[
        (
            "rsvg-convert",
            vec![
                "-w".into(),
                "1200".into(),
                "-h".into(),
                "675".into(),
                tmp_svg_str.clone(),
                "-o".into(),
                out_str.clone(),
            ],
        ),
        (
            "resvg",
            vec![
                "-w".into(),
                "1200".into(),
                "-h".into(),
                "675".into(),
                tmp_svg_str.clone(),
                out_str.clone(),
            ],
        ),
        (
            "magick",
            vec![
                "-background".into(),
                "#05070c".into(),
                "-density".into(),
                "192".into(),
                tmp_svg_str.clone(),
                "-resize".into(),
                "1200x675!".into(),
                out_str.clone(),
            ],
        ),
        (
            "convert",
            vec![
                "-background".into(),
                "#05070c".into(),
                "-density".into(),
                "192".into(),
                tmp_svg_str.clone(),
                "-resize".into(),
                "1200x675!".into(),
                out_str.clone(),
            ],
        ),
        (
            "inkscape",
            vec![
                tmp_svg_str.clone(),
                "--export-type=png".into(),
                format!("--export-filename={out_str}"),
                "-w".into(),
                "1200".into(),
                "-h".into(),
                "675".into(),
            ],
        ),
        (
            "google-chrome",
            vec![
                "--headless".into(),
                "--disable-gpu".into(),
                "--hide-scrollbars".into(),
                "--window-size=1200,675".into(),
                format!("--screenshot={out_str}"),
                chrome_url.clone(),
            ],
        ),
        (
            "chromium",
            vec![
                "--headless".into(),
                "--disable-gpu".into(),
                "--hide-scrollbars".into(),
                "--window-size=1200,675".into(),
                format!("--screenshot={out_str}"),
                chrome_url,
            ],
        ),
    ];

    let mut converted = false;
    for (bin, args) in attempts {
        if let Ok(output) = Command::new(bin).args(args).output() {
            if output.status.success()
                && fs::metadata(out_path).is_ok_and(|m| m.is_file() && m.len() > 0)
            {
                converted = true;
                break;
            }
        }
    }

    let _ = fs::remove_file(&tmp_svg);
    if converted {
        Ok(())
    } else {
        Err(
            "Unable to rasterize PNG (tried rsvg-convert, resvg, magick, convert, inkscape, chrome). Use `--out hotpath-audit.svg` for zero-dependency export."
                .to_string(),
        )
    }
}

fn cmd_report(args: &[String]) -> ExitCode {
    let days = parse_u32_flag(args, "--days", 14);
    let min_runs = u64::from(parse_u32_flag(args, "--min-runs", 2));
    let as_json = has_flag(args, "--json");
    let out_file = parse_str_flag(args, "--out").map(PathBuf::from);
    let as_card = has_flag(args, "--card") || out_file.is_some();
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

    if as_card {
        print_viral_audit_card(&report, repo_label);
        if let Some(ref path) = out_file {
            match export_audit_card_image(&report, repo_label, path) {
                Ok(()) => {
                    println!(
                        "{GREEN}✓{RESET} Saved shareable audit card → {BOLD}{}{RESET}",
                        path.display()
                    );
                }
                Err(e) => {
                    eprintln!("{RED}Export failed:{RESET} {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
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
        "{DIM}{:<34} {:>8} {:>16} {:>12}{RESET}",
        "TOOL / SKILL", "CALLS", "PROMPT TAX", "POLICY"
    );
    println!("{DIM}{}{RESET}", "─".repeat(74));

    for tool in report.installed_tools.iter().take(20) {
        let (policy_str, color) = if tool.already_deferred {
            ("deferred", DIM)
        } else {
            match tool.policy {
                ToolPolicy::Prune => ("→ prune", RED),
                ToolPolicy::Lazy => ("→ lazy", CYAN),
                ToolPolicy::Eager => ("eager", GREEN),
            }
        };
        let tax_label = if tool.token_tax_measured {
            format!("{} tok", tool.schema_token_tax)
        } else {
            format!("~{} tok", tool.schema_token_tax)
        };
        let name_display: String = tool.tool_name.chars().take(32).collect();
        println!(
            "{:<34} {:>8} {YELLOW}{:>16}{RESET} {color}{:>12}{RESET}",
            name_display, tool.calls_in_window, tax_label, policy_str
        );
    }

    if report.installed_tools.len() > 20 {
        println!(
            "{DIM}... +{} more installed tools{RESET}",
            report.installed_tools.len() - 20
        );
    }

    println!(
        "\n{GREEN}Reclaimed (eager unused only): -{} tokens/turn  ·  Est. savings: -${:.2}/mo{RESET}",
        report.reclaimable_tokens_per_turn, report.estimated_monthly_prompt_savings_usd
    );
    println!(
        "{DIM}Note: exact counts are measured from local MCP schemas (Antigravity lazy servers pay full schema cost only when called); `~` indicates estimate; `deferred` tools are excluded.{RESET}"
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
    let last_session = has_flag(args, "--last-session");
    let session_id = if last_session {
        None
    } else {
        parse_str_flag(args, "--session")
    };
    let override_name = parse_str_flag(args, "--name");
    let run_tests = has_flag(args, "--test");
    let distill = has_flag(args, "--distill");
    let interactive = has_flag(args, "--interactive");
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let Some(db_path) = default_telemetry_db_path() else {
        eprintln!("{RED}Unable to resolve ~/.hotpath/telemetry.db.{RESET}");
        return ExitCode::FAILURE;
    };

    let extracted = load_cached_invocations();
    let opts = jobs::CaptureOptions {
        session_id_filter: session_id,
        override_name,
        run_tests,
        distill,
        interactive,
    };
    match jobs::capture_session_to_bundle(&cwd, &db_path, &extracted.invocations, &opts) {
        Ok(res) => {
            if res.distilled && res.raw_step_count != res.step_count {
                println!(
                    "{GREEN}✓{RESET} Distilled {BOLD}{} → {} step(s){RESET} from {} session {DIM}{}{RESET}",
                    res.raw_step_count, res.step_count, res.provider_label, res.session_id
                );
            } else {
                println!(
                    "{GREEN}✓{RESET} Captured {BOLD}{} step(s){RESET} from {} session {DIM}{}{RESET}",
                    res.step_count, res.provider_label, res.session_id
                );
            }
            if res.guarded_count > 0 {
                println!(
                    "{YELLOW}!{RESET} Guarded {BOLD}{}{RESET} mutating/non-idempotent command(s) (commented out in run.sh — review before enabling)",
                    res.guarded_count
                );
            }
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
                "\n{DIM}Next:{RESET}  {CYAN}hotpath run --dry-run {slug}{RESET}   ·   {CYAN}hotpath run {slug}{RESET}   ·   {CYAN}hotpath schedule {slug} --cron \"0 9 * * 1-5\"{RESET}",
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
    let sep_idx = args.iter().position(|a| a == "--");
    let head = match sep_idx {
        Some(idx) => &args[..idx],
        None => args,
    };
    let extra_args: Vec<String> = match sep_idx {
        Some(idx) => args[idx + 1..].to_vec(),
        None => Vec::new(),
    };

    let mut dry_run = false;
    let mut slug: Option<String> = None;
    let mut param_overrides: BTreeMap<String, String> = BTreeMap::new();
    let mut i = 0;
    while i < head.len() {
        let tok = &head[i];
        if tok == "--dry-run" {
            dry_run = true;
            i += 1;
        } else if let Some(rest) = tok.strip_prefix("--") {
            if let Some((k, v)) = rest.split_once('=') {
                param_overrides.insert(k.to_string(), v.to_string());
                i += 1;
            } else if i + 1 < head.len() && !head[i + 1].starts_with("--") {
                param_overrides.insert(rest.to_string(), head[i + 1].clone());
                i += 2;
            } else {
                param_overrides.insert(rest.to_string(), "true".to_string());
                i += 1;
            }
        } else if slug.is_none() {
            slug = Some(tok.clone());
            i += 1;
        } else {
            i += 1;
        }
    }

    let Some(slug) = slug else {
        eprintln!("{RED}Usage:{RESET} hotpath run [--dry-run] <slug> [--<param> <value> ...] [-- <args...>]");
        return ExitCode::FAILURE;
    };

    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let Some(db_path) = default_telemetry_db_path() else {
        eprintln!("{RED}Unable to resolve ~/.hotpath/telemetry.db.{RESET}");
        return ExitCode::FAILURE;
    };

    let opts = jobs::RunOptions {
        dry_run,
        param_overrides,
        extra_args,
    };

    match jobs::run_graduated_job(&db_path, &cwd, &slug, &opts) {
        Ok(res) => {
            if !res.stdout.is_empty() {
                print!("{}", res.stdout);
            }
            if res.dry_run {
                if res.success {
                    println!(
                        "{YELLOW}[dry-run]{RESET} {BOLD}{}{RESET} passed in {:.2}s {DIM}(telemetry & avoided spend untouched){RESET}",
                        res.slug,
                        res.duration_ms as f64 / 1000.0
                    );
                    return ExitCode::SUCCESS;
                } else {
                    eprintln!(
                        "{RED}[dry-run] ✗{RESET} {BOLD}{}{RESET} failed (exit {}) {DIM}(telemetry untouched){RESET}",
                        res.slug, res.exit_code
                    );
                    if let Some(err) = res.stderr_excerpt {
                        eprintln!("{DIM}{err}{RESET}");
                    }
                    return ExitCode::FAILURE;
                }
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
                let notify_note = if res.notified { " · alert sent" } else { "" };
                eprintln!(
                    "{RED}✗{RESET} {BOLD}{}{RESET} failed (exit {}) — marked {YELLOW}needs_repair{RESET}{notify_note}",
                    res.slug, res.exit_code
                );
                if let Some(err) = res.stderr_excerpt {
                    eprintln!("{DIM}{err}{RESET}");
                }
                eprintln!(
                    "\n{DIM}Next:{RESET}  {CYAN}hotpath repair {}{RESET}   ·   {CYAN}hotpath logs {}{RESET}",
                    res.slug, res.slug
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

fn cmd_list(args: &[String]) -> ExitCode {
    let as_json = has_flag(args, "--json");
    let Some(db_path) = default_telemetry_db_path() else {
        eprintln!("{RED}Unable to resolve ~/.hotpath/telemetry.db.{RESET}");
        return ExitCode::FAILURE;
    };
    let summaries = match load_graduated_job_summaries(&db_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{RED}List failed:{RESET} {e}");
            return ExitCode::FAILURE;
        }
    };
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&summaries).unwrap_or_else(|_| "[]".to_string())
        );
        return ExitCode::SUCCESS;
    }
    if summaries.is_empty() {
        println!("{DIM}No graduated jobs registered yet. Run `hotpath capture --distill --test` or `hotpath promote <cluster-id>` first.{RESET}");
        return ExitCode::SUCCESS;
    }

    println!("\n{BOLD}GRADUATED HOTPATH JOBS{RESET}  ·  {} job(s)\n", summaries.len());
    println!(
        "{DIM}{:<22} {:<12} {:<15} {:>7} {:>9}  BUNDLE PATH{RESET}",
        "JOB SLUG", "STATUS", "SCHEDULE", "STREAK", "SAVED"
    );
    println!("{DIM}{}{RESET}", "─".repeat(96));
    for job in summaries {
        let (color, label) = match job.status {
            JobStatus::Healthy => (GREEN, "● healthy"),
            JobStatus::NeedsRepair => (YELLOW, "▲ repair"),
            JobStatus::Paused => (DIM, "○ paused"),
        };
        let sched = job.schedule_label.as_deref().unwrap_or("manual");
        println!(
            "{CYAN}{:<22}{RESET} {color}{:<12}{RESET} {:<15} {:>6}× {GREEN}${:>7.2}{RESET}  {DIM}{}{RESET}",
            job.slug.chars().take(20).collect::<String>(),
            label,
            sched.chars().take(14).collect::<String>(),
            job.streak_runs,
            job.total_avoided_cost_usd,
            job.bundle_dir
        );
    }
    println!();
    ExitCode::SUCCESS
}

fn cmd_show(args: &[String]) -> ExitCode {
    let Some(slug) = args.iter().find(|a| !a.starts_with('-')) else {
        eprintln!("{RED}Usage:{RESET} hotpath show <slug> [--json]");
        return ExitCode::FAILURE;
    };
    let as_json = has_flag(args, "--json");
    let Some(db_path) = default_telemetry_db_path() else {
        eprintln!("{RED}Unable to resolve ~/.hotpath/telemetry.db.{RESET}");
        return ExitCode::FAILURE;
    };
    let job = match get_graduated_job(&db_path, slug) {
        Ok(Some(j)) => j,
        Ok(None) => {
            eprintln!("{RED}Job not found:{RESET} `{slug}`. Run `hotpath list` to see all graduated jobs.");
            return ExitCode::FAILURE;
        }
        Err(e) => {
            eprintln!("{RED}Show failed:{RESET} {e}");
            return ExitCode::FAILURE;
        }
    };

    let bundle_path = PathBuf::from(&job.bundle_dir);
    let manifest = jobs::load_job_manifest(&bundle_path);
    let summary = load_graduated_job_summaries(&db_path)
        .ok()
        .and_then(|all| all.into_iter().find(|s| s.slug == job.slug));

    if as_json {
        let out = serde_json::json!({
            "job": job,
            "summary": summary,
            "manifest": manifest,
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
        return ExitCode::SUCCESS;
    }

    println!("\n{BOLD}HOTPATH JOB:{RESET} {CYAN}{}{RESET}", job.slug);
    println!("  Status      : {}", job.status.as_str());
    println!("  Bundle Dir  : {}", job.bundle_dir);
    println!("  Script      : {}", bundle_path.join("run.sh").display());
    println!(
        "  Schedule    : {}",
        job.schedule_label
            .as_deref()
            .map(|l| format!("{l} ({})", job.schedule_cron.as_deref().unwrap_or("")))
            .unwrap_or_else(|| "manual".to_string())
    );
    println!(
        "  Baseline    : ${:.2}/run ({} tokens)",
        job.baseline_cost_usd, job.baseline_tokens
    );
    if let Some(s) = summary {
        println!(
            "  Runs        : {} total · {} ok · streak {}× · ${:.2} saved",
            s.total_runs, s.successful_runs, s.streak_runs, s.total_avoided_cost_usd
        );
    }
    if let Some(last) = job.last_run_at {
        println!(
            "  Last Run    : {} (exit {})",
            last.format("%Y-%m-%d %H:%M UTC"),
            job.last_exit_code
                .map(|c| c.to_string())
                .unwrap_or_else(|| "-".to_string())
        );
    }
    if let Some(m) = manifest {
        if let Some(ef) = m.env_file {
            println!("  Env File    : {ef}");
        }
        if !m.parameters.is_empty() {
            println!("  Parameters  :");
            for p in m.parameters {
                let def = p.default.as_deref().unwrap_or("<none>");
                let req = if p.required { " [required]" } else { "" };
                println!("    --{:<18} default={def}{req}", p.name);
            }
        }
        if !m.secrets.is_empty() {
            println!("  Secrets     :");
            for s in m.secrets {
                println!(
                    "    {} ← keychain({}/{})",
                    s.env, s.keychain_service, s.keychain_account
                );
            }
        }
    }
    if let Some(err) = job.last_error_excerpt {
        println!("\n  {YELLOW}Last Error (redacted):{RESET}\n  {DIM}{err}{RESET}");
    }
    println!();
    ExitCode::SUCCESS
}

fn cmd_logs(args: &[String]) -> ExitCode {
    let Some(slug) = args.iter().find(|a| !a.starts_with('-')) else {
        eprintln!("{RED}Usage:{RESET} hotpath logs <slug> [--limit N] [--json]");
        return ExitCode::FAILURE;
    };
    let limit = parse_u32_flag(args, "--limit", 10) as usize;
    let as_json = has_flag(args, "--json");
    let Some(db_path) = default_telemetry_db_path() else {
        eprintln!("{RED}Unable to resolve ~/.hotpath/telemetry.db.{RESET}");
        return ExitCode::FAILURE;
    };

    let runs = match load_job_run_history(&db_path, slug, limit) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{RED}Logs failed:{RESET} {e}");
            return ExitCode::FAILURE;
        }
    };

    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&runs).unwrap_or_else(|_| "[]".to_string())
        );
        return ExitCode::SUCCESS;
    }

    if runs.is_empty() {
        println!("{DIM}No recorded runs for `{slug}` yet. Run `hotpath run {slug}` first.{RESET}");
        return ExitCode::SUCCESS;
    }

    println!(
        "\n{BOLD}HOTPATH LOGS:{RESET} {CYAN}{slug}{RESET}  ·  last {} run(s)\n",
        runs.len()
    );
    for run in runs {
        let icon = if run.success {
            format!("{GREEN}✓{RESET}")
        } else {
            format!("{RED}✗{RESET}")
        };
        println!(
            "{icon} {}  exit={:<3}  {:.2}s  saved=${:.2}",
            run.started_at.format("%Y-%m-%d %H:%M:%S UTC"),
            run.exit_code,
            run.duration_ms as f64 / 1000.0,
            run.avoided_cost_usd
        );
        if let Some(out) = run.stdout_excerpt {
            println!("  {DIM}stdout: {out}{RESET}");
        }
        if let Some(err) = run.stderr_excerpt {
            println!("  {YELLOW}stderr: {err}{RESET}");
        }
    }
    println!();
    ExitCode::SUCCESS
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
        "list" => cmd_list(&args[1..]),
        "show" => cmd_show(&args[1..]),
        "logs" => cmd_logs(&args[1..]),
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

#[cfg(test)]
mod tests {
    use super::*;
    use gravpulse_core::hotpath::entities::HotPathCluster;
    use std::collections::BTreeMap;

    #[test]
    fn audit_card_borders_align_across_variable_widths() {
        let report = HotPathReport {
            window_days: 14,
            total_tool_invocations: 500,
            total_shell_invocations: 120,
            total_redacted_secrets: 1896,
            hot_paths: vec![HotPathCluster {
                cluster_id: "cluster-01".to_string(),
                slug: "very-long-slug-name-exceeding-28-chars".to_string(),
                normalized_template: "gcloud logging read".to_string(),
                invocations: 31,
                error_count: 0,
                retry_rate: 0.0,
                attributed_cost_usd: 12.44,
                estimated_monthly_savings_usd: 24.88,
                provider_counts: BTreeMap::new(),
                provider_costs_usd: BTreeMap::new(),
                parameters: Vec::new(),
                sample_commands: Vec::new(),
            }],
            installed_tools: Vec::new(),
            dead_tool_count: 23,
            reclaimable_tokens_per_turn: 17259,
            estimated_monthly_prompt_savings_usd: 51.78,
            graduated_jobs: Vec::new(),
            total_zero_token_runs: 12,
            total_avoided_cost_usd: 27.72,
            total_avoided_tokens: 73_945_476,
        };

        let rendered = format_viral_audit_card(&report, "expedier-production-repo");
        for line in rendered.lines() {
            let plain = strip_ansi(line);
            assert_eq!(
                plain.chars().count(),
                CARD_INNER_WIDTH + 2,
                "misaligned audit card row: {plain}"
            );
        }
    }

    #[test]
    fn audit_card_svg_escapes_xml_and_exports_to_disk() {
        let report = HotPathReport {
            window_days: 14,
            total_tool_invocations: 100,
            total_shell_invocations: 40,
            total_redacted_secrets: 42,
            hot_paths: vec![HotPathCluster {
                cluster_id: "cluster-01".to_string(),
                slug: "check-a&b<test>".to_string(),
                normalized_template: "echo ok".to_string(),
                invocations: 7,
                error_count: 0,
                retry_rate: 0.0,
                attributed_cost_usd: 1.50,
                estimated_monthly_savings_usd: 3.00,
                provider_counts: BTreeMap::new(),
                provider_costs_usd: BTreeMap::new(),
                parameters: Vec::new(),
                sample_commands: Vec::new(),
            }],
            installed_tools: Vec::new(),
            dead_tool_count: 9,
            reclaimable_tokens_per_turn: 9600,
            estimated_monthly_prompt_savings_usd: 28.80,
            graduated_jobs: Vec::new(),
            total_zero_token_runs: 3,
            total_avoided_cost_usd: 6.93,
            total_avoided_tokens: 1_200_000,
        };

        let svg = render_audit_card_svg(&report, "repo<&>\"1\"");
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("repo&lt;&amp;&gt;&quot;1&quot;"));
        assert!(svg.contains("check-a&amp;b&lt;test&gt;"));
        assert!(svg.contains("-9600 tok"));
        assert!(svg.contains("$6.93"));
        assert!(svg.contains("42 secrets redacted"));

        let tmp = tempfile::TempDir::new().unwrap();
        let out_svg = tmp.path().join("nested").join("audit-card.svg");
        export_audit_card_image(&report, "expedier", &out_svg).unwrap();
        assert!(out_svg.is_file());
        let saved = fs::read_to_string(&out_svg).unwrap();
        assert!(saved.contains("HOTPATH AI WASTE AUDIT"));
    }
}
