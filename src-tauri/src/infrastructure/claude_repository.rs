use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::domain::entities::ApiCallRecord;
use crate::domain::repository::{ConversationRepository, DomainError};
use crate::domain::value_objects::{
    normalize_project_name, ModelId, MonthKey, Provider, RequestId, TokenCount,
};
use crate::infrastructure::log_utils::{
    collect_files_with_extension, file_mtime_month, parse_rfc3339_month,
};

/// Repository adapter reading local Claude Code JSONL transcripts (`~/.claude/projects/**/*.jsonl`).
#[derive(Debug, Clone)]
pub struct ClaudeJsonlRepository {
    projects_dir: PathBuf,
}

impl ClaudeJsonlRepository {
    pub fn new(projects_dir: PathBuf) -> Self {
        Self { projects_dir }
    }

    /// Resolves from `CLAUDE_PROJECTS_DIR`, `$CLAUDE_CONFIG_DIR/projects`, or `~/.claude/projects`.
    pub fn default_local() -> Result<Self, DomainError> {
        if let Ok(override_dir) = std::env::var("CLAUDE_PROJECTS_DIR") {
            let trimmed = override_dir.trim();
            if !trimmed.is_empty() {
                return Ok(Self::new(PathBuf::from(trimmed)));
            }
        }
        if let Ok(config_dir) = std::env::var("CLAUDE_CONFIG_DIR") {
            let trimmed = config_dir.trim();
            if !trimmed.is_empty() {
                return Ok(Self::new(PathBuf::from(trimmed).join("projects")));
            }
        }
        let home = dirs::home_dir().ok_or_else(|| {
            DomainError::DirectoryNotFound("unable to determine home directory".to_string())
        })?;
        Ok(Self::new(home.join(".claude").join("projects")))
    }

    pub fn projects_dir(&self) -> &Path {
        &self.projects_dir
    }

