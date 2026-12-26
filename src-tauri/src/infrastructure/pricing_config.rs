use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::domain::pricing::{PricingCatalog, PricingOverride, PricingRate};

#[derive(Debug, Deserialize)]
struct RawPricingEntry {
    #[serde(alias = "input_per_m", alias = "input_uncached_per_m", alias = "inputPerM")]
    input_uncached_per_m: f64,
    #[serde(alias = "cached_per_m", alias = "input_cached_per_m", alias = "cachedPerM", default)]
    input_cached_per_m: f64,
    #[serde(alias = "output_per_m", alias = "outputPerM")]
    output_per_m: f64,
}

/// Resolves the optional local pricing overrides file:
/// `$GRAVPULSE_PRICING_FILE` or `~/.config/gravpulse/pricing.json`.
pub fn default_pricing_path() -> Option<PathBuf> {
    if let Ok(override_path) = std::env::var("GRAVPULSE_PRICING_FILE") {
        let trimmed = override_path.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    dirs::config_dir().map(|d| d.join("gravpulse").join("pricing.json"))
}

/// Loads user pricing overrides from disk, returning an empty catalog when absent or invalid.
pub fn load_pricing_catalog(path: &Path) -> PricingCatalog {
    let Ok(raw) = fs::read_to_string(path) else {
        return PricingCatalog::default();
    };
    let Ok(map) = serde_json::from_str::<HashMap<String, RawPricingEntry>>(&raw) else {
        return PricingCatalog::default();
    };

    let overrides = map
        .into_iter()
        .filter(|(_, e)| {
            e.input_uncached_per_m.is_finite()
                && e.input_cached_per_m.is_finite()
                && e.output_per_m.is_finite()
        })
        .map(|(pattern, e)| PricingOverride {
            pattern,
            rate: PricingRate {
                input_uncached_per_m: e.input_uncached_per_m,
                input_cached_per_m: e.input_cached_per_m,
                output_per_m: e.output_per_m,
            },
        })
        .collect();

    PricingCatalog::new(overrides)
}

pub fn load_default_pricing_catalog() -> PricingCatalog {
    default_pricing_path()
        .map(|p| load_pricing_catalog(&p))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::pricing::PricingCalculator;
    use crate::domain::value_objects::ModelGroup;
    use tempfile::NamedTempFile;

    #[test]
    fn loads_json_pricing_overrides_from_disk() {
        let tmp = NamedTempFile::new().unwrap();
        fs::write(
            tmp.path(),
            r#"{
              "gpt-6-codex": { "inputPerM": 3.2, "cachedPerM": 0.32, "outputPerM": 16.0 },
              "gemini-5-nova": { "input_per_m": 1.2, "cached_per_m": 0.06, "output_per_m": 6.0 }
            }"#,
        )
        .unwrap();

        let catalog = load_pricing_catalog(tmp.path());
        let g = ModelGroup::dynamic("gpt-6-codex".to_string(), "GPT-6 Codex".to_string());
        let r = PricingCalculator::resolve_current_rate(&g, &catalog);
        assert!((r.input_uncached_per_m - 3.2).abs() < 1e-6);
        assert!((r.input_cached_per_m - 0.32).abs() < 1e-6);
        assert!((r.output_per_m - 16.0).abs() < 1e-6);
    }

    #[test]
    fn returns_empty_catalog_when_file_missing() {
        let catalog = load_pricing_catalog(Path::new("/nonexistent/pricing.json"));
        assert!(catalog.is_empty());
    }
}
