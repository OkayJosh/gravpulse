use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::hotpath::entities::{InstalledToolAudit, ToolInvocation, ToolPolicy};

#[derive(Debug, Default)]
struct DiscoveredTool {
    server_name: String,
    harnesses: BTreeSet<String>,
    schema_token_tax: u64,
    config_path: String,
    already_deferred: bool,
    has_eager_manifest: bool,
    token_tax_measured: bool,
}

/// Normalizes MCP server names so `github`, `github-mcp-server`, `mcp_atlassian`, etc. match cleanly.
pub fn canonical_mcp_server_name(raw: &str) -> String {
    let mut s = raw.trim().to_ascii_lowercase().replace('_', "-");
    if let Some(stripped) = s.strip_prefix("mcp-") {
        if !stripped.is_empty() {
            s = stripped.to_string();
        }
    }
    for suffix in ["-mcp-server", "-server", "-mcp"] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            if !stripped.is_empty() {
                s = stripped.to_string();
                break;
            }
        }
    }
    s
}

/// Discovers exact MCP tool schema sizes (in estimated tokens = bytes / 4) from local
/// Antigravity / T3 MCP schema cache directories on disk.
fn collect_local_mcp_schema_tokens() -> HashMap<String, u64> {
    let mut sizes: HashMap<String, u64> = HashMap::new();
    let Some(home) = dirs::home_dir() else {
        return sizes;
    };

    let mut mcp_roots: Vec<PathBuf> = vec![home.join(".gemini/antigravity/mcp")];
    let t3_ag = home.join(".t3/userdata/providers/antigravity");
    if let Ok(entries) = fs::read_dir(&t3_ag) {
        for entry in entries.flatten() {
            let p = entry.path().join("antigravity-acp").join("mcp");
            if p.is_dir() {
                mcp_roots.push(p);
            }
        }
    }

    for root in mcp_roots {
        let Ok(servers) = fs::read_dir(&root) else {
            continue;
        };
        for srv_entry in servers.flatten() {
            let srv_path = srv_entry.path();
            if !srv_path.is_dir() {
                continue;
            }
            let Some(srv_name) = srv_path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let mut total_bytes: u64 = 0;
            if let Ok(files) = fs::read_dir(&srv_path) {
                for f in files.flatten() {
                    let fp = f.path();
                    if fp.is_file() {
                        let ext = fp.extension().and_then(|e| e.to_str()).unwrap_or("");
                        if ext == "json" || fp.file_name().and_then(|n| n.to_str()) == Some("instructions.md") {
                            total_bytes += fs::metadata(&fp).map(|m| m.len()).unwrap_or(0);
                        }
                    }
                }
            }
            if total_bytes > 0 {
                let tokens = total_bytes.div_ceil(4);
                let exact_key = srv_name.to_ascii_lowercase();
                let canon_key = canonical_mcp_server_name(srv_name);
                let e1 = sizes.entry(exact_key).or_insert(0);
                *e1 = (*e1).max(tokens);
                let e2 = sizes.entry(canon_key).or_insert(0);
                *e2 = (*e2).max(tokens);
            }
        }
    }

    sizes
}

