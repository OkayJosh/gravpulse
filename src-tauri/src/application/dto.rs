use serde::{Deserialize, Serialize};

use crate::domain::entities::{
    EfficiencyMetrics, LowCacheSession, ModelShare, MonthlyComparison, ProjectShare,
    ProviderSummary, RateSource, TelemetrySnapshot,
};

/// Serializable DTO returned to the Next.js frontend over Tauri v2 IPC.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TelemetrySnapshotDto {
    pub active_provider: Option<String>,
    pub current_month: String,
    pub current_month_label: String,
    pub previous_month: String,
    pub previous_month_label: String,
    pub total_calls: u64,
    pub deduplicated_calls: u64,
    pub total_tokens: u64,
    pub total_input: u64,
    pub total_output: u64,
    pub cache_hit_percent: f64,
    pub estimated_cost_usd: f64,
    pub post_intro_cost_usd: f64,
    pub input_comparison: MonthlyComparisonDto,
    pub output_comparison: MonthlyComparisonDto,
    pub model_shares: Vec<ModelShareDto>,
    pub providers: Vec<ProviderSummaryDto>,
    pub projects: Vec<ProjectShareDto>,
    pub efficiency: EfficiencyMetricsDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyComparisonDto {
    pub current_month_label: String,
    pub previous_month_label: String,
    pub current_tokens: u64,
    pub previous_tokens: u64,
    pub current_uncached: u64,
    pub current_cached: u64,
    pub delta_percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModelShareDto {
    pub slug: String,
    pub display_name: String,
    pub calls: u64,
    pub call_share_percent: f64,
    pub input_uncached: u64,
    pub input_cached: u64,
    pub input_total: u64,
    pub output_total: u64,
    pub total_tokens: u64,
    pub token_share_percent: f64,
    pub estimated_cost_usd: f64,
    pub post_intro_cost_usd: f64,
    pub input_per_m: f64,
    pub cached_per_m: f64,
    pub output_per_m: f64,
    pub rate_source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSummaryDto {
    pub slug: String,
    pub display_name: String,
    pub calls: u64,
    pub call_share_percent: f64,
    pub input_total: u64,
    pub output_total: u64,
    pub total_tokens: u64,
    pub token_share_percent: f64,
    pub estimated_cost_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectShareDto {
    pub name: String,
    pub calls: u64,
    pub input_total: u64,
    pub output_total: u64,
    pub reasoning_tokens: u64,
    pub total_tokens: u64,
    pub token_share_percent: f64,
    pub estimated_cost_usd: f64,
    pub providers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LowCacheSessionDto {
    pub provider: String,
    pub session_id: String,
    pub project: Option<String>,
    pub calls: u64,
    pub total_tokens: u64,
    pub cache_hit_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EfficiencyMetricsDto {
    pub cache_hit_percent: f64,
    pub cached_input: u64,
    pub uncached_input: u64,
    pub reasoning_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_ratio_percent: f64,
    pub low_cache_session_count: u64,
    pub low_cache_sessions: Vec<LowCacheSessionDto>,
}

impl From<MonthlyComparison> for MonthlyComparisonDto {
    fn from(c: MonthlyComparison) -> Self {
        Self {
            current_month_label: c.current_month.short_label(),
            previous_month_label: c.previous_month.short_label(),
            current_tokens: c.current_tokens.value(),
            previous_tokens: c.previous_tokens.value(),
            current_uncached: c.current_uncached.value(),
            current_cached: c.current_cached.value(),
            delta_percent: c.delta_percent,
        }
    }
}

impl From<ModelShare> for ModelShareDto {
    fn from(m: ModelShare) -> Self {
        let rate_source = match m.rate_source {
            RateSource::BuiltIn => "builtin",
            RateSource::CustomOverride => "override",
            RateSource::EstimatedFallback => "estimated",
        };
        Self {
            slug: m.group.slug,
            display_name: m.group.display_name,
            calls: m.calls,
            call_share_percent: (m.call_share.value() * 10.0).round() / 10.0,
            input_uncached: m.input_uncached.value(),
            input_cached: m.input_cached.value(),
            input_total: m.input_total.value(),
            output_total: m.output_total.value(),
            total_tokens: m.total_tokens.value(),
            token_share_percent: (m.token_share.value() * 10.0).round() / 10.0,
            estimated_cost_usd: m.estimated_cost.rounded_cents(),
            post_intro_cost_usd: m.post_intro_cost.rounded_cents(),
            input_per_m: m.input_per_m,
            cached_per_m: m.cached_per_m,
            output_per_m: m.output_per_m,
            rate_source: rate_source.to_string(),
        }
    }
}

impl From<ProviderSummary> for ProviderSummaryDto {
    fn from(p: ProviderSummary) -> Self {
        Self {
            slug: p.provider.slug().to_string(),
            display_name: p.provider.display_name().to_string(),
            calls: p.calls,
            call_share_percent: (p.call_share.value() * 10.0).round() / 10.0,
            input_total: p.input_total.value(),
            output_total: p.output_total.value(),
            total_tokens: p.total_tokens.value(),
            token_share_percent: (p.token_share.value() * 10.0).round() / 10.0,
            estimated_cost_usd: p.estimated_cost.rounded_cents(),
        }
    }
}

impl From<ProjectShare> for ProjectShareDto {
    fn from(p: ProjectShare) -> Self {
        Self {
            name: p.name,
            calls: p.calls,
            input_total: p.input_total.value(),
            output_total: p.output_total.value(),
            reasoning_tokens: p.reasoning_tokens.value(),
            total_tokens: p.total_tokens.value(),
            token_share_percent: (p.token_share.value() * 10.0).round() / 10.0,
            estimated_cost_usd: p.estimated_cost.rounded_cents(),
            providers: p.providers.into_iter().map(|pr| pr.slug().to_string()).collect(),
        }
    }
}

impl From<LowCacheSession> for LowCacheSessionDto {
    fn from(s: LowCacheSession) -> Self {
        Self {
            provider: s.provider.slug().to_string(),
            session_id: s.session_id,
            project: s.project,
            calls: s.calls,
            total_tokens: s.total_tokens.value(),
            cache_hit_percent: (s.cache_hit_percent.value() * 10.0).round() / 10.0,
        }
    }
}

impl From<EfficiencyMetrics> for EfficiencyMetricsDto {
    fn from(e: EfficiencyMetrics) -> Self {
        Self {
            cache_hit_percent: (e.cache_hit_percent.value() * 10.0).round() / 10.0,
            cached_input: e.cached_input.value(),
            uncached_input: e.uncached_input.value(),
            reasoning_tokens: e.reasoning_tokens.value(),
            output_tokens: e.output_tokens.value(),
            reasoning_ratio_percent: (e.reasoning_ratio_percent.value() * 10.0).round() / 10.0,
            low_cache_session_count: e.low_cache_session_count,
            low_cache_sessions: e.low_cache_sessions.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<TelemetrySnapshot> for TelemetrySnapshotDto {
    fn from(s: TelemetrySnapshot) -> Self {
        Self {
            active_provider: s.active_provider.map(|p| p.slug().to_string()),
            current_month: s.current_month.to_string(),
            current_month_label: s.current_month.short_label(),
            previous_month: s.previous_month.to_string(),
            previous_month_label: s.previous_month.short_label(),
            total_calls: s.total_calls,
            deduplicated_calls: s.deduplicated_calls,
            total_tokens: s.total_tokens.value(),
            total_input: s.total_input.value(),
            total_output: s.total_output.value(),
            cache_hit_percent: (s.cache_hit_percent.value() * 10.0).round() / 10.0,
            estimated_cost_usd: s.estimated_cost.rounded_cents(),
            post_intro_cost_usd: s.post_intro_cost.rounded_cents(),
            input_comparison: s.input_comparison.into(),
            output_comparison: s.output_comparison.into(),
            model_shares: s.model_shares.into_iter().map(Into::into).collect(),
            providers: s.provider_summaries.into_iter().map(Into::into).collect(),
            projects: s.project_shares.into_iter().map(Into::into).collect(),
            efficiency: s.efficiency.into(),
        }
    }
}
