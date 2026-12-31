use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::domain::pricing::{PricingCalculator, PricingCatalog};
use crate::domain::value_objects::{normalize_project_name, ModelId, Provider, TokenCount};
use crate::hotpath::entities::{ToolInvocation, ToolKind};
use crate::hotpath::redactor::redact_secrets;
use crate::infrastructure::claude_repository::ClaudeJsonlRepository;
use crate::infrastructure::codex_repository::CodexJsonlRepository;
use crate::infrastructure::grok_repository::GrokJsonlRepository;
use crate::infrastructure::log_utils::collect_files_with_extension;

#[derive(Debug, Default)]
pub struct ExtractionOutput {
    pub invocations: Vec<ToolInvocation>,
    pub redacted_secrets: usize,
}

fn classify_tool_kind(name: &str) -> ToolKind {
    let lower = name.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "bash" | "shell" | "exec_command" | "shell_command" | "run_command" | "terminal"
    ) {
        ToolKind::Shell
    } else if lower.starts_with("mcp__") || lower.contains(':') || lower.contains('.') {
        ToolKind::Mcp
    } else if lower == "skill" || lower.contains("skill") {
        ToolKind::Skill
    } else {
        ToolKind::Builtin
    }
}

/// Properly unescapes JSON-encoded harness shell strings (e.g., Antigravity `transcript.jsonl`
/// where `args.CommandLine` is stored as a JSON string literal like `"\"echo \\\"hi\\\"\\nls\""`)
/// without mangling normal unquoted shell commands from Claude Code or Codex.
pub fn unescape_harness_payload(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('"') {
        if trimmed.ends_with('"') && trimmed.len() >= 2 {
            if let Ok(decoded) = serde_json::from_str::<String>(trimmed) {
                // Handle rare double-encoded JSON strings
                if decoded.starts_with('"') && decoded.ends_with('"') && decoded.len() >= 2 {
                    if let Ok(inner) = serde_json::from_str::<String>(&decoded) {
                        return inner;
                    }
                }
                return decoded;
            }
        }
        // Fallback for truncated JSON string literals (starts with `"` but cut off before closing `"`)
        let inner = trimmed
            .strip_prefix('"')
            .unwrap_or(trimmed)
            .strip_suffix('"')
            .unwrap_or(trimmed.strip_prefix('"').unwrap_or(trimmed));
        return unescape_json_fragment(inner);
    }
    raw.to_string()
}