fn scan_mcp_json(
    path: &Path,
    harness: &str,
    schema_tokens: &HashMap<String, u64>,
    out: &mut BTreeMap<String, DiscoveredTool>,
) {
    let Ok(raw) = fs::read_to_string(path) else {
        return;
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return;
    };
    let servers = val
        .get("mcpServers")
        .or_else(|| val.get("mcp_servers"))
        .and_then(Value::as_object);
    let Some(servers) = servers else {
        return;
    };

    let path_str = path.to_string_lossy().to_string();
    for (server_name, cfg) in servers {
        let is_deferred = cfg.get("defer_loading").and_then(Value::as_bool) == Some(true)
            || cfg.get("lazy").and_then(Value::as_bool) == Some(true)
            || cfg.get("disabled").and_then(Value::as_bool) == Some(true);

        let measured = schema_tokens
            .get(&server_name.to_ascii_lowercase())
            .or_else(|| schema_tokens.get(&canonical_mcp_server_name(server_name)))
            .copied();

        if let Some(tools) = cfg.get("tools").and_then(Value::as_array) {
            for t in tools {
                if let Some(tool_name) = t.as_str() {
                    let key = format!("{server_name}.{tool_name}");
                    let entry = out.entry(key).or_default();
                    entry.server_name = server_name.clone();
                    entry.harnesses.insert(harness.to_string());
                    entry.schema_token_tax = entry.schema_token_tax.max(380);
                    if is_deferred {
                        entry.already_deferred = true;
                    } else {
                        entry.has_eager_manifest = true;
                    }
                    if entry.config_path.is_empty() {
                        entry.config_path = path_str.clone();
                    }
                }
            }
        } else {
            let key = format!("mcp:{server_name}");
            let entry = out.entry(key).or_default();
            entry.server_name = server_name.clone();
            entry.harnesses.insert(harness.to_string());
            if let Some(tok) = measured {
                entry.schema_token_tax = entry.schema_token_tax.max(tok);
                entry.token_tax_measured = true;
            } else {
                let cfg_chars = cfg.to_string().len() as u64;
                entry.schema_token_tax = entry.schema_token_tax.max(1200 + (cfg_chars / 4));
            }
            if is_deferred {
                entry.already_deferred = true;
            } else {
                entry.has_eager_manifest = true;
            }
            if entry.config_path.is_empty() {
                entry.config_path = path_str.clone();
            }
        }
    }
}

fn scan_skills_dir(dir: &Path, harness: &str, out: &mut BTreeMap<String, DiscoveredTool>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let skill_md = path.join("SKILL.md");
        if !skill_md.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let chars = fs::metadata(&skill_md).map(|m| m.len()).unwrap_or(400);
        // Skills inject their frontmatter/description (~min(chars/4, 220) tokens) into system context.
        let est_tokens = (chars / 4).clamp(60, 260);
        let key = format!("skill:{name}");
        let slot = out.entry(key).or_default();
        slot.server_name = "local-skill".to_string();
        slot.harnesses.insert(harness.to_string());
        slot.schema_token_tax = slot.schema_token_tax.max(est_tokens);
        if slot.config_path.is_empty() {
            slot.config_path = skill_md.to_string_lossy().to_string();
        }
    }
}

fn scan_codex_mcp_toml(
    path: &Path,
    schema_tokens: &HashMap<String, u64>,
    out: &mut BTreeMap<String, DiscoveredTool>,
) {
    let Ok(raw) = fs::read_to_string(path) else {
        return;
    };
    let path_str = path.to_string_lossy().to_string();
    let mut current_server: Option<String> = None;
    let mut deferred_servers: BTreeSet<String> = BTreeSet::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if let Some(inner) = trimmed
                .strip_prefix("[mcp_servers.")
                .and_then(|s| s.strip_suffix(']'))
            {
                if !inner.contains('.') && !inner.is_empty() {
                    let server_name = inner.trim_matches('"').trim_matches('\'').to_string();
                    let key = format!("mcp:{server_name}");
                    let entry = out.entry(key).or_default();
                    entry.server_name = server_name.clone();
                    entry.harnesses.insert("Codex CLI".to_string());
                    if let Some(&tok) = schema_tokens
                        .get(&server_name.to_ascii_lowercase())
                        .or_else(|| schema_tokens.get(&canonical_mcp_server_name(&server_name)))
                    {
                        entry.schema_token_tax = entry.schema_token_tax.max(tok);
                        entry.token_tax_measured = true;
                    } else {
                        entry.schema_token_tax = entry.schema_token_tax.max(1200);
                    }
                    if entry.config_path.is_empty() {
                        entry.config_path = path_str.clone();
                    }
                    current_server = Some(server_name);
                    continue;
                }
            }
            current_server = None;
            continue;
        }
        if let Some(ref srv) = current_server {
            let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
            if compact == "defer_loading=true" || compact == "enabled=false" {
                deferred_servers.insert(srv.clone());
            }
        }
    }

    for (key, entry) in out.iter_mut() {
        if key.starts_with("mcp:") && entry.harnesses.contains("Codex CLI") {
            if deferred_servers.contains(&entry.server_name) {
                entry.already_deferred = true;
            } else {
                entry.has_eager_manifest = true;
            }
        }
    }
}

