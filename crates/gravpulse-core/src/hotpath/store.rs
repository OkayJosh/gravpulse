use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};

use crate::domain::pricing::PricingCatalog;
use crate::domain::value_objects::Provider;
use crate::hotpath::entities::{
    GraduatedJob, GraduatedJobSummary, JobRunRecord, JobStatus, ToolInvocation, ToolKind,
};
use crate::hotpath::extractor::{
    collect_antigravity_transcript_files, extract_antigravity_transcript_file, extract_claude_file,
    extract_codex_file, ExtractionOutput,
};
use crate::hotpath::manifest_scanner::default_hotpath_dir;
use crate::infrastructure::claude_repository::ClaudeJsonlRepository;
use crate::infrastructure::codex_repository::CodexJsonlRepository;
use crate::infrastructure::log_utils::collect_files_with_extension;

const EXTRACTOR_SCHEMA_VERSION: &str = "2";

fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA busy_timeout = 5000;
         CREATE TABLE IF NOT EXISTS hotpath_meta (
             key TEXT PRIMARY KEY,
             value TEXT NOT NULL
         );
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
             ON tool_invocations(source_path);
         CREATE TABLE IF NOT EXISTS graduated_jobs (
             slug TEXT PRIMARY KEY,
             bundle_dir TEXT NOT NULL,
             schedule_cron TEXT,
             schedule_label TEXT,
             baseline_cost_usd REAL NOT NULL,
             baseline_tokens INTEGER NOT NULL,
             status TEXT NOT NULL DEFAULT 'healthy',
             created_at TEXT NOT NULL,
             last_run_at TEXT,
             last_exit_code INTEGER,
             last_error_excerpt TEXT
         );
         CREATE TABLE IF NOT EXISTS job_runs (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             slug TEXT NOT NULL,
             started_at TEXT NOT NULL,
             duration_ms INTEGER NOT NULL,
             exit_code INTEGER NOT NULL,
             success INTEGER NOT NULL,
             avoided_cost_usd REAL NOT NULL,
             avoided_tokens INTEGER NOT NULL,
             stdout_excerpt TEXT,
             stderr_excerpt TEXT
         );
         CREATE INDEX IF NOT EXISTS idx_job_runs_slug_time
             ON job_runs(slug, id DESC);",
    )?;

    // Safe migration for existing telemetry.db files created before stdout_excerpt existed.
    let _ = conn.execute("ALTER TABLE job_runs ADD COLUMN stdout_excerpt TEXT", []);

    // Invalidate scanned_files cache when extractor logic changes (e.g. Antigravity unescaping fix).
    let stored_ver: Option<String> = conn
        .query_row(
            "SELECT value FROM hotpath_meta WHERE key = 'extractor_version'",
            [],
            |r| r.get(0),
        )
        .ok();
    if stored_ver.as_deref() != Some(EXTRACTOR_SCHEMA_VERSION) {
        conn.execute("DELETE FROM scanned_files", [])?;
        conn.execute("DELETE FROM tool_invocations", [])?;
        conn.execute(
            "INSERT OR REPLACE INTO hotpath_meta (key, value) VALUES ('extractor_version', ?1)",
            params![EXTRACTOR_SCHEMA_VERSION],
        )?;
    }
    Ok(())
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

fn open_initialized_db(db_path: &Path) -> Result<Connection, String> {
    if let Some(parent) = db_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create hotpath dir: {e}"))?;
    }
    let conn = Connection::open(db_path).map_err(|e| format!("open telemetry.db: {e}"))?;
    init_schema(&conn).map_err(|e| format!("init schema: {e}"))?;
    Ok(conn)
}

fn parse_rfc3339_utc(raw: Option<String>) -> Option<DateTime<Utc>> {
    raw.as_deref()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Utc))
}

