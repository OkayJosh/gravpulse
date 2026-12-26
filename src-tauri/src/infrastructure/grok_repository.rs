use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::domain::entities::ApiCallRecord;
use crate::domain::repository::{ConversationRepository, DomainError};
use crate::domain::value_objects::{ModelId, MonthKey, Provider, RequestId, TokenCount};
use crate::infrastructure::log_utils::{
    collect_files_with_extension, file_mtime_month, parse_rfc3339_month,
};

/// Repository adapter reading local xAI Grok Build CLI logs (`~/.grok/logs/unified.jsonl`
/// plus `~/.grok/sessions/**/summary.json` and `events.jsonl` for session model lookup).
#[derive(Debug, Clone)]
pub struct GrokJsonlRepository {
    grok_home: PathBuf,
}

impl GrokJsonlRepository {
    pub fn new(grok_home: PathBuf) -> Self {
        Self { grok_home }
    }

    /// Resolves from `GROK_HOME` or defaults to `~/.grok`.
    pub fn default_local() -> Result<Self, DomainError> {
        if let Ok(override_dir) = std::env::var("GROK_HOME") {
            let trimmed = override_dir.trim();
            if !trimmed.is_empty() {
                return Ok(Self::new(PathBuf::from(trimmed)));
            }
        }
        let home = dirs::home_dir().ok_or_else(|| {
            DomainError::DirectoryNotFound("unable to determine home directory".to_string())
        })?;
        Ok(Self::new(home.join(".grok")))
    }

    pub fn grok_home(&self) -> &Path {
        &self.grok_home
    }

    fn load_session_models(&self) -> HashMap<String, String> {
        let mut models = HashMap::new();
        let sessions_dir = self.grok_home.join("sessions");
        if !sessions_dir.exists() {
            return models;
        }

        for path in collect_files_with_extension(&sessions_dir, "json") {
            if path.file_name().and_then(|n| n.to_str()) != Some("summary.json") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&path) else {
                continue;
            };
            let Ok(obj) = serde_json::from_str::<Value>(&raw) else {
                continue;
            };
            let session_id = obj
                .get("session_id")
                .or_else(|| obj.get("id"))
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| {
                    path.parent()
                        .and_then(|p| p.file_name())
                        .and_then(|n| n.to_str())
                        .map(str::to_string)
                });
            let model = obj
                .get("current_model_id")
                .or_else(|| obj.get("model_id"))
                .or_else(|| obj.get("model"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());

            if let (Some(sid), Some(m)) = (session_id, model) {
                models.insert(sid, m.to_string());
            }
        }

