pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod presentation;

use std::sync::Arc;
use std::time::Duration;

use tauri::Emitter;

use crate::application::get_snapshot::GetTelemetrySnapshotUseCase;
use crate::infrastructure::fs_watcher::spawn_conversations_watcher;
use crate::infrastructure::sqlite_repository::SqliteConversationRepository;
use crate::presentation::commands::{get_telemetry_snapshot, AppState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let repository = Arc::new(
        SqliteConversationRepository::default_local()
            .expect("failed to resolve Antigravity conversations directory"),
    );

    let watcher_repo = Arc::clone(&repository);

    tauri::Builder::default()
        .manage(AppState { repository })
        .setup(move |app| {
            let handle = app.handle().clone();
            let dir = watcher_repo.conversations_dir().to_path_buf();
            spawn_conversations_watcher(dir, Duration::from_secs(2), move || {
                let uc = GetTelemetrySnapshotUseCase::new(watcher_repo.as_ref());
                if let Ok(snapshot) = uc.execute(None) {
                    let _ = handle.emit("telemetry:updated", snapshot);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_telemetry_snapshot])
        .run(tauri::generate_context!())
        .expect("error while running GravPulse");
}
