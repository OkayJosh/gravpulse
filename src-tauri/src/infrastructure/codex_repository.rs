use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use serde_json::Value;

use crate::domain::entities::ApiCallRecord;
use crate::domain::repository::{ConversationRepository, DomainError};
use crate::domain::value_objects::{
    normalize_project_name, ModelId, MonthKey, Provider, RequestId, TokenCount,
};
use crate::infrastructure::log_utils::{
    collect_files_with_extension, file_mtime_month, parse_rfc3339_month,
};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct TokenUsageTotals {
    input_tokens: u64,
    cached_input_tokens: u64,
    output_tokens: u64,
    reasoning_output_tokens: u64,
}

impl TokenUsageTotals {
    fn from_value(val: &Value) -> Option<Self> {
        let obj = val.as_object()?;
        Some(Self {
            input_tokens: obj.get("input_tokens").and_then(Value::as_u64).unwrap_or(0),
            cached_input_tokens: obj
                .get("cached_input_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            output_tokens: obj
                .get("output_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            reasoning_output_tokens: obj
                .get("reasoning_output_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        })
    }

    fn is_zero(self) -> bool {
        self.input_tokens == 0 && self.cached_input_tokens == 0 && self.output_tokens == 0
    }
}

type CodexFileCache = HashMap<PathBuf, (SystemTime, u64, Vec<ApiCallRecord>)>;

/// Repository adapter reading local OpenAI Codex CLI session JSONL logs (`~/.codex/sessions/**/*.jsonl`)
/// with an incremental `(mtime, size)` cache.
#[derive(Debug, Clone)]
pub struct CodexJsonlRepository {
    sessions_dir: PathBuf,
    cache: Arc<Mutex<CodexFileCache>>,
}

impl CodexJsonlRepository {
    pub fn new(sessions_dir: PathBuf) -> Self {
        Self {
            sessions_dir,
            cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Resolves from `CODEX_SESSIONS_DIR`, `$CODEX_HOME/sessions`, or `~/.codex/sessions`.
    pub fn default_local() -> Result<Self, DomainError> {
        if let Ok(override_dir) = std::env::var("CODEX_SESSIONS_DIR") {
            let trimmed = override_dir.trim();
            if !trimmed.is_empty() {
                return Ok(Self::new(PathBuf::from(trimmed)));
            }
        }
        if let Ok(codex_home) = std::env::var("CODEX_HOME") {
            let trimmed = codex_home.trim();
            if !trimmed.is_empty() {
                return Ok(Self::new(PathBuf::from(trimmed).join("sessions")));
            }
        }
        let home = dirs::home_dir().ok_or_else(|| {
            DomainError::DirectoryNotFound("unable to determine home directory".to_string())
        })?;
        Ok(Self::new(home.join(".codex").join("sessions")))
    }

    pub fn sessions_dir(&self) -> &Path {
        &self.sessions_dir
    }

    pub fn parse_file(path: &Path) -> Vec<ApiCallRecord> {
        let fallback_month = file_mtime_month(path);
        let Ok(file) = File::open(path) else {
            return Vec::new();
        };
        let reader = BufReader::new(file);

        let mut session_id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("codex-session")
            .to_string();
        let mut session_project: Option<String> = None;
        let mut current_model = "gpt-5-codex".to_string();
        let mut prev_total: Option<TokenUsageTotals> = None;
        let mut records = Vec::new();

        for (line_idx, line) in reader.lines().enumerate() {
            let Ok(line) = line else {
                continue;
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            // Fast substring pre-filter skips huge tool-output / diff JSON lines (20x+ faster).
            if !trimmed.contains("token_count")
                && !trimmed.contains("session_meta")
                && !trimmed.contains("turn_context")
            {
                continue;
            }
            let Ok(obj) = serde_json::from_str::<Value>(trimmed) else {
                continue;
            };

            let event_type = obj.get("type").and_then(Value::as_str);
            let Some(payload) = obj.get("payload") else {
                continue;
            };

            match event_type {
                Some("session_meta") => {
                    if let Some(id) = payload.get("id").and_then(Value::as_str) {
                        let t = id.trim();
                        if !t.is_empty() {
                            session_id = t.to_string();
                        }
                    }
                    if let Some(cwd) = payload.get("cwd").and_then(Value::as_str) {
                        session_project = normalize_project_name(cwd);
                    }
                    if let Some(model) = payload.get("model").and_then(Value::as_str) {
                        let t = model.trim();
                        if !t.is_empty() {
                            current_model = t.to_string();
                        }
                    }
                }
                Some("turn_context") => {
                    if let Some(model) = payload.get("model").and_then(Value::as_str) {
                        let t = model.trim();
                        if !t.is_empty() {
                            current_model = t.to_string();
                        }
                    }
                    if session_project.is_none() {
                        if let Some(cwd) = payload.get("cwd").and_then(Value::as_str) {
                            session_project = normalize_project_name(cwd);
                        }
                    }
                }
                Some("event_msg") => {
                    if payload.get("type").and_then(Value::as_str) != Some("token_count") {
                        continue;
                    }
                    let Some(info) = payload.get("info").and_then(Value::as_object) else {
                        continue;
                    };

                    let total = info
                        .get("total_token_usage")
                        .and_then(TokenUsageTotals::from_value);
                    let last = info
                        .get("last_token_usage")
                        .and_then(TokenUsageTotals::from_value);

                    let (delta, req_id) = match (total, last) {
                        (Some(tot), last_opt) => {
                            if let Some(prev) = prev_total {
                                if tot == prev {
                                    continue;
                                }
                                let delta = if tot.input_tokens >= prev.input_tokens
                                    && tot.cached_input_tokens >= prev.cached_input_tokens
                                    && tot.output_tokens >= prev.output_tokens
                                {
                                    TokenUsageTotals {
                                        input_tokens: tot.input_tokens - prev.input_tokens,
                                        cached_input_tokens: tot.cached_input_tokens
                                            - prev.cached_input_tokens,
                                        output_tokens: tot.output_tokens - prev.output_tokens,
                                        reasoning_output_tokens: tot
                                            .reasoning_output_tokens
                                            .saturating_sub(prev.reasoning_output_tokens),
                                    }
                                } else {
                                    last_opt.unwrap_or(tot)
                                };
                                prev_total = Some(tot);
                                (
                                    delta,
                                    format!(
                                        "codex:{session_id}:{}:{}:{}",
                                        tot.input_tokens, tot.cached_input_tokens, tot.output_tokens
                                    ),
                                )
                            } else {
                                prev_total = Some(tot);
                                (
                                    last_opt.unwrap_or(tot),
                                    format!(
                                        "codex:{session_id}:{}:{}:{}",
                                        tot.input_tokens, tot.cached_input_tokens, tot.output_tokens
                                    ),
                                )
                            }
                        }
                        (None, Some(last_u)) => (last_u, format!("codex:{session_id}:{line_idx}")),
                        (None, None) => continue,
                    };

                    if delta.is_zero() {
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

                    let input_uncached = delta.input_tokens.saturating_sub(delta.cached_input_tokens);
                    records.push(ApiCallRecord {
                        provider: Provider::Codex,
                        request_id: RequestId::new(req_id),
                        session_id: Some(session_id.clone()),
                        project: session_project.clone(),
                        model_id: ModelId::new(&current_model),
                        month,
                        input_uncached: TokenCount::new(input_uncached),
                        input_cached: TokenCount::new(delta.cached_input_tokens),
                        output_total: TokenCount::new(delta.output_tokens),
                        reasoning_tokens: TokenCount::new(delta.reasoning_output_tokens),
                    });
                }
                _ => {}
            }
        }

        records
    }
}

impl ConversationRepository for CodexJsonlRepository {
    fn load_all_calls(&self) -> Result<Vec<ApiCallRecord>, DomainError> {
        if !self.sessions_dir.exists() {
            return Err(DomainError::DirectoryNotFound(
                self.sessions_dir.display().to_string(),
            ));
        }

        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let mut all_records = Vec::new();
        let mut seen_paths = HashSet::new();

        for path in collect_files_with_extension(&self.sessions_dir, "jsonl") {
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

            let parsed = Self::parse_file(&path);
            all_records.extend(parsed.iter().cloned());
            cache.insert(path, (modified, size, parsed));
        }

        cache.retain(|k, _| seen_paths.contains(k));
        Ok(all_records)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn parses_codex_rollout_deltas_project_and_reasoning_tokens() {
        let mut tmp = NamedTempFile::new().unwrap();
        writeln!(
            tmp,
            r#"{{"timestamp":"2026-05-22T17:30:00Z","type":"session_meta","payload":{{"id":"sess-1","cwd":"/home/josh/toronto"}}}}"#
        )
        .unwrap();
        writeln!(
            tmp,
            r#"{{"timestamp":"2026-05-22T17:31:00Z","type":"turn_context","payload":{{"model":"gpt-5.4"}}}}"#
        )
        .unwrap();
        writeln!(
            tmp,
            r#"{{"timestamp":"2026-05-22T17:31:05Z","type":"event_msg","payload":{{"type":"token_count","info":null}}}}"#
        )
        .unwrap();
        writeln!(
            tmp,
            r#"{{"timestamp":"2026-05-22T17:32:00Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":15000,"cached_input_tokens":4000,"output_tokens":300,"reasoning_output_tokens":50}},"last_token_usage":{{"input_tokens":15000,"cached_input_tokens":4000,"output_tokens":300,"reasoning_output_tokens":50}}}}}}}}"#
        )
        .unwrap();
        writeln!(
            tmp,
            r#"{{"timestamp":"2026-05-22T17:32:02Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":15000,"cached_input_tokens":4000,"output_tokens":300,"reasoning_output_tokens":50}},"last_token_usage":{{"input_tokens":15000,"cached_input_tokens":4000,"output_tokens":300,"reasoning_output_tokens":50}}}}}}}}"#
        )
        .unwrap();
        writeln!(
            tmp,
            r#"{{"timestamp":"2026-05-22T17:33:00Z","type":"turn_context","payload":{{"model":"gpt-5.5"}}}}"#
        )
        .unwrap();
        writeln!(
            tmp,
            r#"{{"timestamp":"2026-05-22T17:33:10Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":40000,"cached_input_tokens":18000,"output_tokens":600,"reasoning_output_tokens":70}},"last_token_usage":{{"input_tokens":25000,"cached_input_tokens":14000,"output_tokens":300,"reasoning_output_tokens":20}}}}}}}}"#
        )
        .unwrap();

        let records = CodexJsonlRepository::parse_file(tmp.path());
        assert_eq!(records.len(), 2);

        assert_eq!(records[0].provider, Provider::Codex);
        assert_eq!(records[0].project.as_deref(), Some("toronto"));
        assert_eq!(records[0].session_id.as_deref(), Some("sess-1"));
        assert_eq!(records[0].model_id.as_str(), "gpt-5.4");
        assert_eq!(records[0].input_uncached.value(), 11_000);
        assert_eq!(records[0].input_cached.value(), 4_000);
        assert_eq!(records[0].output_total.value(), 300);
        assert_eq!(records[0].reasoning_tokens.value(), 50);

        assert_eq!(records[1].model_id.as_str(), "gpt-5.5");
        assert_eq!(records[1].input_uncached.value(), 11_000);
        assert_eq!(records[1].input_cached.value(), 14_000);
        assert_eq!(records[1].output_total.value(), 300);
        assert_eq!(records[1].reasoning_tokens.value(), 20);
    }
}
