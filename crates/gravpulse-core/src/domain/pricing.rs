use crate::domain::entities::RateSource;
use crate::domain::value_objects::{ModelFamily, ModelGroup, TokenCount, UsdAmount};

/// Standard API token pricing rates in USD per 1M tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PricingRate {
    pub input_uncached_per_m: f64,
    pub input_cached_per_m: f64,
    pub output_per_m: f64,
}

impl PricingRate {
    pub fn compute(
        self,
        input_uncached: TokenCount,
        input_cached: TokenCount,
        output_total: TokenCount,
    ) -> UsdAmount {
        let cost = input_uncached.as_millions() * self.input_uncached_per_m
            + input_cached.as_millions() * self.input_cached_per_m
            + output_total.as_millions() * self.output_per_m;
        UsdAmount::new(cost)
    }
}

/// Optional user-defined rate override loaded from local `pricing.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct PricingOverride {
    pub pattern: String,
    pub rate: PricingRate,
}

/// Local pricing catalog holding optional user overrides for newly released or custom models.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct PricingCatalog {
    overrides: Vec<PricingOverride>,
}

impl PricingCatalog {
    pub fn new(mut overrides: Vec<PricingOverride>) -> Self {
        // Normalize patterns to lowercase and sort longest-first so specific matches win.
        for ov in &mut overrides {
            ov.pattern = ov.pattern.trim().to_ascii_lowercase();
        }
        overrides.retain(|ov| !ov.pattern.is_empty());
        overrides.sort_by_key(|ov| std::cmp::Reverse(ov.pattern.len()));
        Self { overrides }
    }

    pub fn is_empty(&self) -> bool {
        self.overrides.is_empty()
    }

    pub fn find_override(&self, slug: &str) -> Option<PricingRate> {
        let key = slug.trim().to_ascii_lowercase();
        // Exact match takes highest priority.
        if let Some(exact) = self.overrides.iter().find(|ov| ov.pattern == key) {
            return Some(exact.rate);
        }
        // Otherwise longest substring/prefix match (e.g. "gpt-6" matches "gpt-6-codex").
        self.overrides
            .iter()
            .find(|ov| key.contains(&ov.pattern))
            .map(|ov| ov.rate)
    }
}

/// Pure domain service for computing API-equivalent token costs.
#[derive(Debug, Default, Clone, Copy)]
pub struct PricingCalculator;

impl PricingCalculator {
    /// Resolves the active standard rate together with its origin (`CustomOverride`, `BuiltIn`,
    /// or `EstimatedFallback`).
    pub fn resolve_current_rate_with_source(
        group: &ModelGroup,
        catalog: &PricingCatalog,
    ) -> (PricingRate, RateSource) {
        if let Some(custom) = catalog.find_override(&group.slug) {
            return (custom, RateSource::CustomOverride);
        }
        if group.family != ModelFamily::Other {
            return (Self::current_standard_rate(group.family), RateSource::BuiltIn);
        }
        (
            Self::heuristic_fallback_rate(&group.slug),
            RateSource::EstimatedFallback,
        )
    }

    /// Resolves the active standard rate for a model group, consulting optional local overrides
    /// first, then built-in rates, then a tier-based fallback heuristic for brand-new models.
    pub fn resolve_current_rate(group: &ModelGroup, catalog: &PricingCatalog) -> PricingRate {
        Self::resolve_current_rate_with_source(group, catalog).0
    }

    pub fn resolve_post_intro_rate(group: &ModelGroup, catalog: &PricingCatalog) -> PricingRate {
        if let Some(custom) = catalog.find_override(&group.slug) {
            return custom;
        }
        if group.family != ModelFamily::Other {
            return Self::post_intro_standard_rate(group.family);
        }
        Self::heuristic_fallback_rate(&group.slug)
    }

