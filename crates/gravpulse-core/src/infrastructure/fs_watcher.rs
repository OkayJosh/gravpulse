use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};

/// Watches one or more provider telemetry directories recursively and invokes `on_change` with debouncing.
pub fn spawn_conversations_watcher<F>(dirs: Vec<PathBuf>, debounce: Duration, mut on_change: F)
where
    F: FnMut() + Send + 'static,
{
    std::thread::spawn(move || {
        let existing: Vec<PathBuf> = dirs.into_iter().filter(|d| d.exists()).collect();
        if existing.is_empty() {
            return;
        }
        let (tx, rx) = mpsc::channel::<notify::Result<Event>>();
        let Ok(mut watcher) = RecommendedWatcher::new(tx, Config::default()) else {
            return;
        };

        let mut watching_any = false;
        for dir in existing {
            if watcher.watch(&dir, RecursiveMode::Recursive).is_ok() {
                watching_any = true;
            }
        }
        if !watching_any {
            return;
        }

        let mut last_emit = Instant::now() - debounce;
        for event in rx {
            if event.is_ok() && last_emit.elapsed() >= debounce {
                last_emit = Instant::now();
                on_change();
            }
        }
    });
}
