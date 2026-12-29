use std::path::{Path, PathBuf};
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

const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const MAX_PNG_BYTES: usize = 20 * 1024 * 1024;

fn sanitize_png_filename(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || !trimmed.ends_with(".png")
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(format!("Invalid PNG filename: {raw}"));
    }
    Ok(trimmed.to_string())
}

fn write_pulse_card_png(dir: &Path, filename: &str, png_bytes: &[u8]) -> Result<PathBuf, String> {
    let clean_name = sanitize_png_filename(filename)?;
    if png_bytes.len() < PNG_MAGIC.len() || &png_bytes[..PNG_MAGIC.len()] != PNG_MAGIC {
        return Err("Exported data is not a valid PNG image".to_string());
    }
    if png_bytes.len() > MAX_PNG_BYTES {
        return Err("Exported PNG exceeds maximum allowed size".to_string());
    }

    std::fs::create_dir_all(dir)
        .map_err(|e| format!("Failed to create Downloads directory: {e}"))?;

    let target = dir.join(&clean_name);
    let tmp = dir.join(format!(".{clean_name}.tmp"));
    std::fs::write(&tmp, png_bytes).map_err(|e| format!("Failed to write PNG: {e}"))?;
    std::fs::rename(&tmp, &target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Failed to finalize PNG: {e}")
    })?;

    Ok(target)
}

#[tauri::command]
pub async fn get_hotpath_report(
    days: Option<u32>,
) -> Result<crate::hotpath::entities::HotPathReport, String> {
    let window_days = days.unwrap_or(14);
    tauri::async_runtime::spawn_blocking(move || {
        let pricing = load_default_pricing_catalog();
        let db_path = crate::hotpath::store::default_telemetry_db_path();
        let extracted = match db_path.as_deref() {
            Some(path) => {
                crate::hotpath::store::sync_and_load_local_invocations(path, &pricing)
                    .unwrap_or_else(|_| {
                        crate::hotpath::extractor::extract_all_local_invocations(&pricing)
                    })
            }
            None => crate::hotpath::extractor::extract_all_local_invocations(&pricing),
        };
        let graduated_jobs = db_path
            .as_deref()
            .and_then(|path| crate::hotpath::store::load_graduated_job_summaries(path).ok())
            .unwrap_or_default();
        let cwd = std::env::current_dir().ok();
        Ok(crate::hotpath::build_hotpath_report_with_jobs(
            &extracted.invocations,
            extracted.redacted_secrets,
            window_days,
            2,
            cwd.as_deref(),
            graduated_jobs,
        ))
    })
    .await
    .map_err(|e| format!("hotpath task failed: {e}"))?
}

#[tauri::command]
pub async fn save_pulse_card_png(
    filename: String,
    png_bytes: Vec<u8>,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = dirs::download_dir()
            .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
            .ok_or_else(|| "Unable to resolve local Downloads directory".to_string())?;
        let saved = write_pulse_card_png(&dir, &filename, &png_bytes)?;
        Ok(saved.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| format!("PNG save task failed: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_valid_png_atomically_into_target_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let mut bytes = PNG_MAGIC.to_vec();
        bytes.extend_from_slice(&[0u8; 32]);

        let saved = write_pulse_card_png(tmp.path(), "gravpulse-2026-12.png", &bytes).unwrap();
        assert_eq!(saved, tmp.path().join("gravpulse-2026-12.png"));
        assert_eq!(std::fs::read(&saved).unwrap(), bytes);
        assert!(!tmp.path().join(".gravpulse-2026-12.png.tmp").exists());
    }

    #[test]
    fn rejects_path_traversal_and_non_png_payloads() {
        let tmp = tempfile::tempdir().unwrap();
        let mut bytes = PNG_MAGIC.to_vec();
        bytes.extend_from_slice(&[0u8; 8]);

        assert!(write_pulse_card_png(tmp.path(), "../evil.png", &bytes).is_err());
        assert!(write_pulse_card_png(tmp.path(), "card.svg", &bytes).is_err());
        assert!(write_pulse_card_png(tmp.path(), "card.png", b"not a png").is_err());
    }
}