    /// Infers a realistic tier rate for newly released models when no override is configured yet.
    pub fn heuristic_fallback_rate(slug: &str) -> PricingRate {
        let s = slug.to_ascii_lowercase();
        if s.contains("opus") || s.contains("fable") || s.contains("mythos") {
            PricingRate {
                input_uncached_per_m: 4.00,
                input_cached_per_m: 0.20,
                output_per_m: 20.00,
            }
        } else if s.contains("sonnet") {
            PricingRate {
                input_uncached_per_m: 2.00,
                input_cached_per_m: 0.10,
                output_per_m: 10.00,
            }
        } else if s.contains("haiku") || s.contains("mini") || s.contains("nano") || s.contains("lite") {
            PricingRate {
                input_uncached_per_m: 0.50,
                input_cached_per_m: 0.05,
                output_per_m: 2.50,
            }
        } else if s.contains("flash") {
            PricingRate {
                input_uncached_per_m: 0.75,
                input_cached_per_m: 0.075,
                output_per_m: 3.75,
            }
        } else if s.contains("grok") {
            PricingRate {
                input_uncached_per_m: 2.00,
                input_cached_per_m: 0.50,
                output_per_m: 6.00,
            }
        } else if s.contains("gpt-") || s.contains("codex") {
            PricingRate {
                input_uncached_per_m: 2.50,
                input_cached_per_m: 0.25,
                output_per_m: 15.00,
            }
        } else {
            PricingRate {
                input_uncached_per_m: 1.50,
                input_cached_per_m: 0.075,
                output_per_m: 7.50,
            }
        }
    }

    /// Official standard rates active as of late 2026 (including introductory pricing windows).
    pub fn current_standard_rate(family: ModelFamily) -> PricingRate {
        match family {
            // Google Gemini (Antigravity)
            ModelFamily::Gemini38Flash => PricingRate {
                input_uncached_per_m: 0.75,
                input_cached_per_m: 0.075,
                output_per_m: 3.75,
            },
            ModelFamily::Gemini4Neon => PricingRate {
                input_uncached_per_m: 3.00,
                input_cached_per_m: 0.15,
                output_per_m: 15.00,
            },
            ModelFamily::Gemini4Hydrogen => PricingRate {
                input_uncached_per_m: 1.50,
                input_cached_per_m: 0.075,
                output_per_m: 7.50,
            },
            ModelFamily::Gemini4Argon | ModelFamily::Gemini4Carbon => PricingRate {
                input_uncached_per_m: 2.00,
                input_cached_per_m: 0.10,
                output_per_m: 10.00,
            },
            // Anthropic Claude
            ModelFamily::ClaudeOpus55 | ModelFamily::ClaudeOpus => PricingRate {
                input_uncached_per_m: 4.00,
                input_cached_per_m: 0.20,
                output_per_m: 20.00,
            },
            ModelFamily::ClaudeSonnet => PricingRate {
                input_uncached_per_m: 2.00,
                input_cached_per_m: 0.10,
                output_per_m: 10.00,
            },
            ModelFamily::ClaudeHaiku => PricingRate {
                input_uncached_per_m: 0.10,
                input_cached_per_m: 0.01,
                output_per_m: 0.50,
            },
            ModelFamily::ClaudeFable => PricingRate {
                input_uncached_per_m: 8.00,
                input_cached_per_m: 0.20,
                output_per_m: 40.00,
            },
            // xAI Grok
            ModelFamily::Grok47 => PricingRate {
                input_uncached_per_m: 2.00,
                input_cached_per_m: 0.50,
                output_per_m: 6.00,
            },
            ModelFamily::Grok43 => PricingRate {
                input_uncached_per_m: 1.25,
                input_cached_per_m: 0.20,
                output_per_m: 2.50,
            },
            ModelFamily::GrokBuild => PricingRate {
                input_uncached_per_m: 1.00,
                input_cached_per_m: 0.20,
                output_per_m: 2.00,
            },
            // OpenAI Codex / GPT
            ModelFamily::Gpt55 => PricingRate {
                input_uncached_per_m: 5.00,
                input_cached_per_m: 0.50,
                output_per_m: 30.00,
            },
            ModelFamily::Gpt54 => PricingRate {
                input_uncached_per_m: 2.50,
                input_cached_per_m: 0.25,
                output_per_m: 15.00,
            },
            ModelFamily::Gpt54Mini => PricingRate {
                input_uncached_per_m: 0.75,
                input_cached_per_m: 0.075,
                output_per_m: 4.50,
            },
            ModelFamily::Gpt53Codex | ModelFamily::Gpt52Codex => PricingRate {
                input_uncached_per_m: 1.75,
                input_cached_per_m: 0.175,
                output_per_m: 14.00,
            },
            ModelFamily::Gpt51Codex | ModelFamily::Gpt51 | ModelFamily::Gpt5Codex => PricingRate {
                input_uncached_per_m: 1.25,
                input_cached_per_m: 0.125,
                output_per_m: 10.00,
            },
            ModelFamily::Gpt51CodexMini => PricingRate {
                input_uncached_per_m: 0.25,
                input_cached_per_m: 0.025,
                output_per_m: 2.00,
            },
            ModelFamily::Gpt41 => PricingRate {
                input_uncached_per_m: 2.00,
                input_cached_per_m: 0.50,
                output_per_m: 8.00,
            },
            ModelFamily::Gpt4 => PricingRate {
                input_uncached_per_m: 2.50,
                input_cached_per_m: 1.25,
                output_per_m: 10.00,
            },
            ModelFamily::Other => PricingRate {
                input_uncached_per_m: 1.50,
                input_cached_per_m: 0.075,
                output_per_m: 7.50,
            },
        }
    }

