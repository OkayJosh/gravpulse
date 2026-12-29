use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Local};

use crate::domain::value_objects::MonthKey;

/// Parses an RFC-3339 timestamp string into a local calendar `MonthKey`.
pub fn parse_rfc3339_month(raw: &str) -> Option<MonthKey> {
    let dt = DateTime::parse_from_rfc3339(raw.trim()).ok()?;
    let local: DateTime<Local> = dt.into();
    MonthKey::new(local.year(), local.month())
}

/// Returns the local calendar `MonthKey` of a file's modification timestamp.
pub fn file_mtime_month(path: &Path) -> Option<MonthKey> {
    let meta = fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let dt: DateTime<Local> = modified.into();
    MonthKey::new(dt.year(), dt.month())
}

/// Recursively collects files matching `extension` (case-insensitive) under `root`.
pub fn collect_files_with_extension(root: &Path, extension: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case(extension))
            {
                out.push(path);
            }
        }
    }

    out.sort();
    out
}