fn scan_rule_file(
    path: &Path,
    label: &str,
    harness: &str,
    out: &mut BTreeMap<String, DiscoveredTool>,
) {
    let Ok(meta) = fs::metadata(path) else {
        return;
    };
    if !meta.is_file() || meta.len() == 0 {
        return;
    }
    let est_tokens = meta.len().div_ceil(4);
    let key = format!("rule:{label}");
    let slot = out.entry(key).or_default();
    slot.server_name = "rules-file".to_string();
    slot.harnesses.insert(harness.to_string());
    slot.schema_token_tax = slot.schema_token_tax.max(est_tokens);
    if slot.config_path.is_empty() {
        slot.config_path = path.to_string_lossy().to_string();
    }
}

fn scan_rules_dir(dir: &Path, harness: &str, out: &mut BTreeMap<String, DiscoveredTool>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                scan_rule_file(&p, name, harness, out);
            }
        }
    }
}

/// Scans repo-local and user-global harness manifests for MCP servers, skills, and rule files,
/// cross-referencing against observed invocations to classify Eager / Lazy / Prune.
pub fn scan_installed_tools(
    repo_root: Option<&Path>,
    invocations: &[ToolInvocation],
) -> Vec<InstalledToolAudit> {
    let mut discovered: BTreeMap<String, DiscoveredTool> = BTreeMap::new();
    let schema_tokens = collect_local_mcp_schema_tokens();

    if let Some(root) = repo_root {
        scan_mcp_json(&root.join(".claude/settings.json"), "Claude Code", &schema_tokens, &mut discovered);
        scan_mcp_json(&root.join(".mcp.json"), "Claude Code", &schema_tokens, &mut discovered);
        scan_mcp_json(&root.join(".cursor/mcp.json"), "Cursor", &schema_tokens, &mut discovered);
        scan_skills_dir(&root.join(".claude/skills"), "Claude Code", &mut discovered);
        scan_skills_dir(&root.join(".cursor/skills"), "Cursor", &mut discovered);
        scan_skills_dir(&root.join(".agents/skills"), "Codex CLI", &mut discovered);
        scan_rule_file(&root.join("CLAUDE.md"), "CLAUDE.md", "Claude Code", &mut discovered);
        scan_rule_file(&root.join("AGENTS.md"), "AGENTS.md", "Codex CLI", &mut discovered);
        scan_rule_file(&root.join("GEMINI.md"), "GEMINI.md", "Antigravity", &mut discovered);
        scan_rule_file(&root.join(".cursorrules"), ".cursorrules", "Cursor", &mut discovered);
        scan_rules_dir(&root.join(".cursor/rules"), "Cursor", &mut discovered);
    }

    if let Some(home) = dirs::home_dir() {
        scan_mcp_json(&home.join(".claude.json"), "Claude Code", &schema_tokens, &mut discovered);
        scan_mcp_json(&home.join(".claude/settings.json"), "Claude Code", &schema_tokens, &mut discovered);
        scan_mcp_json(&home.join(".cursor/mcp.json"), "Cursor", &schema_tokens, &mut discovered);
        scan_mcp_json(&home.join(".gemini/config/mcp_config.json"), "Antigravity", &schema_tokens, &mut discovered);
        scan_mcp_json(&home.join(".gemini/antigravity/mcp_config.json"), "Antigravity", &schema_tokens, &mut discovered);
        scan_codex_mcp_toml(&home.join(".codex/config.toml"), &schema_tokens, &mut discovered);

        scan_skills_dir(&home.join(".claude/skills"), "Claude Code", &mut discovered);
        scan_skills_dir(&home.join(".cursor/skills"), "Cursor", &mut discovered);
        scan_skills_dir(&home.join(".agents/skills"), "Codex CLI", &mut discovered);
        scan_skills_dir(
            &home.join(".gemini/config/skills"),
            "Antigravity",
            &mut discovered,
        );

        scan_rule_file(&home.join(".claude/CLAUDE.md"), "~/.claude/CLAUDE.md", "Claude Code", &mut discovered);
        scan_rule_file(&home.join(".codex/AGENTS.md"), "~/.codex/AGENTS.md", "Codex CLI", &mut discovered);
        scan_rule_file(&home.join(".gemini/GEMINI.md"), "~/.gemini/GEMINI.md", "Antigravity", &mut discovered);
        scan_rules_dir(&home.join(".gemini/rules"), "Antigravity", &mut discovered);
        scan_rules_dir(&home.join(".gemini/config/rules"), "Antigravity", &mut discovered);
    }

    // Build usage lookup by normalized tool name, server prefix (canonicalized), and skill path reads.
    let mut usage_counts: HashMap<String, u64> = HashMap::new();
    let mut canonical_server_counts: HashMap<String, u64> = HashMap::new();
    for inv in invocations {
        let lower = inv.tool_name.to_ascii_lowercase();
        *usage_counts.entry(lower.clone()).or_insert(0) += 1;
        // Map `mcp__server__tool` -> `mcp:server`, `server.tool`, and canonical server name
        if let Some(rest) = lower.strip_prefix("mcp__") {
            if let Some((srv, tool)) = rest.split_once("__") {
                *usage_counts.entry(format!("mcp:{srv}")).or_insert(0) += 1;
                *usage_counts.entry(format!("{srv}.{tool}")).or_insert(0) += 1;
                *canonical_server_counts
                    .entry(canonical_mcp_server_name(srv))
                    .or_insert(0) += 1;
            }
        } else if let Some(rest) = lower.strip_prefix("mcp_") {
            // Antigravity eager MCP format: `mcp_<server>_<tool>` (e.g. `mcp_t3-code_delegate_task`)
            if let Some((srv, tool)) = rest.split_once('_') {
                *usage_counts.entry(format!("mcp:{srv}")).or_insert(0) += 1;
                *usage_counts.entry(format!("{srv}.{tool}")).or_insert(0) += 1;
                *canonical_server_counts
                    .entry(canonical_mcp_server_name(srv))
                    .or_insert(0) += 1;
            }
        } else if let Some((srv, tool)) = lower.split_once(':') {
            if srv != "skill" && srv != "rule" {
                *usage_counts.entry(format!("mcp:{srv}")).or_insert(0) += 1;
                *usage_counts.entry(format!("{srv}.{tool}")).or_insert(0) += 1;
                *canonical_server_counts
                    .entry(canonical_mcp_server_name(srv))
                    .or_insert(0) += 1;
            }
        }
        // Detect skill usage when an agent reads `.../skills/<slug>/SKILL.md` or invokes `Skill(<slug>)`
        let payload_lower = inv.payload_redacted.to_ascii_lowercase();
        if let Some(idx) = payload_lower.find("/skills/") {
            let after = &payload_lower[idx + "/skills/".len()..];
            if let Some(slug) = after.split('/').next() {
                if !slug.is_empty() {
                    *usage_counts.entry(format!("skill:{slug}")).or_insert(0) += 1;
                }
            }
        } else if lower == "skill" && !payload_lower.is_empty() {
            let slug = payload_lower.split_whitespace().next().unwrap_or("");
            if !slug.is_empty() {
                *usage_counts.entry(format!("skill:{slug}")).or_insert(0) += 1;
            }
        }
    }

    let mut audits: Vec<InstalledToolAudit> = discovered
        .into_iter()
        .map(|(tool_name, info)| {
            let lower_key = tool_name.to_ascii_lowercase();
            let is_rule = info.server_name == "rules-file";
            let is_mcp = lower_key.starts_with("mcp:");
            let exact_calls = usage_counts.get(&lower_key).copied().unwrap_or(0);
            let calls = if is_mcp {
                let canon_calls = canonical_server_counts
                    .get(&canonical_mcp_server_name(&info.server_name))
                    .copied()
                    .unwrap_or(0);
                exact_calls.max(canon_calls)
            } else {
                exact_calls
            };
            // Consider an MCP already deferred only if every manifest defining it defers it.
            let already_deferred = info.already_deferred && !info.has_eager_manifest;
            let policy = if is_rule {
                // Rule files are injected on every turn; flag bloated ones by token size.
                if info.schema_token_tax > 2_500 {
                    ToolPolicy::Prune
                } else if info.schema_token_tax > 1_000 {
                    ToolPolicy::Lazy
                } else {
                    ToolPolicy::Eager
                }
            } else if already_deferred {
                ToolPolicy::Lazy
            } else if calls == 0 {
                ToolPolicy::Prune
            } else if calls < 5 {
                ToolPolicy::Lazy
            } else {
                ToolPolicy::Eager
            };
            InstalledToolAudit {
                tool_name,
                server_name: info.server_name,
                harnesses: info.harnesses.into_iter().collect(),
                calls_in_window: calls,
                schema_token_tax: info.schema_token_tax,
                policy,
                config_path: info.config_path,
                already_deferred,
                token_tax_measured: info.token_tax_measured,
            }
        })
        .collect();

    audits.sort_by(|a, b| {
        a.calls_in_window
            .cmp(&b.calls_in_window)
            .then_with(|| b.schema_token_tax.cmp(&a.schema_token_tax))
    });
    audits
}

