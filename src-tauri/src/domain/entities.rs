use crate::domain::value_objects::{
    ModelFamily, ModelId, MonthKey, RequestId, SharePercent, TokenCount, UsdAmount,
};

/// A single deduplicable LLM API call recorded in a local conversation database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiCallRecord {
    pub request_id: Option<RequestId>,
    pub model_id: ModelId,
    pub month: MonthKey,
    pub input_uncached: TokenCount,
    pub input_cached: TokenCount,
    pub output_total: TokenCount,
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
    /// Percentage delta `(current - previous) / previous * 100.0`, or `None` if `previous == 0`.
    pub delta_percent: Option<f64>,
}

/// Breakdown of a model family relative to total tokens and total API calls.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelShare {
    pub family: ModelFamily,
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
}

/// Root aggregate representing the complete telemetry snapshot rendered by the UI.
#[derive(Debug, Clone, PartialEq)]
pub struct TelemetrySnapshot {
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
}
