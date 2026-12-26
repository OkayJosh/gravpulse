use chrono::{Datelike, Local};

use crate::application::dto::TelemetrySnapshotDto;
use crate::domain::aggregator::TelemetryAggregator;
use crate::domain::pricing::PricingCatalog;
use crate::domain::repository::{ConversationRepository, DomainError};
use crate::domain::value_objects::{MonthKey, Provider};

/// Application use case: load local conversation records and build a telemetry snapshot.
pub struct GetTelemetrySnapshotUseCase<'a, R: ConversationRepository> {
    repository: &'a R,
}

impl<'a, R: ConversationRepository> GetTelemetrySnapshotUseCase<'a, R> {
    pub fn new(repository: &'a R) -> Self {
        Self { repository }
    }

    pub fn execute(
        &self,
        reference_month: Option<MonthKey>,
        provider_filter: Option<Provider>,
    ) -> Result<TelemetrySnapshotDto, DomainError> {
        let empty = PricingCatalog::default();
        self.execute_with_pricing(reference_month, provider_filter, &empty)
    }

    pub fn execute_with_pricing(
        &self,
        reference_month: Option<MonthKey>,
        provider_filter: Option<Provider>,
        pricing_catalog: &PricingCatalog,
    ) -> Result<TelemetrySnapshotDto, DomainError> {
        let records = self.repository.load_all_calls()?;
        let month = reference_month.unwrap_or_else(|| {
            let now = Local::now();
            MonthKey::new(now.year(), now.month()).expect("valid local calendar month")
        });
        let snapshot = TelemetryAggregator::aggregate_with_options(
            records,
            month,
            provider_filter,
            pricing_catalog,
        );
        Ok(snapshot.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::ApiCallRecord;
    use crate::domain::value_objects::{ModelId, RequestId, TokenCount};

    struct InMemoryRepo(Vec<ApiCallRecord>);

    impl ConversationRepository for InMemoryRepo {
        fn load_all_calls(&self) -> Result<Vec<ApiCallRecord>, DomainError> {
            Ok(self.0.clone())
        }
    }

    #[test]
    fn use_case_maps_domain_aggregate_to_dto() {
        let repo = InMemoryRepo(vec![
            ApiCallRecord {
                provider: Provider::Antigravity,
                request_id: RequestId::new("req-1"),
                session_id: Some("s1".to_string()),
                project: Some("gravpulse".to_string()),
                model_id: ModelId::new("gemini-3.8-flash-tiered"),
                month: MonthKey::new(2026, 10).unwrap(),
                input_uncached: TokenCount::new(100_000),
                input_cached: TokenCount::new(900_000),
                output_total: TokenCount::new(20_000),
                reasoning_tokens: TokenCount::ZERO,
            },
            ApiCallRecord {
                provider: Provider::Antigravity,
                request_id: RequestId::new("req-2"),
                session_id: Some("s2".to_string()),
                project: Some("gravpulse".to_string()),
                model_id: ModelId::new("gemini-4-neon"),
                month: MonthKey::new(2026, 11).unwrap(),
                input_uncached: TokenCount::new(200_000),
                input_cached: TokenCount::new(1_800_000),
                output_total: TokenCount::new(50_000),
                reasoning_tokens: TokenCount::ZERO,
            },
            ApiCallRecord {
                provider: Provider::Claude,
                request_id: RequestId::new("claude:m1"),
                session_id: Some("c1".to_string()),
                project: Some("scarlet".to_string()),
                model_id: ModelId::new("claude-sonnet-5-6"),
                month: MonthKey::new(2026, 11).unwrap(),
                input_uncached: TokenCount::new(50_000),
                input_cached: TokenCount::new(450_000),
                output_total: TokenCount::new(10_000),
                reasoning_tokens: TokenCount::ZERO,
            },
        ]);

        let uc = GetTelemetrySnapshotUseCase::new(&repo);
        let dto = uc
            .execute(Some(MonthKey::new(2026, 11).unwrap()), None)
            .unwrap();

        assert_eq!(dto.current_month, "2026-11");
        assert_eq!(dto.previous_month, "2026-10");
        assert_eq!(dto.total_calls, 2);
        assert_eq!(dto.input_comparison.current_tokens, 2_500_000);
        assert_eq!(dto.input_comparison.previous_tokens, 1_000_000);
        assert_eq!(dto.model_shares.len(), 2);
        assert_eq!(dto.model_shares[0].slug, "gemini-4-neon");
        assert_eq!(dto.providers.len(), 4);

        let claude_only = uc
            .execute(
                Some(MonthKey::new(2026, 11).unwrap()),
                Some(Provider::Claude),
            )
            .unwrap();
        assert_eq!(claude_only.active_provider.as_deref(), Some("claude"));
        assert_eq!(claude_only.total_calls, 1);
        assert_eq!(claude_only.model_shares[0].slug, "claude-sonnet");
    }
}
