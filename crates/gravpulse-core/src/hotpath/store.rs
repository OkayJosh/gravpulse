use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};

use crate::domain::pricing::PricingCatalog;
use crate::domain::value_objects::Provider;
use crate::hotpath::entities::{ToolInvocation, ToolKind};
use crate::hotpath::extractor::{
    collect_antigravity_transcript_files, extract_antigravity_transcript_file, extract_claude_file,
    extract_codex_file, ExtractionOutput,
};
use crate::hotpath::manifest_scanner::default_hotpath_dir;
use crate::infrastructure::claude_repository::ClaudeJsonlRepository;
use crate::infrastructure::codex_repository::CodexJsonlRepository;
use crate::infrastructure::log_utils::collect_files_with_extension;

fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA busy_timeout = 5000;
         CREATE TABLE IF NOT EXISTS scanned_files (
             path TEXT PRIMARY KEY,
             mtime_secs INTEGER NOT NULL,
             size_bytes INTEGER NOT NULL,
             redacted_secrets INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS tool_invocations (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             source_path TEXT NOT NULL,
             provider TEXT NOT NULL,
             session_id TEXT NOT NULL,
             project TEXT,
             timestamp TEXT,
             tool_kind TEXT NOT NULL,
             tool_name TEXT NOT NULL,
             payload_redacted TEXT NOT NULL,
             is_error INTEGER NOT NULL,
             attributed_cost_usd REAL NOT NULL,
             estimated_tokens INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_tool_invocations_source
             ON tool_invocations(source_path);",
    )
}

fn file_sig(path: &Path) -> Option<(i64, i64)> {
    let meta = fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    let size = meta.len() as i64;
    Some((mtime, size))
}

fn kind_to_str(k: ToolKind) -> &'static str {
    match k {
        ToolKind::Shell => "shell",
        ToolKind::Mcp => "mcp",
        ToolKind::Skill => "skill",
        ToolKind::Builtin => "builtin",
    }
}

fn str_to_kind(s: &str) -> ToolKind {
    match s {
        "shell" => ToolKind::Shell,
        "mcp" => ToolKind::Mcp,
        "skill" => ToolKind::Skill,
        _ => ToolKind::Builtin,
    }
}

pub fn default_telemetry_db_path() -> Option<PathBuf> {
    default_hotpath_dir().map(|d| d.join("telemetry.db"))
}

