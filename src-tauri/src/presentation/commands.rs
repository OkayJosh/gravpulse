use std::sync::Arc;

use tauri::State;

use crate::application::dto::TelemetrySnapshotDto;
use crate::application::get_snapshot::GetTelemetrySnapshotUseCase;
use crate::domain::value_objects::MonthKey;
use crate::infrastructure::sqlite_repository::SqliteConversationRepository;

pub struct AppState {
    pub repository: Arc<SqliteConversationRepository>,
}

#[tauri::command]
pub fn get_telemetry_snapshot(
    state: State<'_, AppState>,
    reference_month: Option<String>,
) -> Result<TelemetrySnapshotDto, String> {
    let parsed_month = match reference_month {
        Some(raw) if !raw.trim().is_empty() => {
            Some(MonthKey::parse(&raw).ok_or_else(|| format!("Invalid month format: {raw}"))?)
        }
        _ => None,
    };

    let use_case = GetTelemetrySnapshotUseCase::new(state.repository.as_ref());
    use_case.execute(parsed_month).map_err(|e| e.to_string())
}
