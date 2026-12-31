pub mod clusterer;
pub mod entities;
pub mod extractor;
pub mod manifest_scanner;
pub mod redactor;
pub mod store;

use std::path::Path;

use chrono::{Duration, Utc};

use crate::hotpath::clusterer::cluster_hot_paths;
use crate::hotpath::entities::{
    GraduatedJobSummary, HotPathReport, ToolInvocation, ToolKind, ToolPolicy,
};
use crate::hotpath::manifest_scanner::scan_installed_tools;

/// Builds a complete local-first HotPathReport from redacted tool invocations and
/// local harness manifests (without persisted graduated jobs).
pub fn build_hotpath_report(
    invocations: &[ToolInvocation],
    total_redacted_secrets: usize,
    window_days: u32,
    min_cluster_runs: u64,
    repo_root: Option<&Path>,
) -> HotPathReport {
    build_hotpath_report_with_jobs(
        invocations,
        total_redacted_secrets,
        window_days,
        min_cluster_runs,
        repo_root,
        Vec::new(),
    )
}

/// Builds a complete local-first HotPathReport including graduated zero-token jobs
/// and cumulative avoided spend/tokens.
pub fn build_hotpath_report_with_jobs(
    invocations: &[ToolInvocation],
    total_redacted_secrets: usize,
    window_days: u32,
    min_cluster_runs: u64,
    repo_root: Option<&Path>,
    graduated_jobs: Vec<GraduatedJobSummary>,
) -> HotPathReport {
    let cutoff = Utc::now() - Duration::days(i64::from(window_days));
    let filtered: Vec<ToolInvocation> = invocations
        .iter()
        .filter(|inv| inv.timestamp.is_none_or(|ts| ts >= cutoff))
        .cloned()
        .collect();

    let total_tool_invocations = filtered.len() as u64;
    let total_shell_invocations = filtered
        .iter()
        .filter(|i| i.tool_kind == ToolKind::Shell)
        .count() as u64;

    let hot_paths = cluster_hot_paths(&filtered, min_cluster_runs, window_days);
    let installed_tools = scan_installed_tools(repo_root, &filtered);

    let dead_tool_count = installed_tools
        .iter()
        .filter(|t| t.policy == ToolPolicy::Prune && !t.already_deferred)
        .count();
    let reclaimable_tokens_per_turn: u64 = installed_tools
        .iter()
        .filter(|t| t.policy == ToolPolicy::Prune && !t.already_deferred)
        .map(|t| t.schema_token_tax)
        .sum();

    // Conservative monthly prompt savings estimate: ~1,000 agent turns/month at ~$3/1M input tokens.
    let estimated_monthly_prompt_savings_usd =
        (reclaimable_tokens_per_turn as f64 * 1000.0 / 1_000_000.0) * 3.0;

    let total_zero_token_runs: u64 = graduated_jobs.iter().map(|j| j.successful_runs).sum();
    let total_avoided_cost_usd: f64 = (graduated_jobs
        .iter()
        .map(|j| j.total_avoided_cost_usd)
        .sum::<f64>()
        * 100.0)
        .round()
        / 100.0;
    let total_avoided_tokens: u64 = graduated_jobs.iter().map(|j| j.total_avoided_tokens).sum();

    HotPathReport {
        window_days,
        total_tool_invocations,
        total_shell_invocations,
        total_redacted_secrets,
        hot_paths,
        installed_tools,
        dead_tool_count,
        reclaimable_tokens_per_turn,
        estimated_monthly_prompt_savings_usd,
        graduated_jobs,
        total_zero_token_runs,
        total_avoided_cost_usd,
        total_avoided_tokens,
    }
}