/// Incrementally syncs local Claude & Codex log files into a SQLite WAL cache keyed by
/// `(mtime, size)`, then loads all redacted `ToolInvocation`s in milliseconds.
pub fn sync_and_load_local_invocations(
    db_path: &Path,
    pricing: &PricingCatalog,
) -> Result<ExtractionOutput, String> {
    if let Some(parent) = db_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create hotpath dir: {e}"))?;
    }
    let mut conn = Connection::open(db_path).map_err(|e| format!("open telemetry.db: {e}"))?;
    init_schema(&conn).map_err(|e| format!("init schema: {e}"))?;

    let mut cached_files: HashMap<String, (i64, i64)> = HashMap::new();
    {
        let mut stmt = conn
            .prepare("SELECT path, mtime_secs, size_bytes FROM scanned_files")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))
            .map_err(|e| e.to_string())?;
        for row in rows.flatten() {
            cached_files.insert(row.0, (row.1, row.2));
        }
    }

    #[derive(Clone, Copy)]
    enum SourceKind {
        Claude,
        Codex,
        Antigravity,
    }

    let mut targets: Vec<(PathBuf, SourceKind)> = Vec::new();
    if let Ok(claude) = ClaudeJsonlRepository::default_local() {
        for f in collect_files_with_extension(claude.projects_dir(), "jsonl") {
            targets.push((f, SourceKind::Claude));
        }
    }
    if let Ok(codex) = CodexJsonlRepository::default_local() {
        for f in collect_files_with_extension(codex.sessions_dir(), "jsonl") {
            targets.push((f, SourceKind::Codex));
        }
    }
    for f in collect_antigravity_transcript_files() {
        targets.push((f, SourceKind::Antigravity));
    }

    let mut changed: Vec<(String, i64, i64, ExtractionOutput)> = Vec::new();
    for (path, kind) in targets {
        let Some((mtime, size)) = file_sig(&path) else {
            continue;
        };
        let key = path.to_string_lossy().to_string();
        if cached_files.get(&key) == Some(&(mtime, size)) {
            continue;
        }
        let parsed = match kind {
            SourceKind::Claude => extract_claude_file(&path, pricing),
            SourceKind::Codex => extract_codex_file(&path),
            SourceKind::Antigravity => extract_antigravity_transcript_file(&path, pricing),
        };
        changed.push((key, mtime, size, parsed));
    }

    if !changed.is_empty() {
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for (key, mtime, size, parsed) in changed {
            tx.execute(
                "DELETE FROM tool_invocations WHERE source_path = ?1",
                params![key],
            )
            .map_err(|e| e.to_string())?;
            tx.execute(
                "INSERT OR REPLACE INTO scanned_files (path, mtime_secs, size_bytes, redacted_secrets)
                 VALUES (?1, ?2, ?3, ?4)",
                params![key, mtime, size, parsed.redacted_secrets as i64],
            )
            .map_err(|e| e.to_string())?;
            let mut ins = tx
                .prepare_cached(
                    "INSERT INTO tool_invocations (
                        source_path, provider, session_id, project, timestamp,
                        tool_kind, tool_name, payload_redacted, is_error,
                        attributed_cost_usd, estimated_tokens
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                )
                .map_err(|e| e.to_string())?;
            for inv in parsed.invocations {
                let ts_str = inv.timestamp.map(|t| t.to_rfc3339());
                ins.execute(params![
                    key,
                    inv.provider.slug(),
                    inv.session_id,
                    inv.project,
                    ts_str,
                    kind_to_str(inv.tool_kind),
                    inv.tool_name,
                    inv.payload_redacted,
                    i64::from(inv.is_error),
                    inv.attributed_cost_usd,
                    inv.estimated_tokens as i64,
                ])
                .map_err(|e| e.to_string())?;
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
    }

    load_all_from_conn(&conn).map_err(|e| e.to_string())
}

fn load_all_from_conn(conn: &Connection) -> rusqlite::Result<ExtractionOutput> {
    let redacted_secrets: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(redacted_secrets), 0) FROM scanned_files",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let mut stmt = conn.prepare(
        "SELECT provider, session_id, project, timestamp, tool_kind, tool_name,
                payload_redacted, is_error, attributed_cost_usd, estimated_tokens
         FROM tool_invocations",
    )?;
    let rows = stmt.query_map([], |r| {
        let provider_raw: String = r.get(0)?;
        let ts_raw: Option<String> = r.get(3)?;
        let ts = ts_raw
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc));
        let kind_raw: String = r.get(4)?;
        Ok(ToolInvocation {
            provider: Provider::parse(&provider_raw).unwrap_or(Provider::Claude),
            session_id: r.get(1)?,
            project: r.get(2)?,
            timestamp: ts,
            tool_kind: str_to_kind(&kind_raw),
            tool_name: r.get(5)?,
            payload_redacted: r.get(6)?,
            is_error: r.get::<_, i64>(7)? != 0,
            attributed_cost_usd: r.get(8)?,
            estimated_tokens: r.get::<_, i64>(9)?.max(0) as u64,
        })
    })?;

    let mut invocations = Vec::new();
    for row in rows.flatten() {
        invocations.push(row);
    }

    Ok(ExtractionOutput {
        invocations,
        redacted_secrets: redacted_secrets.max(0) as usize,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn initializes_sqlite_wal_store_cleanly() {
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("telemetry.db");
        let conn = Connection::open(&db).unwrap();
        init_schema(&conn).unwrap();
        let loaded = load_all_from_conn(&conn).unwrap();
        assert_eq!(loaded.invocations.len(), 0);
        assert_eq!(loaded.redacted_secrets, 0);
    }
}