    /// Post-introductory standard rates (Gemini 4 Argon/Carbon Dec 1, 2026+; Gemini 3.8 Flash Jan 1, 2027+).
    pub fn post_intro_standard_rate(family: ModelFamily) -> PricingRate {
        match family {
            ModelFamily::Gemini38Flash => PricingRate {
                input_uncached_per_m: 1.50,
                input_cached_per_m: 0.15,
                output_per_m: 7.50,
            },
            ModelFamily::Gemini4Argon | ModelFamily::Gemini4Carbon => PricingRate {
                input_uncached_per_m: 4.00,
                input_cached_per_m: 0.20,
                output_per_m: 20.00,
            },
            other => Self::current_standard_rate(other),
        }
    }

    pub fn calculate_current(
        family: ModelFamily,
        input_uncached: TokenCount,
        input_cached: TokenCount,
        output_total: TokenCount,
    ) -> UsdAmount {
        Self::current_standard_rate(family).compute(input_uncached, input_cached, output_total)
    }

    pub fn calculate_post_intro(
        family: ModelFamily,
        input_uncached: TokenCount,
        input_cached: TokenCount,
        output_total: TokenCount,
    ) -> UsdAmount {
        Self::post_intro_standard_rate(family).compute(input_uncached, input_cached, output_total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gemini_4_neon_cost_matches_standard_rates() {
        let cost = PricingCalculator::calculate_current(
            ModelFamily::Gemini4Neon,
            TokenCount::new(1_000_000),
            TokenCount::new(10_000_000),
            TokenCount::new(1_000_000),
        );
        assert!((cost.value() - 19.50).abs() < 1e-6);
    }

    #[test]
    fn gemini_38_flash_post_intro_doubles_current_rate() {
        let cur = PricingCalculator::calculate_current(
            ModelFamily::Gemini38Flash,
            TokenCount::new(2_000_000),
            TokenCount::new(20_000_000),
            TokenCount::new(1_000_000),
        );
        let post = PricingCalculator::calculate_post_intro(
            ModelFamily::Gemini38Flash,
            TokenCount::new(2_000_000),
            TokenCount::new(20_000_000),
            TokenCount::new(1_000_000),
        );
        assert!((post.value() - cur.value() * 2.0).abs() < 1e-6);
    }

    #[test]
    fn custom_override_takes_priority_over_fallback_and_builtin_rates() {
        let catalog = PricingCatalog::new(vec![
            PricingOverride {
                pattern: "gpt-6".to_string(),
                rate: PricingRate {
                    input_uncached_per_m: 3.0,
                    input_cached_per_m: 0.3,
                    output_per_m: 15.0,
                },
            },
            PricingOverride {
                pattern: "gpt-6-codex".to_string(),
                rate: PricingRate {
                    input_uncached_per_m: 2.0,
                    input_cached_per_m: 0.2,
                    output_per_m: 10.0,
                },
            },
        ]);

        let group = ModelGroup::dynamic("gpt-6-codex".to_string(), "GPT-6 Codex".to_string());
        let rate = PricingCalculator::resolve_current_rate(&group, &catalog);
        assert!((rate.input_uncached_per_m - 2.0).abs() < 1e-6);

        let generic = ModelGroup::dynamic("gpt-6-turbo".to_string(), "GPT-6 Turbo".to_string());
        let rate_generic = PricingCalculator::resolve_current_rate(&generic, &catalog);
        assert!((rate_generic.input_uncached_per_m - 3.0).abs() < 1e-6);

        let unlisted = ModelGroup::dynamic("claude-opus-6".to_string(), "Claude Opus 6".to_string());
        let fallback = PricingCalculator::resolve_current_rate(&unlisted, &catalog);
        assert!((fallback.input_uncached_per_m - 4.0).abs() < 1e-6);
    }
}
