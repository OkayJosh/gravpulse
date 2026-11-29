use crate::domain::value_objects::{ModelFamily, TokenCount, UsdAmount};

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

/// Pure domain service for computing API-equivalent token costs.
#[derive(Debug, Default, Clone, Copy)]
pub struct PricingCalculator;

impl PricingCalculator {
    /// Official standard rates active as of November 2026 (including introductory pricing windows).
    pub fn current_standard_rate(family: ModelFamily) -> PricingRate {
        match family {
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
            ModelFamily::ClaudeOpus55 => PricingRate {
                input_uncached_per_m: 4.00,
                input_cached_per_m: 0.20,
                output_per_m: 20.00,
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
        // 3.00 + 1.50 + 15.00 = 19.50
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
    fn claude_opus_55_cost_matches_standard_rates() {
        let cost = PricingCalculator::calculate_current(
            ModelFamily::ClaudeOpus55,
            TokenCount::new(500_000),
            TokenCount::new(1_000_000),
            TokenCount::new(100_000),
        );
        // 2.00 + 0.20 + 2.00 = 4.20
        assert!((cost.value() - 4.20).abs() < 1e-6);
    }
}
