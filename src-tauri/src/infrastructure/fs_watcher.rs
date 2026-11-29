use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};

/// Watches the conversations directory and invokes `on_change` with debouncing.
pub fn spawn_conversations_watcher<F>(dir: PathBuf, debounce: Duration, mut on_change: F)
where
    F: FnMut() + Send + 'static,
{
    std::thread::spawn(move || {
        if !dir.exists() {
            return;
        }
        let (tx, rx) = mpsc::channel::<notify::Result<Event>>();
        let Ok(mut watcher) = RecommendedWatcher::new(tx, Config::default()) else {
            return;
        };
        if watcher.watch(&dir, RecursiveMode::NonRecursive).is_err() {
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