/// Helper to return standard harness config paths present on disk (used by `hotpath init`).
pub fn detect_local_harnesses(repo_root: Option<&Path>) -> Vec<String> {
    let mut found = Vec::new();
    let home = dirs::home_dir();

    let has_claude = home
        .as_ref()
        .is_some_and(|h| h.join(".claude").exists())
        || repo_root.is_some_and(|r| r.join(".claude").exists());
    if has_claude {
        found.push("Claude Code".to_string());
    }

    let has_cursor = home
        .as_ref()
        .is_some_and(|h| h.join(".cursor").exists())
        || repo_root.is_some_and(|r| r.join(".cursor").exists());
    if has_cursor {
        found.push("Cursor".to_string());
    }

    let has_codex = home
        .as_ref()
        .is_some_and(|h| h.join(".codex").exists())
        || repo_root.is_some_and(|r| r.join(".agents").exists());
    if has_codex {
        found.push("Codex CLI".to_string());
    }

    let has_antigravity = home
        .as_ref()
        .is_some_and(|h| h.join(".gemini").exists());
    if has_antigravity {
        found.push("Antigravity".to_string());
    }

    let has_grok = home
        .as_ref()
        .is_some_and(|h| h.join(".grok").exists());
    if has_grok {
        found.push("Grok Build".to_string());
    }

    found
}

