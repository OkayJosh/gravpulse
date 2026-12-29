use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::value_objects::Provider;

/// High-level category of a tool call executed by an AI coding agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    Shell,
    Mcp,
    Skill,
    Builtin,
}

/// A single redacted tool invocation extracted from local agent logs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolInvocation {
    pub provider: Provider,
    pub session_id: String,
    pub project: Option<String>,
    pub timestamp: Option<DateTime<Utc>>,
    pub tool_kind: ToolKind,
    pub tool_name: String,
    /// Redacted raw command or arguments summary (never contains unredacted secrets).
    pub payload_redacted: String,
    pub is_error: bool,
    pub attributed_cost_usd: f64,
    pub estimated_tokens: u64,
}

/// Recommended loading policy for an installed MCP tool or skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolPolicy {
    Eager,
    Lazy,
    Prune,
}

/// A clustered recurring ad-hoc script or command pattern ("Hot Path").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HotPathCluster {
    pub cluster_id: String,
    pub slug: String,
    pub normalized_template: String,
    pub invocations: u64,
    pub error_count: u64,
    pub retry_rate: f64,
    pub attributed_cost_usd: f64,
    pub estimated_monthly_savings_usd: f64,
    pub provider_counts: BTreeMap<String, u64>,
    pub provider_costs_usd: BTreeMap<String, f64>,
    pub parameters: Vec<String>,
    pub sample_commands: Vec<String>,
}

/// An installed MCP tool/server or skill evaluated against actual usage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstalledToolAudit {
    pub tool_name: String,
    pub server_name: String,
    pub harnesses: Vec<String>,
    pub calls_in_window: u64,
    pub schema_token_tax: u64,
    pub policy: ToolPolicy,
    pub config_path: String,
}

/// Full local-first Hotpath analysis report shared by GravPulse Desktop and `hotpath` CLI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HotPathReport {
    pub window_days: u32,
    pub total_tool_invocations: u64,
    pub total_shell_invocations: u64,
    pub total_redacted_secrets: usize,
    pub hot_paths: Vec<HotPathCluster>,
    pub installed_tools: Vec<InstalledToolAudit>,
    pub dead_tool_count: usize,
    pub reclaimable_tokens_per_turn: u64,
    pub estimated_monthly_prompt_savings_usd: f64,
}