        for path in collect_files_with_extension(&sessions_dir, "jsonl") {
            if path.file_name().and_then(|n| n.to_str()) != Some("events.jsonl") {
                continue;
            }
            let Some(sid) = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .map(str::to_string)
            else {
                continue;
            };
            if models.contains_key(&sid) {
                continue;
            }
            let Ok(file) = File::open(&path) else {
                continue;
            };
            for line in BufReader::new(file).lines().map_while(Result::ok) {
                let Ok(obj) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                let model = obj
                    .get("turn_started")
                    .and_then(|ts| ts.get("model_id"))
                    .or_else(|| obj.get("model_id"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                if let Some(m) = model {
                    models.insert(sid, m.to_string());
                    break;
                }
            }
        }

        models
    }

    pub fn parse_unified_log(
        path: &Path,
        session_models: &HashMap<String, String>,
    ) -> Vec<ApiCallRecord> {
        let fallback_month = file_mtime_month(path);
        let Ok(file) = File::open(path) else {
            return Vec::new();
        };
        let reader = BufReader::new(file);
        let mut records = Vec::new();

        for (line_idx, line) in reader.lines().enumerate() {
            let Ok(line) = line else {
                continue;
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(obj) = serde_json::from_str::<Value>(trimmed) else {
                continue;
            };

            if obj.get("msg").and_then(Value::as_str) != Some("shell.turn.inference_done") {
                continue;
            }
            let Some(ctx) = obj.get("ctx").and_then(Value::as_object) else {
                continue;
            };

            let prompt_tokens = ctx
                .get("prompt_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let cached_prompt_tokens = ctx
                .get("cached_prompt_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let completion_tokens = ctx
                .get("completion_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let reasoning_tokens = ctx
                .get("reasoning_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);

            let output_total = match ctx.get("total_tokens").and_then(Value::as_u64) {
                Some(total) if total == prompt_tokens.saturating_add(completion_tokens) => {
                    completion_tokens
                }
                _ => completion_tokens.saturating_add(reasoning_tokens),
            };
            let input_uncached = prompt_tokens.saturating_sub(cached_prompt_tokens);

            if input_uncached == 0 && cached_prompt_tokens == 0 && output_total == 0 {
                continue;
            }

            let sid = obj.get("sid").and_then(Value::as_str).unwrap_or("unknown");
            let loop_index = ctx
                .get("loop_index")
                .and_then(Value::as_u64)
                .unwrap_or(line_idx as u64);
            let ts = obj.get("ts").and_then(Value::as_str).unwrap_or("");
            let month: Option<MonthKey> = parse_rfc3339_month(ts).or(fallback_month);
            let Some(month) = month else {
                continue;
            };

            let model_name = ctx
                .get("model_id")
                .or_else(|| ctx.get("model"))
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| session_models.get(sid).cloned())
                .unwrap_or_else(|| "grok-build".to_string());

            records.push(ApiCallRecord {
                provider: Provider::Grok,
                request_id: RequestId::new(format!("grok:{sid}:{loop_index}:{ts}")),
                model_id: ModelId::new(model_name),
                month,
                input_uncached: TokenCount::new(input_uncached),
                input_cached: TokenCount::new(cached_prompt_tokens),
                output_total: TokenCount::new(output_total),
            });
        }

        records
    }
}

impl ConversationRepository for GrokJsonlRepository {
    fn load_all_calls(&self) -> Result<Vec<ApiCallRecord>, DomainError> {
        if !self.grok_home.exists() {
            return Err(DomainError::DirectoryNotFound(
                self.grok_home.display().to_string(),
            ));
        }

        let unified_log = self.grok_home.join("logs").join("unified.jsonl");
        if !unified_log.exists() {
            return Ok(Vec::new());
        }

        let session_models = self.load_session_models();
        Ok(Self::parse_unified_log(&unified_log, &session_models))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn parses_grok_unified_log_with_session_summary_model() {
        let dir = TempDir::new().unwrap();
        let logs_dir = dir.path().join("logs");
        let sess_dir = dir.path().join("sessions").join("proj").join("sid-abc");
        fs::create_dir_all(&logs_dir).unwrap();
        fs::create_dir_all(&sess_dir).unwrap();

        fs::write(
            sess_dir.join("summary.json"),
            r#"{"current_model_id":"grok-4.7"}"#,
        )
        .unwrap();

        let mut log = File::create(logs_dir.join("unified.jsonl")).unwrap();
        writeln!(
            log,
            r#"{{"msg":"shell.turn.inference_done","ts":"2026-11-17T12:00:00Z","sid":"sid-abc","ctx":{{"prompt_tokens":40000,"cached_prompt_tokens":35000,"completion_tokens":300,"reasoning_tokens":120,"loop_index":3}}}}"#
        )
        .unwrap();
        writeln!(
            log,
            r#"{{"msg":"other.event","ts":"2026-11-17T12:01:00Z","sid":"sid-abc","ctx":{{}}}}"#
        )
        .unwrap();

        let repo = GrokJsonlRepository::new(dir.path().to_path_buf());
        let records = repo.load_all_calls().unwrap();
        assert_eq!(records.len(), 1);
        let rec = &records[0];
        assert_eq!(rec.provider, Provider::Grok);
        assert_eq!(rec.model_id.as_str(), "grok-4.7");
        assert_eq!(rec.month, MonthKey::new(2026, 11).unwrap());
        assert_eq!(rec.input_uncached.value(), 5_000);
        assert_eq!(rec.input_cached.value(), 35_000);
        assert_eq!(rec.output_total.value(), 420);
    }
}