pub fn default_hotpath_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join(".hotpath"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::value_objects::Provider;
    use crate::hotpath::entities::ToolKind;
    use tempfile::TempDir;

    #[test]
    fn canonicalizes_mcp_server_names_across_harnesses() {
        assert_eq!(canonical_mcp_server_name("github-mcp-server"), "github");
        assert_eq!(canonical_mcp_server_name("github"), "github");
        assert_eq!(canonical_mcp_server_name("atlassian_mcp_server"), "atlassian");
        assert_eq!(canonical_mcp_server_name("t3_code"), "t3-code");
    }

    #[test]
    fn distinguishes_already_deferred_mcps_and_matches_aliases() {
        let tmp = TempDir::new().unwrap();
        let mcp_path = tmp.path().join(".mcp.json");
        fs::write(
            &mcp_path,
            r#"{
                "mcpServers": {
                    "github-mcp-server": { "command": "npx", "args": ["gh"] },
                    "already-lazy": { "command": "npx", "args": ["lazy"], "defer_loading": true },
                    "unused-eager": { "command": "npx", "args": ["unused"] }
                }
            }"#,
        )
        .unwrap();

        let invocations = vec![ToolInvocation {
            provider: Provider::Antigravity,
            session_id: "s1".to_string(),
            project: None,
            timestamp: None,
            tool_kind: ToolKind::Mcp,
            tool_name: "mcp__github__list_pull_requests".to_string(),
            payload_redacted: "list_pull_requests".to_string(),
            is_error: false,
            attributed_cost_usd: 0.01,
            estimated_tokens: 500,
        }];

        let audits = scan_installed_tools(Some(tmp.path()), &invocations);
        let gh = audits
            .iter()
            .find(|a| a.tool_name == "mcp:github-mcp-server")
            .unwrap();
        assert_eq!(gh.calls_in_window, 1);
        assert_eq!(gh.policy, ToolPolicy::Lazy);
        assert!(!gh.already_deferred);

        let lazy = audits
            .iter()
            .find(|a| a.tool_name == "mcp:already-lazy")
            .unwrap();
        assert!(lazy.already_deferred);
        assert_eq!(lazy.policy, ToolPolicy::Lazy);

        let eager = audits
            .iter()
            .find(|a| a.tool_name == "mcp:unused-eager")
            .unwrap();
        assert!(!eager.already_deferred);
        assert_eq!(eager.policy, ToolPolicy::Prune);
    }
}
