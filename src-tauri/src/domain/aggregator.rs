use std::collections::{BTreeMap, HashSet};

use crate::domain::entities::{ApiCallRecord, ModelShare, MonthlyComparison, TelemetrySnapshot};
use crate::domain::pricing::PricingCalculator;
use crate::domain::value_objects::{
    ModelFamily, MonthKey, RequestId, SharePercent, TokenCount, UsdAmount,
};

#[derive(Default)]
struct FamilyAccumulator {
    calls: u64,
    input_uncached: TokenCount,
    input_cached: TokenCount,
    output_total: TokenCount,
}

/// Pure domain service that deduplicates forked calls and builds a `TelemetrySnapshot`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TelemetryAggregator;

impl TelemetryAggregator {
    pub fn aggregate(
        records: impl IntoIterator<Item = ApiCallRecord>,
        reference_month: MonthKey,
    ) -> TelemetrySnapshot {
        let mut seen_ids: HashSet<RequestId> = HashSet::new();
        let mut deduplicated_calls: u64 = 0;

        let mut total_calls: u64 = 0;
        let mut total_input_uncached = TokenCount::ZERO;
        let mut total_input_cached = TokenCount::ZERO;
        let mut total_output = TokenCount::ZERO;

        let previous_month = reference_month.previous();
        let mut cur_in_uncached = TokenCount::ZERO;
        let mut cur_in_cached = TokenCount::ZERO;
        let mut prev_in = TokenCount::ZERO;
        let mut cur_out = TokenCount::ZERO;
        let mut prev_out = TokenCount::ZERO;

        let mut by_family: BTreeMap<ModelFamily, FamilyAccumulator> = BTreeMap::new();

        for rec in records {
            if let Some(ref req_id) = rec.request_id {
                if !seen_ids.insert(req_id.clone()) {
                    deduplicated_calls += 1;
                    continue;
                }
            }

            total_calls += 1;
            total_input_uncached = total_input_uncached + rec.input_uncached;
            total_input_cached = total_input_cached + rec.input_cached;
            total_output = total_output + rec.output_total;

            if rec.month == reference_month {
                cur_in_uncached = cur_in_uncached + rec.input_uncached;
                cur_in_cached = cur_in_cached + rec.input_cached;
                cur_out = cur_out + rec.output_total;
            } else if rec.month == previous_month {
                prev_in = prev_in + rec.total_input();
                prev_out = prev_out + rec.output_total;
            }

            let family = rec.model_id.family();
            let entry = by_family.entry(family).or_default();
            entry.calls += 1;
            entry.input_uncached = entry.input_uncached + rec.input_uncached;
            entry.input_cached = entry.input_cached + rec.input_cached;
            entry.output_total = entry.output_total + rec.output_total;
        }

        let total_input = total_input_uncached + total_input_cached;
        let total_tokens = total_input + total_output;
        let cache_hit_percent =
            SharePercent::from_ratio(total_input_cached.value(), total_input.value());

        let mut estimated_cost = UsdAmount::ZERO;
        let mut post_intro_cost = UsdAmount::ZERO;
        let mut model_shares: Vec<ModelShare> = by_family
            .into_iter()
            .map(|(family, acc)| {
                let input_total = acc.input_uncached + acc.input_cached;
                let family_tokens = input_total + acc.output_total;
                let cur_cost = PricingCalculator::calculate_current(
                    family,
                    acc.input_uncached,
                    acc.input_cached,
                    acc.output_total,
                );
                let post_cost = PricingCalculator::calculate_post_intro(
                    family,
                    acc.input_uncached,
                    acc.input_cached,
                    acc.output_total,
                );
                estimated_cost = estimated_cost + cur_cost;
                post_intro_cost = post_intro_cost + post_cost;

                ModelShare {
                    family,
                    calls: acc.calls,
                    call_share: SharePercent::from_ratio(acc.calls, total_calls),
                    input_uncached: acc.input_uncached,
                    input_cached: acc.input_cached,
                    input_total,
                    output_total: acc.output_total,
                    total_tokens: family_tokens,
                    token_share: SharePercent::from_ratio(
                        family_tokens.value(),
                        total_tokens.value(),
                    ),
                    estimated_cost: cur_cost,
                    post_intro_cost: post_cost,
                }
            })
            .collect();

        // Sort descending by total token share for clean concentric ring ordering.
        model_shares.sort_by(|a, b| b.total_tokens.cmp(&a.total_tokens));

        let cur_in_total = cur_in_uncached + cur_in_cached;
        let input_comparison = MonthlyComparison {
            current_month: reference_month,
            previous_month,
            current_tokens: cur_in_total,
            previous_tokens: prev_in,
            current_uncached: cur_in_uncached,
            current_cached: cur_in_cached,
            delta_percent: compute_delta_percent(cur_in_total.value(), prev_in.value()),
        };

        let output_comparison = MonthlyComparison {
            current_month: reference_month,
            previous_month,
            current_tokens: cur_out,
            previous_tokens: prev_out,
            current_uncached: TokenCount::ZERO,
            current_cached: TokenCount::ZERO,
            delta_percent: compute_delta_percent(cur_out.value(), prev_out.value()),
        };

        TelemetrySnapshot {
            current_month: reference_month,
            previous_month,
            total_calls,
            deduplicated_calls,
            total_tokens,
            total_input,
            total_output,
            cache_hit_percent,
            estimated_cost,
            post_intro_cost,
            input_comparison,
            output_comparison,
            model_shares,
        }
    }
}

