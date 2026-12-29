use crate::domain::value_objects::{
    ModelGroup, ModelId, MonthKey, Provider, RequestId, SharePercent, TokenCount, UsdAmount,
};

/// Origin of a model's active pricing rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateSource {
    BuiltIn,
    CustomOverride,
    EstimatedFallback,
}

/// A single deduplicable LLM API call recorded in a local conversation database or log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiCallRecord {
    pub provider: Provider,
    pub request_id: Option<RequestId>,
    pub session_id: Option<String>,
    pub project: Option<String>,
    pub model_id: ModelId,
    pub month: MonthKey,
    pub input_uncached: TokenCount,
    pub input_cached: TokenCount,
    pub output_total: TokenCount,
    pub reasoning_tokens: TokenCount,
}

impl ApiCallRecord {
    pub fn total_input(&self) -> TokenCount {
        self.input_uncached + self.input_cached
    }

    pub fn total_tokens(&self) -> TokenCount {
        self.total_input() + self.output_total
    }
}

/// Month-over-month comparison for a single token metric (Input or Output).
#[derive(Debug, Clone, PartialEq)]
pub struct MonthlyComparison {
    pub current_month: MonthKey,
    pub previous_month: MonthKey,
    pub current_tokens: TokenCount,
    pub previous_tokens: TokenCount,
    pub current_uncached: TokenCount,
    pub current_cached: TokenCount,
    pub delta_percent: Option<f64>,
}

/// Breakdown of a known model family or dynamically discovered model relative to total tokens & calls.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelShare {
    pub group: ModelGroup,
    pub calls: u64,
    pub call_share: SharePercent,
    pub input_uncached: TokenCount,
    pub input_cached: TokenCount,
    pub input_total: TokenCount,
    pub output_total: TokenCount,
    pub total_tokens: TokenCount,
    pub token_share: SharePercent,
    pub estimated_cost: UsdAmount,
    pub post_intro_cost: UsdAmount,
    pub input_per_m: f64,
    pub cached_per_m: f64,
    pub output_per_m: f64,
    pub rate_source: RateSource,
}

/// Per-provider summary computed across all deduplicated local logs.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderSummary {
    pub provider: Provider,
    pub calls: u64,
    pub call_share: SharePercent,
    pub input_total: TokenCount,
    pub output_total: TokenCount,
    pub total_tokens: TokenCount,
    pub token_share: SharePercent,
    pub estimated_cost: UsdAmount,
}

/// Per-project / repository breakdown for the active view.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectShare {
    pub name: String,
    pub calls: u64,
    pub input_total: TokenCount,
    pub output_total: TokenCount,
    pub reasoning_tokens: TokenCount,
    pub total_tokens: TokenCount,
    pub token_share: SharePercent,
    pub estimated_cost: UsdAmount,
    pub providers: Vec<Provider>,
}

/// Summary of a session whose cache hit rate fell below the efficiency threshold.
#[derive(Debug, Clone, PartialEq)]
pub struct LowCacheSession {
    pub provider: Provider,
    pub session_id: String,
    pub project: Option<String>,
    pub calls: u64,
    pub total_tokens: TokenCount,
    pub cache_hit_percent: SharePercent,
}

/// Cache & reasoning efficiency lens computed over the active view.
#[derive(Debug, Clone, PartialEq)]
pub struct EfficiencyMetrics {
    pub cache_hit_percent: SharePercent,
    pub cached_input: TokenCount,
    pub uncached_input: TokenCount,
    pub reasoning_tokens: TokenCount,
    pub output_tokens: TokenCount,
    pub reasoning_ratio_percent: SharePercent,
    pub low_cache_session_count: u64,
    pub low_cache_sessions: Vec<LowCacheSession>,
}

/// Root aggregate representing the complete telemetry snapshot rendered by the UI.
#[derive(Debug, Clone, PartialEq)]
pub struct TelemetrySnapshot {
    pub active_provider: Option<Provider>,
    pub current_month: MonthKey,
    pub previous_month: MonthKey,
    pub total_calls: u64,
    pub deduplicated_calls: u64,
    pub total_tokens: TokenCount,
    pub total_input: TokenCount,
    pub total_output: TokenCount,
    pub cache_hit_percent: SharePercent,
    pub estimated_cost: UsdAmount,
    pub post_intro_cost: UsdAmount,
    pub input_comparison: MonthlyComparison,
    pub output_comparison: MonthlyComparison,
    pub model_shares: Vec<ModelShare>,
    pub provider_summaries: Vec<ProviderSummary>,
    pub project_shares: Vec<ProjectShare>,
    pub efficiency: EfficiencyMetrics,
}
