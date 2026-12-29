use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::domain::entities::{
    ApiCallRecord, EfficiencyMetrics, LowCacheSession, ModelShare, MonthlyComparison, ProjectShare,
    ProviderSummary, TelemetrySnapshot,
};
use crate::domain::pricing::{PricingCalculator, PricingCatalog};
use crate::domain::value_objects::{
    ModelGroup, MonthKey, Provider, RequestId, SharePercent, TokenCount, UsdAmount,
};

#[derive(Default)]
struct ModelAccumulator {
    calls: u64,
    input_uncached: TokenCount,
    input_cached: TokenCount,
    output_total: TokenCount,
}

#[derive(Default)]
struct ProviderAccumulator {
    calls: u64,
    input_uncached: TokenCount,
    input_cached: TokenCount,
    output_total: TokenCount,
    estimated_cost: UsdAmount,
}

#[derive(Default)]
struct ProjectAccumulator {
    calls: u64,
    input_uncached: TokenCount,
    input_cached: TokenCount,
    output_total: TokenCount,
    reasoning_tokens: TokenCount,
    estimated_cost: UsdAmount,
    providers: BTreeSet<Provider>,
}

struct SessionAccumulator {
    project: Option<String>,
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
        let empty = PricingCatalog::default();
        Self::aggregate_with_options(records, reference_month, None, &empty)
    }

    pub fn aggregate_with_filter(
        records: impl IntoIterator<Item = ApiCallRecord>,
        reference_month: MonthKey,
        provider_filter: Option<Provider>,
    ) -> TelemetrySnapshot {
        let empty = PricingCatalog::default();
        Self::aggregate_with_options(records, reference_month, provider_filter, &empty)
    }

    pub fn aggregate_with_options(
        records: impl IntoIterator<Item = ApiCallRecord>,
        reference_month: MonthKey,
        provider_filter: Option<Provider>,
        pricing_catalog: &PricingCatalog,
    ) -> TelemetrySnapshot {
        let mut seen_ids: HashSet<RequestId> = HashSet::new();
        let mut deduplicated_calls: u64 = 0;

        let mut by_provider: BTreeMap<Provider, ProviderAccumulator> = BTreeMap::new();
        let mut all_calls: u64 = 0;
        let mut all_tokens = TokenCount::ZERO;

        let mut total_calls: u64 = 0;
        let mut total_input_uncached = TokenCount::ZERO;
        let mut total_input_cached = TokenCount::ZERO;
        let mut total_output = TokenCount::ZERO;
        let mut total_reasoning = TokenCount::ZERO;

        let previous_month = reference_month.previous();
        let mut cur_in_uncached = TokenCount::ZERO;
        let mut cur_in_cached = TokenCount::ZERO;
        let mut prev_in = TokenCount::ZERO;
        let mut cur_out = TokenCount::ZERO;
        let mut prev_out = TokenCount::ZERO;

        let mut by_model: BTreeMap<ModelGroup, ModelAccumulator> = BTreeMap::new();
        let mut by_project: BTreeMap<String, ProjectAccumulator> = BTreeMap::new();
        let mut by_session: BTreeMap<(Provider, String), SessionAccumulator> = BTreeMap::new();

        for rec in records {
            if let Some(ref req_id) = rec.request_id {
                if !seen_ids.insert(req_id.clone()) {
                    if rec.month == reference_month {
                        deduplicated_calls += 1;
                    }
                    continue;
                }
            }

            if rec.month == previous_month {
                if provider_filter.is_none_or(|filter| rec.provider == filter) {
                    prev_in = prev_in + rec.total_input();
                    prev_out = prev_out + rec.output_total;
                }
                continue;
            }
            if rec.month != reference_month {
                continue;
            }

            let group = rec.model_id.group();
            let rec_cost = PricingCalculator::resolve_current_rate(&group, pricing_catalog)
                .compute(rec.input_uncached, rec.input_cached, rec.output_total);
            let rec_tokens = rec.total_tokens();

            all_calls += 1;
            all_tokens = all_tokens + rec_tokens;
            let p_entry = by_provider.entry(rec.provider).or_default();
            p_entry.calls += 1;
            p_entry.input_uncached = p_entry.input_uncached + rec.input_uncached;
            p_entry.input_cached = p_entry.input_cached + rec.input_cached;
            p_entry.output_total = p_entry.output_total + rec.output_total;
            p_entry.estimated_cost = p_entry.estimated_cost + rec_cost;

            if let Some(filter) = provider_filter {
                if rec.provider != filter {
                    continue;
                }
            }

            total_calls += 1;
            total_input_uncached = total_input_uncached + rec.input_uncached;
            total_input_cached = total_input_cached + rec.input_cached;
            total_output = total_output + rec.output_total;
            total_reasoning = total_reasoning + rec.reasoning_tokens;

            cur_in_uncached = cur_in_uncached + rec.input_uncached;
            cur_in_cached = cur_in_cached + rec.input_cached;
            cur_out = cur_out + rec.output_total;

            let entry = by_model.entry(group).or_default();
            entry.calls += 1;
            entry.input_uncached = entry.input_uncached + rec.input_uncached;
            entry.input_cached = entry.input_cached + rec.input_cached;
            entry.output_total = entry.output_total + rec.output_total;

            let project_key = rec
                .project
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Unassigned".to_string());
            let proj = by_project.entry(project_key).or_default();
            proj.calls += 1;
            proj.input_uncached = proj.input_uncached + rec.input_uncached;
            proj.input_cached = proj.input_cached + rec.input_cached;
            proj.output_total = proj.output_total + rec.output_total;
            proj.reasoning_tokens = proj.reasoning_tokens + rec.reasoning_tokens;
            proj.estimated_cost = proj.estimated_cost + rec_cost;
            proj.providers.insert(rec.provider);

            if let Some(ref sid) = rec.session_id {
                let s_entry = by_session
                    .entry((rec.provider, sid.clone()))
                    .or_insert_with(|| SessionAccumulator {
                        project: rec.project.clone(),
                        calls: 0,
                        input_uncached: TokenCount::ZERO,
                        input_cached: TokenCount::ZERO,
                        output_total: TokenCount::ZERO,
                    });
                s_entry.calls += 1;
                s_entry.input_uncached = s_entry.input_uncached + rec.input_uncached;
                s_entry.input_cached = s_entry.input_cached + rec.input_cached;
                s_entry.output_total = s_entry.output_total + rec.output_total;
                if s_entry.project.is_none() && rec.project.is_some() {
                    s_entry.project = rec.project.clone();
                }
            }
        }

        let total_input = total_input_uncached + total_input_cached;
        let total_tokens = total_input + total_output;
        let cache_hit_percent =
            SharePercent::from_ratio(total_input_cached.value(), total_input.value());

        let mut estimated_cost = UsdAmount::ZERO;
        let mut post_intro_cost = UsdAmount::ZERO;
        let mut model_shares: Vec<ModelShare> = by_model
            .into_iter()
            .map(|(group, acc)| {
                let input_total = acc.input_uncached + acc.input_cached;
                let group_tokens = input_total + acc.output_total;
                let (cur_rate, rate_source) =
                    PricingCalculator::resolve_current_rate_with_source(&group, pricing_catalog);
                let cur_cost = cur_rate.compute(acc.input_uncached, acc.input_cached, acc.output_total);
                let post_cost = PricingCalculator::resolve_post_intro_rate(&group, pricing_catalog)
                    .compute(acc.input_uncached, acc.input_cached, acc.output_total);
                estimated_cost = estimated_cost + cur_cost;
                post_intro_cost = post_intro_cost + post_cost;

                ModelShare {
                    group,
                    calls: acc.calls,
                    call_share: SharePercent::from_ratio(acc.calls, total_calls),
                    input_uncached: acc.input_uncached,
                    input_cached: acc.input_cached,
                    input_total,
                    output_total: acc.output_total,
                    total_tokens: group_tokens,
                    token_share: SharePercent::from_ratio(
                        group_tokens.value(),
                        total_tokens.value(),
                    ),
                    estimated_cost: cur_cost,
                    post_intro_cost: post_cost,
                    input_per_m: cur_rate.input_uncached_per_m,
                    cached_per_m: cur_rate.input_cached_per_m,
                    output_per_m: cur_rate.output_per_m,
                    rate_source,
                }
            })
            .collect();

        model_shares.sort_by_key(|a| std::cmp::Reverse(a.total_tokens));

        let mut project_shares: Vec<ProjectShare> = by_project
            .into_iter()
            .map(|(name, acc)| {
                let input_total = acc.input_uncached + acc.input_cached;
                let p_tokens = input_total + acc.output_total;
                ProjectShare {
                    name,
                    calls: acc.calls,
                    input_total,
                    output_total: acc.output_total,
                    reasoning_tokens: acc.reasoning_tokens,
                    total_tokens: p_tokens,
                    token_share: SharePercent::from_ratio(p_tokens.value(), total_tokens.value()),
                    estimated_cost: acc.estimated_cost,
                    providers: acc.providers.into_iter().collect(),
                }
            })
            .collect();
        project_shares.sort_by_key(|p| std::cmp::Reverse(p.total_tokens));

        let mut low_cache_sessions: Vec<LowCacheSession> = by_session
            .into_iter()
            .filter_map(|((provider, session_id), acc)| {
                let in_tot = acc.input_uncached + acc.input_cached;
                if acc.calls < 3 || in_tot.value() < 10_000 {
                    return None;
                }
                let hit = SharePercent::from_ratio(acc.input_cached.value(), in_tot.value());
                if hit.value() < 40.0 {
                    Some(LowCacheSession {
                        provider,
                        session_id,
                        project: acc.project,
                        calls: acc.calls,
                        total_tokens: in_tot + acc.output_total,
                        cache_hit_percent: hit,
                    })
                } else {
                    None
                }
            })
            .collect();
        let low_cache_session_count = low_cache_sessions.len() as u64;
        low_cache_sessions.sort_by(|a, b| {
            a.cache_hit_percent
                .value()
                .partial_cmp(&b.cache_hit_percent.value())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        low_cache_sessions.truncate(8);

        let efficiency = EfficiencyMetrics {
            cache_hit_percent,
            cached_input: total_input_cached,
            uncached_input: total_input_uncached,
            reasoning_tokens: total_reasoning,
            output_tokens: total_output,
            reasoning_ratio_percent: SharePercent::from_ratio(
                total_reasoning.value(),
                total_output.value(),
            ),
            low_cache_session_count,
            low_cache_sessions,
        };

        let provider_summaries: Vec<ProviderSummary> = Provider::ALL
            .into_iter()
            .map(|provider| {
                let acc = by_provider.remove(&provider).unwrap_or_default();
                let input_total = acc.input_uncached + acc.input_cached;
                let p_tokens = input_total + acc.output_total;
                ProviderSummary {
                    provider,
                    calls: acc.calls,
                    call_share: SharePercent::from_ratio(acc.calls, all_calls),
                    input_total,
                    output_total: acc.output_total,
                    total_tokens: p_tokens,
                    token_share: SharePercent::from_ratio(p_tokens.value(), all_tokens.value()),
                    estimated_cost: acc.estimated_cost,
                }
            })
            .collect();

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
            active_provider: provider_filter,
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
            provider_summaries,
            project_shares,
            efficiency,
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
    use crate::domain::entities::RateSource;
    use crate::domain::value_objects::{ModelFamily, ModelId};
    use proptest::prelude::*;

    fn make_record(
        provider: Provider,
        req_id: Option<&str>,
        model: &str,
        ym: &str,
        in_u: u64,
        in_c: u64,
        out: u64,
    ) -> ApiCallRecord {
        ApiCallRecord {
            provider,
            request_id: req_id.and_then(RequestId::new),
            session_id: None,
            project: None,
            model_id: ModelId::new(model),
            month: MonthKey::parse(ym).unwrap(),
            input_uncached: TokenCount::new(in_u),
            input_cached: TokenCount::new(in_c),
            output_total: TokenCount::new(out),
            reasoning_tokens: TokenCount::ZERO,
        }
    }

    #[test]
    fn deduplicates_forked_requests_and_computes_monthly_deltas() {
        let records = vec![
            make_record(
                Provider::Antigravity,
                Some("r1"),
                "gemini-3.8-flash-n",
                "2026-10",
                100,
                900,
                50,
            ),
            make_record(
                Provider::Antigravity,
                Some("r2"),
                "gemini-4-neon",
                "2026-11",
                500,
                3500,
                200,
            ),
            make_record(
                Provider::Antigravity,
                Some("r2"),
                "gemini-4-neon",
                "2026-11",
                500,
                3500,
                200,
            ),
        ];

        let snap = TelemetryAggregator::aggregate(records.clone(), MonthKey::new(2026, 11).unwrap());

        assert_eq!(snap.total_calls, 1);
        assert_eq!(snap.total_tokens.value(), 4_200);
        assert_eq!(snap.deduplicated_calls, 1);
        assert_eq!(snap.input_comparison.current_tokens.value(), 4_000);
        assert_eq!(snap.input_comparison.previous_tokens.value(), 1_000);
        assert!((snap.input_comparison.delta_percent.unwrap() - 300.0).abs() < 1e-6);
        assert_eq!(snap.output_comparison.current_tokens.value(), 200);
        assert_eq!(snap.output_comparison.previous_tokens.value(), 50);
        assert!((snap.output_comparison.delta_percent.unwrap() - 300.0).abs() < 1e-6);
        assert_eq!(snap.model_shares.len(), 1);
        assert_eq!(snap.model_shares[0].group.family, ModelFamily::Gemini4Neon);

        let oct = TelemetryAggregator::aggregate(records, MonthKey::new(2026, 10).unwrap());
        assert_eq!(oct.total_calls, 1);
        assert_eq!(oct.total_tokens.value(), 1_050);
        assert_eq!(oct.model_shares[0].group.family, ModelFamily::Gemini38Flash);
        assert!(oct.input_comparison.delta_percent.is_none());
    }

    #[test]
    fn tracks_brand_new_unlisted_models_and_flags_estimated_rate() {
        let records = vec![
            make_record(
                Provider::Claude,
                Some("n1"),
                "claude-sonnet-6-0-20261215",
                "2026-12",
                1_000,
                2_000,
                200,
            ),
            make_record(
                Provider::Codex,
                Some("n2"),
                "gpt-6-codex-preview",
                "2026-12",
                500,
                1_500,
                100,
            ),
        ];

        let snap = TelemetryAggregator::aggregate(records, MonthKey::new(2026, 12).unwrap());
        assert_eq!(snap.model_shares.len(), 2);
        assert_eq!(snap.model_shares[0].group.slug, "claude-sonnet-6-0");
        assert_eq!(snap.model_shares[0].group.display_name, "Claude Sonnet 6.0");
        assert_eq!(snap.model_shares[0].rate_source, RateSource::EstimatedFallback);
        assert_eq!(snap.model_shares[1].group.slug, "gpt-6-codex");
        assert_eq!(snap.model_shares[1].group.display_name, "GPT-6 Codex");
        assert_eq!(snap.model_shares[1].rate_source, RateSource::EstimatedFallback);
    }

    #[test]
    fn aggregates_projects_reasoning_ratio_and_low_cache_sessions() {
        let mut records = Vec::new();
        for i in 0..3 {
            records.push(ApiCallRecord {
                provider: Provider::Codex,
                request_id: RequestId::new(format!("c-{i}")),
                session_id: Some("low-sess".to_string()),
                project: Some("toronto".to_string()),
                model_id: ModelId::new("gpt-5.4"),
                month: MonthKey::new(2026, 11).unwrap(),
                input_uncached: TokenCount::new(8_000),
                input_cached: TokenCount::new(2_000),
                output_total: TokenCount::new(500),
                reasoning_tokens: TokenCount::new(200),
            });
        }
        records.push(ApiCallRecord {
            provider: Provider::Antigravity,
            request_id: RequestId::new("a-1"),
            session_id: Some("ag-1".to_string()),
            project: Some("gravpulse".to_string()),
            model_id: ModelId::new("gemini-4-neon"),
            month: MonthKey::new(2026, 11).unwrap(),
            input_uncached: TokenCount::new(1_000),
            input_cached: TokenCount::new(9_000),
            output_total: TokenCount::new(500),
            reasoning_tokens: TokenCount::ZERO,
        });

        let snap = TelemetryAggregator::aggregate(records, MonthKey::new(2026, 11).unwrap());
        assert_eq!(snap.project_shares.len(), 2);
        assert_eq!(snap.project_shares[0].name, "toronto");
        assert_eq!(snap.project_shares[0].providers, vec![Provider::Codex]);
        assert_eq!(snap.efficiency.reasoning_tokens.value(), 600);
        assert_eq!(snap.efficiency.output_tokens.value(), 2_000);
        assert!((snap.efficiency.reasoning_ratio_percent.value() - 30.0).abs() < 1e-6);
        assert_eq!(snap.efficiency.low_cache_session_count, 1);
        assert_eq!(snap.efficiency.low_cache_sessions[0].session_id, "low-sess");
    }

    #[test]
    fn filters_active_provider_while_preserving_all_provider_summaries() {
        let records = vec![
            make_record(Provider::Antigravity, Some("a1"), "gemini-4-neon", "2026-11", 100, 900, 50),
            make_record(Provider::Claude, Some("c1"), "claude-sonnet-5-6", "2026-11", 200, 1800, 100),
            make_record(Provider::Codex, Some("o1"), "gpt-5.4", "2026-11", 500, 500, 100),
            make_record(Provider::Grok, Some("g1"), "grok-4.7", "2026-11", 400, 600, 200),
        ];

        let filtered = TelemetryAggregator::aggregate_with_filter(
            records,
            MonthKey::new(2026, 11).unwrap(),
            Some(Provider::Codex),
        );

        assert_eq!(filtered.active_provider, Some(Provider::Codex));
        assert_eq!(filtered.total_calls, 1);
        assert_eq!(filtered.total_tokens.value(), 1_100);
        assert_eq!(filtered.model_shares.len(), 1);
        assert_eq!(filtered.model_shares[0].group.family, ModelFamily::Gpt54);
        assert_eq!(filtered.provider_summaries.len(), 4);
        assert_eq!(
            filtered.provider_summaries.iter().map(|p| p.calls).sum::<u64>(),
            4
        );
    }

    #[test]
    fn handles_empty_records_and_zero_previous_month() {
        let empty = TelemetryAggregator::aggregate(Vec::new(), MonthKey::new(2026, 11).unwrap());
        assert_eq!(empty.total_calls, 0);
        assert_eq!(empty.total_tokens.value(), 0);
        assert!(empty.input_comparison.delta_percent.is_none());
        assert!(empty.model_shares.is_empty());
        assert!(empty.project_shares.is_empty());
        assert_eq!(empty.provider_summaries.len(), 4);
    }

    proptest! {
        #[test]
        fn conservation_and_dedup_invariants(
            calls in prop::collection::vec(
                (0u8..10, 10u32..=11, 0u64..100_000, 0u64..500_000, 0u64..50_000),
                1..50
            )
        ) {
            let models = [
                (Provider::Antigravity, "gemini-3.8-flash-tiered"),
                (Provider::Antigravity, "gemini-3.8-flash-n"),
                (Provider::Antigravity, "gemini-4-neon"),
                (Provider::Antigravity, "gemini-4-hydrogen"),
                (Provider::Antigravity, "gemini-4-argon-trial"),
                (Provider::Antigravity, "claude-opus-5-5-medium"),
                (Provider::Claude, "claude-sonnet-5-6"),
                (Provider::Grok, "grok-4.7"),
                (Provider::Codex, "gpt-5.4"),
                (Provider::Codex, "gpt-6-codex-preview"),
            ];
            let records: Vec<ApiCallRecord> = calls.iter().enumerate().map(|(i, &(m, mo, iu, ic, out))| {
                let (provider, model) = models[m as usize];
                ApiCallRecord {
                    provider,
                    request_id: RequestId::new(format!("req-{i}")),
                    session_id: Some(format!("s-{}", i % 3)),
                    project: Some(format!("proj-{}", i % 2)),
                    model_id: ModelId::new(model),
                    month: MonthKey::new(2026, mo).unwrap(),
                    input_uncached: TokenCount::new(iu),
                    input_cached: TokenCount::new(ic),
                    output_total: TokenCount::new(out),
                    reasoning_tokens: TokenCount::ZERO,
                }
            }).collect();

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

            let sum_project_tokens: u64 = s1.project_shares.iter().map(|p| p.total_tokens.value()).sum();
            prop_assert_eq!(sum_project_tokens, s1.total_tokens.value());

            let sum_provider_tokens: u64 = s1.provider_summaries.iter().map(|p| p.total_tokens.value()).sum();
            prop_assert_eq!(sum_provider_tokens, s1.total_tokens.value());

            let sum_pct: f64 = s1.model_shares.iter().map(|m| m.token_share.value()).sum();
            if s1.total_tokens.value() > 0 {
                prop_assert!((sum_pct - 100.0).abs() < 1e-6);
            }
            prop_assert!(s1.estimated_cost.value() >= 0.0);
        }
    }
}