fn unescape_json_fragment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('/') => out.push('/'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn extract_shell_payload(tool_name: &str, input: &Value) -> String {
    if let Some(cmd) = input
        .get("command")
        .or_else(|| input.get("cmd"))
        .or_else(|| input.get("CommandLine"))
        .or_else(|| input.get("Path"))
        .or_else(|| input.get("file_path"))
        .or_else(|| input.get("skill"))
        .and_then(Value::as_str)
    {
        return unescape_harness_payload(cmd);
    }
    if let Some(arr) = input.get("command").and_then(Value::as_array) {
        let joined: Vec<&str> = arr.iter().filter_map(Value::as_str).collect();
        if !joined.is_empty() {
            return joined.join(" ");
        }
    }
    if let Some(s) = input.as_str() {
        if let Ok(parsed) = serde_json::from_str::<Value>(s) {
            return extract_shell_payload(tool_name, &parsed);
        }
        return unescape_harness_payload(s);
    }
    tool_name.to_string()
}

fn parse_rfc3339_utc(raw: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

/// Extracts redacted tool invocations from a single Claude Code JSONL transcript.
pub fn extract_claude_file(path: &Path, pricing: &PricingCatalog) -> ExtractionOutput {
    let mut out = ExtractionOutput::default();
    let Ok(file) = File::open(path) else {
        return out;
    };
    let reader = BufReader::new(file);
    let session_id = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("claude-session")
        .to_string();

    let mut session_project: Option<String> = None;
    // Track index of each tool_use_id in `out.invocations` so subsequent `tool_result` lines can mark `is_error`.
    let mut id_to_idx: HashMap<String, usize> = HashMap::new();

    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !trimmed.contains("tool_use")
            && !trimmed.contains("tool_result")
            && !(session_project.is_none() && trimmed.contains("\"cwd\""))
        {
            continue;
        }
        let Ok(obj) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };

        if session_project.is_none() {
            if let Some(cwd) = obj.get("cwd").and_then(Value::as_str) {
                session_project = normalize_project_name(cwd);
            }
        }

        let ts = obj
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(parse_rfc3339_utc);

        let msg_type = obj.get("type").and_then(Value::as_str);
        let Some(msg) = obj.get("message").and_then(Value::as_object) else {
            continue;
        };
        let Some(content) = msg.get("content").and_then(Value::as_array) else {
            continue;
        };

        if msg_type == Some("assistant") {
            let model_raw = msg
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or("claude-sonnet-4");
            let usage = msg.get("usage").and_then(Value::as_object);
            let input_uncached = usage
                .and_then(|u| u.get("input_tokens").and_then(Value::as_u64))
                .unwrap_or(0)
                + usage
                    .and_then(|u| u.get("cache_creation_input_tokens").and_then(Value::as_u64))
                    .unwrap_or(0);
            let input_cached = usage
                .and_then(|u| u.get("cache_read_input_tokens").and_then(Value::as_u64))
                .unwrap_or(0);
            let output_tokens = usage
                .and_then(|u| u.get("output_tokens").and_then(Value::as_u64))
                .unwrap_or(0);

            let tool_blocks: Vec<&Value> = content
                .iter()
                .filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_use"))
                .collect();
            if tool_blocks.is_empty() {
                continue;
            }

            let model_group = ModelId::new(model_raw).group();
            let rate = PricingCalculator::resolve_current_rate(&model_group, pricing);
            let turn_cost = rate
                .compute(
                    TokenCount::new(input_uncached),
                    TokenCount::new(input_cached),
                    TokenCount::new(output_tokens),
                )
                .value();
            let per_tool_cost = turn_cost / tool_blocks.len() as f64;
            let per_tool_tokens =
                (input_uncached + input_cached + output_tokens) / tool_blocks.len() as u64;

            for block in tool_blocks {
                let tool_name = block
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_string();
                let tool_id = block
                    .get("id")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let input = block.get("input").unwrap_or(&Value::Null);
                let raw_payload = extract_shell_payload(&tool_name, input);
                let redacted = redact_secrets(&raw_payload);
                out.redacted_secrets += redacted.redacted_count;

                let idx = out.invocations.len();
                out.invocations.push(ToolInvocation {
                    provider: Provider::Claude,
                    session_id: session_id.clone(),
                    project: session_project.clone(),
                    timestamp: ts,
                    tool_kind: classify_tool_kind(&tool_name),
                    tool_name,
                    payload_redacted: redacted.text,
                    is_error: false,
                    attributed_cost_usd: per_tool_cost,
                    estimated_tokens: per_tool_tokens,
                });
                if let Some(tid) = tool_id {
                    id_to_idx.insert(tid, idx);
                }
            }
        } else if msg_type == Some("user") {
            for block in content {
                if block.get("type").and_then(Value::as_str) != Some("tool_result") {
                    continue;
                }
                let is_err = block
                    .get("is_error")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if is_err {
                    if let Some(tid) = block.get("tool_use_id").and_then(Value::as_str) {
                        if let Some(&idx) = id_to_idx.get(tid) {
                            out.invocations[idx].is_error = true;
                        }
                    }
                }
            }
        }
    }

    out
}

/// Extracts redacted tool invocations from a single Codex CLI JSONL session file.
pub fn extract_codex_file(path: &Path) -> ExtractionOutput {
    let mut out = ExtractionOutput::default();
    let Ok(file) = File::open(path) else {
        return out;
    };
    let reader = BufReader::new(file);
    let session_id = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("codex-session")
        .to_string();
    let mut session_project: Option<String> = None;
    let mut call_id_to_idx: HashMap<String, usize> = HashMap::new();

    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !trimmed.contains("function_call")
            && !trimmed.contains("session_meta")
        {
            continue;
        }
        let Ok(obj) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let ts = obj
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(parse_rfc3339_utc);

        let top_type = obj.get("type").and_then(Value::as_str);
        let payload = obj.get("payload").unwrap_or(&Value::Null);

        if top_type == Some("session_meta") {
            if let Some(cwd) = payload.get("cwd").and_then(Value::as_str) {
                session_project = normalize_project_name(cwd);
            }
            continue;
        }

        if top_type == Some("response_item") {
            let item_type = payload.get("type").and_then(Value::as_str);
            if item_type == Some("function_call") {
                let tool_name = payload
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("exec_command")
                    .to_string();
                let call_id = payload
                    .get("call_id")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let args = payload.get("arguments").unwrap_or(&Value::Null);
                let raw_payload = extract_shell_payload(&tool_name, args);
                let redacted = redact_secrets(&raw_payload);
                out.redacted_secrets += redacted.redacted_count;

                let idx = out.invocations.len();
                out.invocations.push(ToolInvocation {
                    provider: Provider::Codex,
                    session_id: session_id.clone(),
                    project: session_project.clone(),
                    timestamp: ts,
                    tool_kind: classify_tool_kind(&tool_name),
                    tool_name,
                    payload_redacted: redacted.text,
                    is_error: false,
                    attributed_cost_usd: 0.02, // baseline fallback when token delta is on separate event
                    estimated_tokens: 800,
                });
                if let Some(cid) = call_id {
                    call_id_to_idx.insert(cid, idx);
                }
            } else if item_type == Some("function_call_output") {
                let output_str = payload
                    .get("output")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let failed = output_str.contains("Exit code: ")
                    && !output_str.contains("Exit code: 0");
                if failed {
                    if let Some(cid) = payload.get("call_id").and_then(Value::as_str) {
                        if let Some(&idx) = call_id_to_idx.get(cid) {
                            out.invocations[idx].is_error = true;
                        }
                    }
                }
            }
        }
    }

    out
}

