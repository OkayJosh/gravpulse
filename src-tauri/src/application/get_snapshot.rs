use chrono::{Datelike, Local};

use crate::application::dto::TelemetrySnapshotDto;
use crate::domain::aggregator::TelemetryAggregator;
use crate::domain::repository::{ConversationRepository, DomainError};
use crate::domain::value_objects::MonthKey;

/// Application use case: load local conversation records and build a telemetry snapshot.
pub struct GetTelemetrySnapshotUseCase<'a, R: ConversationRepository> {
    repository: &'a R,
}

impl<'a, R: ConversationRepository> GetTelemetrySnapshotUseCase<'a, R> {
    pub fn new(repository: &'a R) -> Self {
        Self { repository }
    }

    pub fn execute(&self, reference_month: Option<MonthKey>) -> Result<TelemetrySnapshotDto, DomainError> {
        let records = self.repository.load_all_calls()?;
        let month = reference_month.unwrap_or_else(|| {
            let now = Local::now();
            MonthKey::new(now.year(), now.month()).expect("valid local calendar month")
        });
        let snapshot = TelemetryAggregator::aggregate(records, month);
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
                request_id: RequestId::new("req-1"),
                model_id: ModelId::new("gemini-3.8-flash-tiered"),
                month: MonthKey::new(2026, 10).unwrap(),
                input_uncached: TokenCount::new(100_000),
                input_cached: TokenCount::new(900_000),
                output_total: TokenCount::new(20_000),
            },
            ApiCallRecord {
                request_id: RequestId::new("req-2"),
                model_id: ModelId::new("gemini-4-neon"),
                month: MonthKey::new(2026, 11).unwrap(),
                input_uncached: TokenCount::new(200_000),
                input_cached: TokenCount::new(1_800_000),
                output_total: TokenCount::new(50_000),
            },
        ]);

        let uc = GetTelemetrySnapshotUseCase::new(&repo);
        let dto = uc.execute(Some(MonthKey::new(2026, 11).unwrap())).unwrap();

        assert_eq!(dto.current_month, "2026-11");
        assert_eq!(dto.previous_month, "2026-10");
        assert_eq!(dto.total_calls, 2);
        assert_eq!(dto.input_comparison.current_tokens, 2_000_000);
        assert_eq!(dto.input_comparison.previous_tokens, 1_000_000);
        assert_eq!(dto.model_shares.len(), 2);
        assert_eq!(dto.model_shares[0].slug, "gemini-4-neon");
    }
}
