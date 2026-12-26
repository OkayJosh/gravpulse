use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::domain::pricing::{PricingCatalog, PricingOverride, PricingRate};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RawPricingEntry {
    #[serde(
        rename = "inputPerM",
        alias = "input_per_m",
        alias = "input_uncached_per_m"
    )]
    input_uncached_per_m: f64,
    #[serde(
        rename = "cachedPerM",
        alias = "cached_per_m",
        alias = "input_cached_per_m",
        default
    )]
    input_cached_per_m: f64,
    #[serde(rename = "outputPerM", alias = "output_per_m")]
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
    let Ok(map) = serde_json::from_str::<BTreeMap<String, RawPricingEntry>>(&raw) else {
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

/// Atomically inserts or updates a single pricing override entry in `path`,
/// preserving all other existing entries in the JSON file.
pub fn save_pricing_entry(path: &Path, pattern: &str, rate: PricingRate) -> Result<(), String> {
    let key = pattern.trim().to_ascii_lowercase();
    if key.is_empty() {
        return Err("Model pattern cannot be empty".to_string());
    }
    if !rate.input_uncached_per_m.is_finite()
        || !rate.input_cached_per_m.is_finite()
        || !rate.output_per_m.is_finite()
        || rate.input_uncached_per_m < 0.0
        || rate.input_cached_per_m < 0.0
        || rate.output_per_m < 0.0
    {
        return Err("Pricing rates must be non-negative finite numbers".to_string());
    }

    let mut map: BTreeMap<String, RawPricingEntry> = fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();

    map.insert(
        key,
        RawPricingEntry {
            input_uncached_per_m: rate.input_uncached_per_m,
            input_cached_per_m: rate.input_cached_per_m,
            output_per_m: rate.output_per_m,
        },
    );

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config directory: {e}"))?;
    }

    let serialized = serde_json::to_string_pretty(&map)
        .map_err(|e| format!("Failed to serialize pricing.json: {e}"))?;

    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, format!("{serialized}\n"))
        .map_err(|e| format!("Failed to write pricing file: {e}"))?;
    fs::rename(&tmp_path, path)
        .map_err(|e| format!("Failed to replace pricing.json: {e}"))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::pricing::PricingCalculator;
    use crate::domain::value_objects::ModelGroup;
    use tempfile::{NamedTempFile, TempDir};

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
    fn saves_pricing_override_and_preserves_existing_entries() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("gravpulse").join("pricing.json");

        save_pricing_entry(
            &path,
            "gpt-6",
            PricingRate {
                input_uncached_per_m: 3.0,
                input_cached_per_m: 0.3,
                output_per_m: 15.0,
            },
        )
        .unwrap();

        save_pricing_entry(
            &path,
            "claude-opus-6",
            PricingRate {
                input_uncached_per_m: 5.0,
                input_cached_per_m: 0.25,
                output_per_m: 25.0,
            },
        )
        .unwrap();

        let catalog = load_pricing_catalog(&path);
        let gpt = ModelGroup::dynamic("gpt-6-codex".to_string(), "GPT-6 Codex".to_string());
        assert!((PricingCalculator::resolve_current_rate(&gpt, &catalog).input_uncached_per_m - 3.0).abs() < 1e-6);

        let opus = ModelGroup::dynamic("claude-opus-6".to_string(), "Claude Opus 6".to_string());
        assert!((PricingCalculator::resolve_current_rate(&opus, &catalog).output_per_m - 25.0).abs() < 1e-6);
    }

    #[test]
    fn rejects_negative_pricing_rates() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("pricing.json");
        let res = save_pricing_entry(
            &path,
            "bad-model",
            PricingRate {
                input_uncached_per_m: -1.0,
                input_cached_per_m: 0.0,
                output_per_m: 5.0,
            },
        );
        assert!(res.is_err());
    }

    #[test]
    fn returns_empty_catalog_when_file_missing() {
        let catalog = load_pricing_catalog(Path::new("/nonexistent/pricing.json"));
        assert!(catalog.is_empty());
    }
}