fn compute_delta_percent(current: u64, previous: u64) -> Option<f64> {
    if previous == 0 {
        None
    } else {
        Some(((current as f64 - previous as f64) / previous as f64) * 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::value_objects::ModelId;
    use proptest::prelude::*;

    fn make_record(
        req_id: Option<&str>,
        model: &str,
        ym: &str,
        in_u: u64,
        in_c: u64,
        out: u64,
    ) -> ApiCallRecord {
        ApiCallRecord {
            request_id: req_id.and_then(RequestId::new),
            model_id: ModelId::new(model),
            month: MonthKey::parse(ym).unwrap(),
            input_uncached: TokenCount::new(in_u),
            input_cached: TokenCount::new(in_c),
            output_total: TokenCount::new(out),
        }
    }

    #[test]
    fn deduplicates_forked_requests_and_computes_monthly_deltas() {
        let records = vec![
            make_record(Some("r1"), "gemini-3.8-flash-n", "2026-10", 100, 900, 50),
            make_record(Some("r2"), "gemini-4-neon", "2026-11", 500, 3500, 200),
            // Duplicate of r2 from a forked conversation DB
            make_record(Some("r2"), "gemini-4-neon", "2026-11", 500, 3500, 200),
        ];

        let snap = TelemetryAggregator::aggregate(records, MonthKey::new(2026, 11).unwrap());

        assert_eq!(snap.total_calls, 2);
        assert_eq!(snap.deduplicated_calls, 1);
        assert_eq!(snap.input_comparison.current_tokens.value(), 4_000);
        assert_eq!(snap.input_comparison.previous_tokens.value(), 1_000);
        assert!((snap.input_comparison.delta_percent.unwrap() - 300.0).abs() < 1e-6);
        assert_eq!(snap.output_comparison.current_tokens.value(), 200);
        assert_eq!(snap.output_comparison.previous_tokens.value(), 50);
        assert!((snap.output_comparison.delta_percent.unwrap() - 300.0).abs() < 1e-6);
        assert_eq!(snap.model_shares.len(), 2);
        assert_eq!(snap.model_shares[0].family, ModelFamily::Gemini4Neon);
    }

    #[test]
    fn handles_empty_records_and_zero_previous_month() {
        let empty = TelemetryAggregator::aggregate(Vec::new(), MonthKey::new(2026, 11).unwrap());
        assert_eq!(empty.total_calls, 0);
        assert_eq!(empty.total_tokens.value(), 0);
        assert!(empty.input_comparison.delta_percent.is_none());
        assert!(empty.model_shares.is_empty());

        let only_current = TelemetryAggregator::aggregate(
            vec![make_record(None, "gemini-4-hydrogen", "2026-11", 1000, 0, 100)],
            MonthKey::new(2026, 11).unwrap(),
        );
        assert!(only_current.input_comparison.delta_percent.is_none());
        assert_eq!(only_current.total_calls, 1);
    }

    proptest! {
        #[test]
        fn conservation_and_dedup_invariants(
            calls in prop::collection::vec(
                (0u8..6, 10u32..=11, 0u64..100_000, 0u64..500_000, 0u64..50_000),
                1..50
            )
        ) {
            let models = [
                "gemini-3.8-flash-tiered",
                "gemini-3.8-flash-n",
                "gemini-4-neon",
                "gemini-4-hydrogen",
                "gemini-4-argon-trial",
                "claude-opus-5-5-medium",
            ];
            let records: Vec<ApiCallRecord> = calls.iter().enumerate().map(|(i, &(m, mo, iu, ic, out))| {
                ApiCallRecord {
                    request_id: RequestId::new(format!("req-{i}")),
                    model_id: ModelId::new(models[m as usize]),
                    month: MonthKey::new(2026, mo).unwrap(),
                    input_uncached: TokenCount::new(iu),
                    input_cached: TokenCount::new(ic),
                    output_total: TokenCount::new(out),
                }
            }).collect();

            // Duplicating every record must produce the exact same token totals.
            let mut doubled = records.clone();
            doubled.extend(records.clone());

            let ref_month = MonthKey::new(2026, 11).unwrap();
            let s1 = TelemetryAggregator::aggregate(records, ref_month);
            let s2 = TelemetryAggregator::aggregate(doubled, ref_month);

            prop_assert_eq!(s1.total_calls, s2.total_calls);
            prop_assert_eq!(s1.total_tokens, s2.total_tokens);
            prop_assert_eq!(s2.deduplicated_calls, s1.total_calls);

            let sum_model_tokens: u64 = s1.model_shares.iter().map(|m| m.total_tokens.value()).sum();
            prop_assert_eq!(sum_model_tokens, s1.total_tokens.value());

            let sum_pct: f64 = s1.model_shares.iter().map(|m| m.token_share.value()).sum();
            if s1.total_tokens.value() > 0 {
                prop_assert!((sum_pct - 100.0).abs() < 1e-6);
            }
            prop_assert!(s1.estimated_cost.value() >= 0.0);
        }
    }
}
