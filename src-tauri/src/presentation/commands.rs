use std::sync::{Arc, Mutex};

use tauri::State;

use crate::application::dto::TelemetrySnapshotDto;
use crate::application::get_snapshot::GetTelemetrySnapshotUseCase;
use crate::domain::value_objects::{MonthKey, Provider};
use crate::infrastructure::composite_repository::CompositeConversationRepository;
use crate::infrastructure::pricing_config::load_default_pricing_catalog;

pub struct AppState {
    pub repository: Arc<CompositeConversationRepository>,
    pub active_provider: Arc<Mutex<Option<Provider>>>,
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