/// Collects Antigravity `transcript.jsonl` files under `~/.gemini/antigravity` and `~/.t3/userdata/providers/antigravity`.
pub fn collect_antigravity_transcript_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    let Some(home) = dirs::home_dir() else {
        return files;
    };
    let roots = [
        home.join(".gemini/antigravity/brain"),
        home.join(".t3/userdata/providers/antigravity"),
    ];
    for root in roots {
        if !root.is_dir() {
            continue;
        }
        for path in collect_files_with_extension(&root, "jsonl") {
            if path.file_name().and_then(|n| n.to_str()) == Some("transcript.jsonl") {
                files.push(path);
            }
        }
    }
    files
}

/// Extracts redacted tool invocations from an Antigravity `transcript.jsonl` file.
pub fn extract_antigravity_transcript_file(
    path: &Path,
    pricing: &PricingCatalog,
) -> ExtractionOutput {
    let mut out = ExtractionOutput::default();
    let Ok(file) = File::open(path) else {
        return out;
    };
    let reader = BufReader::new(file);
    let session_id = path
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("antigravity-session")
        .to_string();

    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() || !trimmed.contains("\"tool_calls\"") {
            continue;
        }
        let Ok(obj) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let Some(tool_calls) = obj.get("tool_calls").and_then(Value::as_array) else {
            continue;
        };
        if tool_calls.is_empty() {
            continue;
        }

        let ts = obj
            .get("created_at")
            .and_then(Value::as_str)
            .and_then(parse_rfc3339_utc);
        let model_raw = obj
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or("gemini-4-neon");
        let input_uncached = obj
            .get("input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let input_cached = obj
            .get("cache_read_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let output_tokens = obj
            .get("output_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0);

        let model_group = ModelId::new(model_raw).group();
        let rate = PricingCalculator::resolve_current_rate(&model_group, pricing);
        let turn_cost = rate
            .compute(
                TokenCount::new(input_uncached),
                TokenCount::new(input_cached),
                TokenCount::new(output_tokens),
            )
            .value();
        let per_tool_cost = turn_cost / tool_calls.len() as f64;
        let per_tool_tokens =
            (input_uncached + input_cached + output_tokens) / tool_calls.len() as u64;

        for tc in tool_calls {
            let mut tool_name = tc
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            let args = tc.get("args").unwrap_or(&Value::Null);

            // Normalize lazy MCP calls (`call_mcp_tool`) to `mcp__<server>__<tool>`
            if tool_name == "call_mcp_tool" {
                let srv = unescape_harness_payload(
                    args.get("ServerName")
                        .and_then(Value::as_str)
                        .unwrap_or("mcp"),
                );
                let tn = unescape_harness_payload(
                    args.get("ToolName")
                        .and_then(Value::as_str)
                        .unwrap_or("call"),
                );
                tool_name = format!("mcp__{srv}__{tn}");
            }

            let raw_payload = extract_shell_payload(&tool_name, args);
            let redacted = redact_secrets(&raw_payload);
            out.redacted_secrets += redacted.redacted_count;

            let kind = if redacted.text.contains("/skills/") && redacted.text.contains("SKILL.md") {
                ToolKind::Skill
            } else {
                classify_tool_kind(&tool_name)
            };

            out.invocations.push(ToolInvocation {
                provider: Provider::Antigravity,
                session_id: session_id.clone(),
                project: None,
                timestamp: ts,
                tool_kind: kind,
                tool_name,
                payload_redacted: redacted.text,
                is_error: false,
                attributed_cost_usd: per_tool_cost,
                estimated_tokens: per_tool_tokens,
            });
        }
    }

    out
}

/// Extracts redacted tool invocations across all local Claude, Codex, Antigravity, and Grok logs.
pub fn extract_all_local_invocations(pricing: &PricingCatalog) -> ExtractionOutput {
    let mut combined = ExtractionOutput::default();

    for file in collect_antigravity_transcript_files() {
        let part = extract_antigravity_transcript_file(&file, pricing);
        combined.redacted_secrets += part.redacted_secrets;
        combined.invocations.extend(part.invocations);
    }

    if let Ok(claude) = ClaudeJsonlRepository::default_local() {
        for file in collect_files_with_extension(claude.projects_dir(), "jsonl") {
            let part = extract_claude_file(&file, pricing);
            combined.redacted_secrets += part.redacted_secrets;
            combined.invocations.extend(part.invocations);
        }
    }

    if let Ok(codex) = CodexJsonlRepository::default_local() {
        for file in collect_files_with_extension(codex.sessions_dir(), "jsonl") {
            let part = extract_codex_file(&file);
            combined.redacted_secrets += part.redacted_secrets;
            combined.invocations.extend(part.invocations);
        }
    }

    // Grok unified log tool extraction (best-effort if ~/.grok exists)
    if let Ok(grok) = GrokJsonlRepository::default_local() {
        let unified = grok.grok_home().join("logs").join("unified.jsonl");
        if let Ok(file) = File::open(unified) {
            for line in BufReader::new(file).lines().map_while(Result::ok) {
                if !line.contains("tool_name") && !line.contains("command") {
                    continue;
                }
                let Ok(obj) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if let Some(tool_name) = obj.get("tool_name").and_then(Value::as_str) {
                    let raw = obj
                        .get("command")
                        .and_then(Value::as_str)
                        .unwrap_or(tool_name);
                    let redacted = redact_secrets(raw);
                    combined.redacted_secrets += redacted.redacted_count;
                    combined.invocations.push(ToolInvocation {
                        provider: Provider::Grok,
                        session_id: obj
                            .get("session_id")
                            .and_then(Value::as_str)
                            .unwrap_or("grok")
                            .to_string(),
                        project: obj
                            .get("cwd")
                            .and_then(Value::as_str)
                            .and_then(normalize_project_name),
                        timestamp: obj
                            .get("timestamp")
                            .and_then(Value::as_str)
                            .and_then(parse_rfc3339_utc),
                        tool_kind: classify_tool_kind(tool_name),
                        tool_name: tool_name.to_string(),
                        payload_redacted: redacted.text,
                        is_error: obj
                            .get("is_error")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                        attributed_cost_usd: 0.01,
                        estimated_tokens: 600,
                    });
                }
            }
        }
    }

    combined
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn extracts_claude_bash_tool_use_redacts_secret_and_links_error() {
        let mut f = NamedTempFile::new().unwrap();
        writeln!(
            f,
            r#"{{"type":"assistant","cwd":"/home/dev/acme","timestamp":"2026-12-20T12:00:00Z","message":{{"model":"claude-sonnet-4","usage":{{"input_tokens":1000,"output_tokens":200}},"content":[{{"type":"tool_use","id":"tu_1","name":"Bash","input":{{"command":"DATABASE_URL=postgres://u:secretpass@db:5432/app psql -c 'SELECT 1'"}}}}]}}}}"#
        )
        .unwrap();
        writeln!(
            f,
            r#"{{"type":"user","timestamp":"2026-12-20T12:00:02Z","message":{{"content":[{{"type":"tool_result","tool_use_id":"tu_1","is_error":true,"content":"relation not found"}}]}}}}"#
        )
        .unwrap();

        let pricing = PricingCatalog::default();
        let res = extract_claude_file(f.path(), &pricing);
        assert_eq!(res.invocations.len(), 1);
        assert_eq!(res.redacted_secrets, 1);
        let inv = &res.invocations[0];
        assert_eq!(inv.tool_kind, ToolKind::Shell);
        assert!(inv.is_error);
        assert!(!inv.payload_redacted.contains("secretpass"));
        assert!(inv.attributed_cost_usd > 0.0);
    }

    #[test]
    fn unescapes_antigravity_json_encoded_shell_payloads_cleanly() {
        let mut f = NamedTempFile::new().unwrap();
        // Antigravity stores CommandLine as a JSON-encoded string inside JSON
        writeln!(
            f,
            r#"{{"created_at":"2026-12-30T10:00:00Z","model":"gemini-4-neon","input_tokens":1200,"output_tokens":150,"tool_calls":[{{"name":"run_command","args":{{"CommandLine":"\"for d in a b; do\\n  echo \\\"=== $d ===\\\"\\ndone\""}}}}]}}"#
        )
        .unwrap();

        let pricing = PricingCatalog::default();
        let res = extract_antigravity_transcript_file(f.path(), &pricing);
        assert_eq!(res.invocations.len(), 1);
        let payload = &res.invocations[0].payload_redacted;
        assert_eq!(payload, "for d in a b; do\n  echo \"=== $d ===\"\ndone");
        assert!(!payload.contains("\\\""));
    }

    #[test]
    fn unescape_leaves_normal_shell_commands_untouched() {
        let cmd = r#"printf "hello\nworld" | grep "hello""#;
        assert_eq!(unescape_harness_payload(cmd), cmd);
    }
}