    /// Parses a single Claude Code JSONL file, keeping the highest-token / final snapshot
    /// for each streaming `message.id` so partial streaming chunks never double-count.
    pub fn parse_file(path: &Path) -> Vec<ApiCallRecord> {
        let fallback_month = file_mtime_month(path);
        let Ok(file) = File::open(path) else {
            return Vec::new();
        };
        let reader = BufReader::new(file);

        let mut deduped: HashMap<String, ApiCallRecord> = HashMap::new();
        let mut anonymous: Vec<ApiCallRecord> = Vec::new();
        let file_stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("session")
            .to_string();
        let mut session_project: Option<String> = None;

        for (line_idx, line) in reader.lines().enumerate() {
            let Ok(line) = line else {
                continue;
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            // Fast substring pre-filter skips large tool-result / user lines.
            if !trimmed.contains("\"assistant\"")
                && !(session_project.is_none() && trimmed.contains("\"cwd\""))
            {
                continue;
            }
            let Ok(obj) = serde_json::from_str::<Value>(trimmed) else {
                continue;
            };

            if let Some(cwd) = obj.get("cwd").and_then(Value::as_str) {
                if session_project.is_none() {
                    session_project = normalize_project_name(cwd);
                }
            }

            if obj.get("type").and_then(Value::as_str) != Some("assistant") {
                continue;
            }
            let Some(msg) = obj.get("message").and_then(Value::as_object) else {
                continue;
            };
            let model_raw = msg
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            if model_raw.eq_ignore_ascii_case("<synthetic>") {
                continue;
            }
            let Some(usage) = msg.get("usage").and_then(Value::as_object) else {
                continue;
            };

            let input_base = usage
                .get("input_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let cache_create = usage
                .get("cache_creation_input_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let cache_read = usage
                .get("cache_read_input_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let output_tokens = usage
                .get("output_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);

            let input_uncached = input_base.saturating_add(cache_create);
            if input_uncached == 0 && cache_read == 0 && output_tokens == 0 {
                continue;
            }

            let month: Option<MonthKey> = obj
                .get("timestamp")
                .and_then(Value::as_str)
                .and_then(parse_rfc3339_month)
                .or(fallback_month);
            let Some(month) = month else {
                continue;
            };

            let raw_id = msg
                .get("id")
                .and_then(Value::as_str)
                .or_else(|| obj.get("requestId").and_then(Value::as_str))
                .map(str::trim)
                .filter(|s| !s.is_empty());

            let req_id_str = raw_id.map(|id| format!("claude:{id}"));
            let record = ApiCallRecord {
                provider: Provider::Claude,
                request_id: req_id_str
                    .as_deref()
                    .and_then(RequestId::new)
                    .or_else(|| RequestId::new(format!("claude:{file_stem}:{line_idx}"))),
                session_id: Some(file_stem.clone()),
                project: session_project.clone(),
                model_id: ModelId::new(model_raw),
                month,
                input_uncached: TokenCount::new(input_uncached),
                input_cached: TokenCount::new(cache_read),
                output_total: TokenCount::new(output_tokens),
                reasoning_tokens: TokenCount::ZERO,
            };

            if let Some(key) = req_id_str {
                let should_replace = deduped
                    .get(&key)
                    .is_none_or(|prev| record.total_tokens() >= prev.total_tokens());
                if should_replace {
                    deduped.insert(key, record);
                }
            } else {
                anonymous.push(record);
            }
        }

        let mut records: Vec<ApiCallRecord> = deduped.into_values().collect();
        records.extend(anonymous);
        records
    }
}

impl ConversationRepository for ClaudeJsonlRepository {
    fn load_all_calls(&self) -> Result<Vec<ApiCallRecord>, DomainError> {
        if !self.projects_dir.exists() {
            return Err(DomainError::DirectoryNotFound(
                self.projects_dir.display().to_string(),
            ));
        }

        let mut all_records = Vec::new();
        for path in collect_files_with_extension(&self.projects_dir, "jsonl") {
            all_records.extend(Self::parse_file(&path));
        }
        Ok(all_records)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn parses_and_deduplicates_streaming_claude_jsonl() {
        let mut tmp = NamedTempFile::new().unwrap();
        writeln!(
            tmp,
            r#"{{"type":"assistant","cwd":"/home/josh/scarlet-worktrees/fix/apps","timestamp":"2026-11-10T12:00:00Z","message":{{"id":"syn-1","model":"<synthetic>","usage":{{"input_tokens":0,"output_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}}}}}"#
        )
        .unwrap();
        writeln!(
            tmp,
            r#"{{"type":"assistant","cwd":"/home/josh/scarlet-worktrees/fix/apps","timestamp":"2026-11-10T12:01:00Z","message":{{"id":"msg_01","model":"claude-sonnet-5-6","usage":{{"input_tokens":100,"cache_creation_input_tokens":500,"cache_read_input_tokens":2000,"output_tokens":25}}}}}}"#
        )
        .unwrap();
        writeln!(
            tmp,
            r#"{{"type":"assistant","cwd":"/home/josh/scarlet-worktrees/fix/apps","timestamp":"2026-11-10T12:01:05Z","message":{{"id":"msg_01","model":"claude-sonnet-5-6","usage":{{"input_tokens":100,"cache_creation_input_tokens":500,"cache_read_input_tokens":2000,"output_tokens":340}}}}}}"#
        )
        .unwrap();
        writeln!(
            tmp,
            r#"{{"type":"user","timestamp":"2026-11-10T12:02:00Z","message":{{"role":"user","content":"hi"}}}}"#
        )
        .unwrap();

        let records = ClaudeJsonlRepository::parse_file(tmp.path());
        assert_eq!(records.len(), 1);
        let rec = &records[0];
        assert_eq!(rec.provider, Provider::Claude);
        assert_eq!(rec.project.as_deref(), Some("scarlet"));
        assert_eq!(rec.model_id.as_str(), "claude-sonnet-5-6");
        assert_eq!(rec.month, MonthKey::new(2026, 11).unwrap());
        assert_eq!(rec.input_uncached.value(), 600);
        assert_eq!(rec.input_cached.value(), 2000);
        assert_eq!(rec.output_total.value(), 340);
    }
}
