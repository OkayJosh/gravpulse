use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use chrono::{DateTime, Datelike, Local};
use rusqlite::{Connection, OpenFlags};

use crate::domain::entities::ApiCallRecord;
use crate::domain::repository::{ConversationRepository, DomainError};
use crate::domain::value_objects::{normalize_project_name, MonthKey};
use crate::infrastructure::protobuf_decoder::decode_gen_metadata;

type FileCache = HashMap<PathBuf, (SystemTime, u64, Vec<ApiCallRecord>)>;

/// Concrete DDD repository adapter reading local Antigravity SQLite conversation DBs
/// with an incremental `(mtime, size)` cache so unchanged multi-GB DBs are never re-parsed.
#[derive(Debug, Clone)]
pub struct SqliteConversationRepository {
    conversations_dir: PathBuf,
    cache: Arc<Mutex<FileCache>>,
}

impl SqliteConversationRepository {
    pub fn new(conversations_dir: PathBuf) -> Self {
        Self {
            conversations_dir,
            cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Resolves the conversations directory from `ANTIGRAVITY_CONVERSATIONS_DIR`
    /// or defaults to `~/.gemini/antigravity/conversations`.
    pub fn default_local() -> Result<Self, DomainError> {
        if let Ok(override_dir) = std::env::var("ANTIGRAVITY_CONVERSATIONS_DIR") {
            let trimmed = override_dir.trim();
            if !trimmed.is_empty() {
                return Ok(Self::new(PathBuf::from(trimmed)));
            }
        }
        let home = dirs::home_dir().ok_or_else(|| {
            DomainError::DirectoryNotFound("unable to determine home directory".to_string())
        })?;
        Ok(Self::new(
            home.join(".gemini").join("antigravity").join("conversations"),
        ))
    }

    pub fn conversations_dir(&self) -> &Path {
        &self.conversations_dir
    }

    fn extract_project_from_blob(bytes: &[u8]) -> Option<String> {
        let needle = b"file:///";
        let start = bytes.windows(needle.len()).position(|w| w == needle)?;
        let slice = &bytes[start..];
        let end = slice
            .iter()
            .position(|&b| b < 0x20 || b == b'"' || b == b'\'' || b >= 0x7f)
            .unwrap_or(slice.len());
        let uri = std::str::from_utf8(&slice[..end]).ok()?;
        normalize_project_name(uri)
    }

    fn read_project_hint(conn: &Connection) -> Option<String> {
        let mut stmt = conn
            .prepare("SELECT data FROM trajectory_metadata_blob LIMIT 1")
            .ok()?;
        let blob: Vec<u8> = stmt.query_row([], |row| row.get(0)).ok()?;
        Self::extract_project_from_blob(&blob)
    }

    fn read_single_db(path: &Path, modified: SystemTime) -> Vec<ApiCallRecord> {
        let dt: DateTime<Local> = modified.into();
        let Some(month) = MonthKey::new(dt.year(), dt.month()) else {
            return Vec::new();
        };

        let Ok(conn) = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        ) else {
            return Vec::new();
        };
        let _ = conn.busy_timeout(std::time::Duration::from_millis(250));

        let session_id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::to_string);
        let project = Self::read_project_hint(&conn);

        let Ok(mut stmt) = conn.prepare("SELECT data FROM gen_metadata") else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], |row| row.get::<_, Vec<u8>>(0)) else {
            return Vec::new();
        };

        let mut records = Vec::new();
        for blob in rows.flatten() {
            if let Some(mut rec) = decode_gen_metadata(&blob, month) {
                rec.session_id = session_id.clone();
                rec.project = project.clone();
                records.push(rec);
            }
        }
        records
    }
}

impl ConversationRepository for SqliteConversationRepository {
    fn load_all_calls(&self) -> Result<Vec<ApiCallRecord>, DomainError> {
        if !self.conversations_dir.exists() {
            return Err(DomainError::DirectoryNotFound(
                self.conversations_dir.display().to_string(),
            ));
        }

        let entries = fs::read_dir(&self.conversations_dir)
            .map_err(|e| DomainError::Storage(e.to_string()))?;

        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let mut all_records = Vec::new();
        let mut seen_paths = std::collections::HashSet::new();

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("db") {
                continue;
            }
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            let Ok(modified) = meta.modified() else {
                continue;
            };
            let size = meta.len();
            seen_paths.insert(path.clone());

            if let Some((cached_mtime, cached_size, cached_records)) = cache.get(&path) {
                if *cached_mtime == modified && *cached_size == size {
                    all_records.extend(cached_records.iter().cloned());
                    continue;
                }
            }

            let parsed = Self::read_single_db(&path, modified);
            all_records.extend(parsed.iter().cloned());
            cache.insert(path, (modified, size, parsed));
        }

        cache.retain(|k, _| seen_paths.contains(k));
        Ok(all_records)
    }
}