/// Inserts or updates a graduated job definition while preserving existing schedule/run state
/// if already registered and not explicitly overridden.
pub fn upsert_graduated_job(db_path: &Path, job: &GraduatedJob) -> Result<(), String> {
    let conn = open_initialized_db(db_path)?;
    conn.execute(
        "INSERT INTO graduated_jobs (
            slug, bundle_dir, schedule_cron, schedule_label,
            baseline_cost_usd, baseline_tokens, status, created_at,
            last_run_at, last_exit_code, last_error_excerpt
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(slug) DO UPDATE SET
            bundle_dir = excluded.bundle_dir,
            schedule_cron = COALESCE(excluded.schedule_cron, graduated_jobs.schedule_cron),
            schedule_label = COALESCE(excluded.schedule_label, graduated_jobs.schedule_label),
            baseline_cost_usd = excluded.baseline_cost_usd,
            baseline_tokens = excluded.baseline_tokens,
            status = excluded.status",
        params![
            job.slug,
            job.bundle_dir,
            job.schedule_cron,
            job.schedule_label,
            job.baseline_cost_usd,
            job.baseline_tokens as i64,
            job.status.as_str(),
            job.created_at.to_rfc3339(),
            job.last_run_at.map(|t| t.to_rfc3339()),
            job.last_exit_code,
            job.last_error_excerpt,
        ],
    )
    .map_err(|e| format!("upsert graduated job: {e}"))?;
    Ok(())
}

/// Fetches a single graduated job by slug.
pub fn get_graduated_job(db_path: &Path, slug: &str) -> Result<Option<GraduatedJob>, String> {
    let conn = open_initialized_db(db_path)?;
    let mut stmt = conn
        .prepare(
            "SELECT slug, bundle_dir, schedule_cron, schedule_label,
                    baseline_cost_usd, baseline_tokens, status, created_at,
                    last_run_at, last_exit_code, last_error_excerpt
             FROM graduated_jobs WHERE slug = ?1",
        )
        .map_err(|e| e.to_string())?;

    let mut rows = stmt
        .query_map(params![slug], |r| {
            let status_raw: String = r.get(6)?;
            let created_raw: String = r.get(7)?;
            Ok(GraduatedJob {
                slug: r.get(0)?,
                bundle_dir: r.get(1)?,
                schedule_cron: r.get(2)?,
                schedule_label: r.get(3)?,
                baseline_cost_usd: r.get(4)?,
                baseline_tokens: r.get::<_, i64>(5)?.max(0) as u64,
                status: JobStatus::parse(&status_raw),
                created_at: parse_rfc3339_utc(Some(created_raw)).unwrap_or_else(Utc::now),
                last_run_at: parse_rfc3339_utc(r.get(8)?),
                last_exit_code: r.get(9)?,
                last_error_excerpt: r.get(10)?,
            })
        })
        .map_err(|e| e.to_string())?;

    match rows.next() {
        Some(Ok(job)) => Ok(Some(job)),
        Some(Err(e)) => Err(e.to_string()),
        None => Ok(None),
    }
}

/// Updates the schedule expression and human-readable label for a graduated job.
pub fn update_job_schedule(
    db_path: &Path,
    slug: &str,
    cron: Option<&str>,
    label: Option<&str>,
) -> Result<(), String> {
    let conn = open_initialized_db(db_path)?;
    let updated = conn
        .execute(
            "UPDATE graduated_jobs SET schedule_cron = ?2, schedule_label = ?3 WHERE slug = ?1",
            params![slug, cron, label],
        )
        .map_err(|e| format!("update job schedule: {e}"))?;
    if updated == 0 {
        return Err(format!("graduated job `{slug}` not found"));
    }
    Ok(())
}

/// Sets the health status of a graduated job (e.g., resuming after repair or pausing).
pub fn set_job_status(db_path: &Path, slug: &str, status: JobStatus) -> Result<(), String> {
    let conn = open_initialized_db(db_path)?;
    let updated = conn
        .execute(
            "UPDATE graduated_jobs SET status = ?2, last_error_excerpt = CASE WHEN ?2 = 'healthy' THEN NULL ELSE last_error_excerpt END WHERE slug = ?1",
            params![slug, status.as_str()],
        )
        .map_err(|e| format!("set job status: {e}"))?;
    if updated == 0 {
        return Err(format!("graduated job `{slug}` not found"));
    }
    Ok(())
}

/// Records a deterministic execution of a graduated job and updates its latest health status.
pub fn record_job_run(db_path: &Path, run: &JobRunRecord) -> Result<(), String> {
    let mut conn = open_initialized_db(db_path)?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO job_runs (
            slug, started_at, duration_ms, exit_code, success,
            avoided_cost_usd, avoided_tokens, stdout_excerpt, stderr_excerpt
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            run.slug,
            run.started_at.to_rfc3339(),
            run.duration_ms as i64,
            run.exit_code,
            i64::from(run.success),
            run.avoided_cost_usd,
            run.avoided_tokens as i64,
            run.stdout_excerpt,
            run.stderr_excerpt,
        ],
    )
    .map_err(|e| format!("insert job run: {e}"))?;

    let next_status = if run.success {
        JobStatus::Healthy
    } else {
        JobStatus::NeedsRepair
    };
    tx.execute(
        "UPDATE graduated_jobs
         SET last_run_at = ?2,
             last_exit_code = ?3,
             last_error_excerpt = ?4,
             status = ?5
         WHERE slug = ?1",
        params![
            run.slug,
            run.started_at.to_rfc3339(),
            run.exit_code,
            if run.success { None } else { run.stderr_excerpt.as_deref() },
            next_status.as_str(),
        ],
    )
    .map_err(|e| format!("update job after run: {e}"))?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

