pub mod application;
pub use gravpulse_core::domain;
pub use gravpulse_core::hotpath;
pub use gravpulse_core::infrastructure;
pub mod presentation;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::Emitter;

use crate::application::get_snapshot::GetTelemetrySnapshotUseCase;
use crate::domain::value_objects::{MonthKey, Provider};
use crate::infrastructure::composite_repository::CompositeConversationRepository;
use crate::infrastructure::fs_watcher::spawn_conversations_watcher;
use crate::infrastructure::pricing_config::{default_pricing_path, load_default_pricing_catalog};
use crate::presentation::commands::{
    get_hotpath_report, get_telemetry_snapshot, save_pricing_override, save_pulse_card_png,
    AppState,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let repository = Arc::new(CompositeConversationRepository::default_local());
    let active_provider: Arc<Mutex<Option<Provider>>> = Arc::new(Mutex::new(None));
    let active_month: Arc<Mutex<Option<MonthKey>>> = Arc::new(Mutex::new(None));
    let scan_in_flight = Arc::new(AtomicBool::new(false));

    let watcher_repo = Arc::clone(&repository);
    let watcher_provider = Arc::clone(&active_provider);
    let watcher_month = Arc::clone(&active_month);
    let watcher_busy = Arc::clone(&scan_in_flight);

    tauri::Builder::default()
        .manage(AppState {
            repository,
            active_provider,
            active_month,
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            let mut dirs = watcher_repo.watch_dirs().to_vec();
            if let Some(pricing_dir) =
                default_pricing_path().and_then(|p| p.parent().map(std::path::Path::to_path_buf))
            {
                dirs.push(pricing_dir);
            }
            spawn_conversations_watcher(dirs, Duration::from_secs(3), move || {
                // Skip overlapping refreshes while a scan is already running.
                if watcher_busy
                    .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                    .is_err()
                {
                    return;
                }
                let selected_provider = watcher_provider.lock().ok().and_then(|g| *g);
                let selected_month = watcher_month.lock().ok().and_then(|g| *g);
                let pricing = load_default_pricing_catalog();
                let uc = GetTelemetrySnapshotUseCase::new(watcher_repo.as_ref());
                if let Ok(snapshot) =
                    uc.execute_with_pricing(selected_month, selected_provider, &pricing)
                {
                    let _ = handle.emit("telemetry:updated", snapshot);
                }
                watcher_busy.store(false, Ordering::SeqCst);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_telemetry_snapshot,
            get_hotpath_report,
            save_pricing_override,
            save_pulse_card_png
        ])
        .run(tauri::generate_context!())
        .expect("error while running GravPulse");
}
