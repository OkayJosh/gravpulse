use std::sync::{Arc, Mutex};

use tauri::State;

use crate::application::dto::TelemetrySnapshotDto;
use crate::application::get_snapshot::GetTelemetrySnapshotUseCase;
use crate::domain::pricing::PricingRate;
use crate::domain::value_objects::{MonthKey, Provider};
use crate::infrastructure::composite_repository::CompositeConversationRepository;
use crate::infrastructure::pricing_config::{
    default_pricing_path, load_default_pricing_catalog, save_pricing_entry,
};

pub struct AppState {
    pub repository: Arc<CompositeConversationRepository>,
    pub active_provider: Arc<Mutex<Option<Provider>>>,
    pub active_month: Arc<Mutex<Option<MonthKey>>>,
}

#[tauri::command]
pub async fn get_telemetry_snapshot(
    state: State<'_, AppState>,
    reference_month: Option<String>,
    provider: Option<String>,
) -> Result<TelemetrySnapshotDto, String> {
    let parsed_month = match reference_month {
        Some(raw) if !raw.trim().is_empty() => {
            Some(MonthKey::parse(&raw).ok_or_else(|| format!("Invalid month format: {raw}"))?)
        }
        _ => None,
    };

    let parsed_provider = match provider {
        Some(raw) if !raw.trim().is_empty() && !raw.eq_ignore_ascii_case("all") => {
            Some(Provider::parse(&raw).ok_or_else(|| format!("Invalid provider: {raw}"))?)
        }
        _ => None,
    };

    if let Ok(mut active) = state.active_provider.lock() {
        *active = parsed_provider;
    }
    if let Ok(mut month) = state.active_month.lock() {
        *month = parsed_month;
    }

    // Run disk/SQLite scanning off the GTK/Wayland main UI thread so the window never freezes.
    let repository = Arc::clone(&state.repository);
    tauri::async_runtime::spawn_blocking(move || {
        let pricing_catalog = load_default_pricing_catalog();
        let use_case = GetTelemetrySnapshotUseCase::new(repository.as_ref());
        use_case
            .execute_with_pricing(parsed_month, parsed_provider, &pricing_catalog)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("telemetry task failed: {e}"))?
}

#[tauri::command]
pub async fn save_pricing_override(
    state: State<'_, AppState>,
    pattern: String,
    input_per_m: f64,
    cached_per_m: f64,
    output_per_m: f64,
    reference_month: Option<String>,
    provider: Option<String>,
) -> Result<TelemetrySnapshotDto, String> {
    let parsed_month = match reference_month {
        Some(raw) if !raw.trim().is_empty() => {
            Some(MonthKey::parse(&raw).ok_or_else(|| format!("Invalid month format: {raw}"))?)
        }
        _ => None,
    };

    let parsed_provider = match provider {
        Some(raw) if !raw.trim().is_empty() && !raw.eq_ignore_ascii_case("all") => {
            Some(Provider::parse(&raw).ok_or_else(|| format!("Invalid provider: {raw}"))?)
        }
        _ => None,
    };

    let repository = Arc::clone(&state.repository);
    tauri::async_runtime::spawn_blocking(move || {
        let path = default_pricing_path()
            .ok_or_else(|| "Unable to resolve local config directory".to_string())?;
        save_pricing_entry(
            &path,
            &pattern,
            PricingRate {
                input_uncached_per_m: input_per_m,
                input_cached_per_m: cached_per_m,
                output_per_m: output_per_m,
            },
        )?;
        let pricing_catalog = load_default_pricing_catalog();
        let use_case = GetTelemetrySnapshotUseCase::new(repository.as_ref());
        use_case
            .execute_with_pricing(parsed_month, parsed_provider, &pricing_catalog)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("pricing save task failed: {e}"))?
}