/// Fetches the most recent `limit` executions of a graduated job (newest first).
pub fn load_job_run_history(
    db_path: &Path,
    slug: &str,
    limit: usize,
) -> Result<Vec<JobRunRecord>, String> {
    if !db_path.is_file() {
        return Ok(Vec::new());
    }
    let conn = open_initialized_db(db_path)?;
    let mut stmt = conn
        .prepare(
            "SELECT slug, started_at, duration_ms, exit_code, success,
                    avoided_cost_usd, avoided_tokens, stdout_excerpt, stderr_excerpt
             FROM job_runs
             WHERE slug = ?1
             ORDER BY id DESC
             LIMIT ?2",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map(params![slug, limit as i64], |r| {
            let started_raw: String = r.get(1)?;
            Ok(JobRunRecord {
                slug: r.get(0)?,
                started_at: parse_rfc3339_utc(Some(started_raw)).unwrap_or_else(Utc::now),
                duration_ms: r.get::<_, i64>(2)?.max(0) as u64,
                exit_code: r.get(3)?,
                success: r.get::<_, i64>(4)? != 0,
                avoided_cost_usd: r.get(5)?,
                avoided_tokens: r.get::<_, i64>(6)?.max(0) as u64,
                stdout_excerpt: r.get(7)?,
                stderr_excerpt: r.get(8)?,
            })
        })
        .map_err(|e| e.to_string())?;

    Ok(rows.flatten().collect())
}

/// Loads all graduated jobs with aggregated run counts, streaks, and cumulative avoided spend.
pub fn load_graduated_job_summaries(db_path: &Path) -> Result<Vec<GraduatedJobSummary>, String> {
    if !db_path.is_file() {
        return Ok(Vec::new());
    }
    let conn = open_initialized_db(db_path)?;
    let mut job_stmt = conn
        .prepare(
            "SELECT slug, bundle_dir, schedule_cron, schedule_label,
                    baseline_cost_usd, baseline_tokens, status,
                    last_run_at, last_exit_code, last_error_excerpt
             FROM graduated_jobs
             ORDER BY created_at DESC",
        )
        .map_err(|e| e.to_string())?;

    struct GraduatedJobRow {
        slug: String,
        bundle_dir: String,
        schedule_cron: Option<String>,
        schedule_label: Option<String>,
        baseline_cost_usd: f64,
        baseline_tokens: u64,
        status: JobStatus,
        last_run_at: Option<DateTime<Utc>>,
        last_exit_code: Option<i32>,
        last_error_excerpt: Option<String>,
    }

    let jobs: Vec<GraduatedJobRow> = job_stmt
        .query_map([], |r| {
            let status_raw: String = r.get(6)?;
            Ok(GraduatedJobRow {
                slug: r.get(0)?,
                bundle_dir: r.get(1)?,
                schedule_cron: r.get(2)?,
                schedule_label: r.get(3)?,
                baseline_cost_usd: r.get(4)?,
                baseline_tokens: r.get::<_, i64>(5)?.max(0) as u64,
                status: JobStatus::parse(&status_raw),
                last_run_at: parse_rfc3339_utc(r.get(7)?),
                last_exit_code: r.get(8)?,
                last_error_excerpt: r.get(9)?,
            })
        })
        .map_err(|e| e.to_string())?
        .flatten()
        .collect();

    let mut run_stmt = conn
        .prepare(
            "SELECT success, avoided_cost_usd, avoided_tokens
             FROM job_runs
             WHERE slug = ?1
             ORDER BY id DESC",
        )
        .map_err(|e| e.to_string())?;

    let mut summaries = Vec::with_capacity(jobs.len());
    for GraduatedJobRow {
        slug,
        bundle_dir,
        schedule_cron,
        schedule_label,
        baseline_cost_usd,
        baseline_tokens,
        status,
        last_run_at,
        last_exit_code,
        last_error_excerpt,
    } in jobs
    {
        let mut total_runs: u64 = 0;
        let mut successful_runs: u64 = 0;
        let mut streak_runs: u64 = 0;
        let mut streak_open = true;
        let mut total_avoided_cost_usd: f64 = 0.0;
        let mut total_avoided_tokens: u64 = 0;

        let rows = run_stmt
            .query_map(params![&slug], |r| {
                Ok((
                    r.get::<_, i64>(0)? != 0,
                    r.get::<_, f64>(1)?,
                    r.get::<_, i64>(2)?.max(0) as u64,
                ))
            })
            .map_err(|e| e.to_string())?;

        for (ok, saved_usd, saved_tok) in rows.flatten() {
            total_runs += 1;
            if ok {
                successful_runs += 1;
                total_avoided_cost_usd += saved_usd;
                total_avoided_tokens += saved_tok;
                if streak_open {
                    streak_runs += 1;
                }
            } else {
                streak_open = false;
            }
        }

        summaries.push(GraduatedJobSummary {
            slug,
            bundle_dir,
            schedule_cron,
            schedule_label,
            status,
            total_runs,
            successful_runs,
            streak_runs,
            baseline_cost_usd,
            baseline_tokens,
            total_avoided_cost_usd: (total_avoided_cost_usd * 100.0).round() / 100.0,
            total_avoided_tokens,
            last_run_at,
            last_exit_code,
            last_error_excerpt,
        });
    }

    Ok(summaries)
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

    #[test]
    fn tracks_graduated_job_runs_streaks_and_repair_transitions() {
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("telemetry.db");

        let job = GraduatedJob {
            slug: "ci-triage".to_string(),
            bundle_dir: "/tmp/.hotpath/skills/ci-triage".to_string(),
            schedule_cron: Some("0 9 * * 1-5".to_string()),
            schedule_label: Some("Mon–Fri 09:00".to_string()),
            baseline_cost_usd: 0.42,
            baseline_tokens: 38_200,
            status: JobStatus::Healthy,
            created_at: Utc::now(),
            last_run_at: None,
            last_exit_code: None,
            last_error_excerpt: None,
        };
        upsert_graduated_job(&db, &job).unwrap();

        for _ in 0..3 {
            record_job_run(
                &db,
                &JobRunRecord {
                    slug: "ci-triage".to_string(),
                    started_at: Utc::now(),
                    duration_ms: 820,
                    exit_code: 0,
                    success: true,
                    avoided_cost_usd: 0.42,
                    avoided_tokens: 38_200,
                    stdout_excerpt: Some("all checks passed".to_string()),
                    stderr_excerpt: None,
                },
            )
            .unwrap();
        }

        let summaries = load_graduated_job_summaries(&db).unwrap();
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].status, JobStatus::Healthy);
        assert_eq!(summaries[0].total_runs, 3);
        assert_eq!(summaries[0].streak_runs, 3);
        assert!((summaries[0].total_avoided_cost_usd - 1.26).abs() < 0.01);
        assert_eq!(summaries[0].total_avoided_tokens, 114_600);

        // Simulate drift failure on Day 14 -> NeedsRepair & streak resets to 0
        record_job_run(
            &db,
            &JobRunRecord {
                slug: "ci-triage".to_string(),
                started_at: Utc::now(),
                duration_ms: 410,
                exit_code: 5,
                success: false,
                avoided_cost_usd: 0.0,
                avoided_tokens: 0,
                stdout_excerpt: None,
                stderr_excerpt: Some("jq: error: Cannot iterate over null".to_string()),
            },
        )
        .unwrap();

        let after_fail = load_graduated_job_summaries(&db).unwrap();
        assert_eq!(after_fail[0].status, JobStatus::NeedsRepair);
        assert_eq!(after_fail[0].streak_runs, 0);
        assert_eq!(after_fail[0].last_exit_code, Some(5));
        assert!(after_fail[0]
            .last_error_excerpt
            .as_deref()
            .unwrap()
            .contains("jq: error"));

        // Resume after repair -> Healthy
        set_job_status(&db, "ci-triage", JobStatus::Healthy).unwrap();
        let resumed = get_graduated_job(&db, "ci-triage").unwrap().unwrap();
        assert_eq!(resumed.status, JobStatus::Healthy);
        assert!(resumed.last_error_excerpt.is_none());
    }
}
