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
}

fn scan_mcp_json(
    path: &Path,
    harness: &str,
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
        // Estimate schema prompt tax: if explicit `tools` list exists, count each tool;
        // otherwise estimate a typical MCP server footprint (~1,200 tokens/turn).
        if let Some(tools) = cfg.get("tools").and_then(Value::as_array) {
            for t in tools {
                if let Some(tool_name) = t.as_str() {
                    let key = format!("{server_name}.{tool_name}");
                    let entry = out.entry(key).or_default();
                    entry.server_name = server_name.clone();
                    entry.harnesses.insert(harness.to_string());
                    entry.schema_token_tax = entry.schema_token_tax.max(380);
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
            let cfg_chars = cfg.to_string().len() as u64;
            entry.schema_token_tax = entry.schema_token_tax.max(1200 + (cfg_chars / 4));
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

fn scan_codex_mcp_toml(path: &Path, out: &mut BTreeMap<String, DiscoveredTool>) {
    let Ok(raw) = fs::read_to_string(path) else {
        return;
    };
    let path_str = path.to_string_lossy().to_string();
    for line in raw.lines() {
        let trimmed = line.trim();
        let Some(inner) = trimmed
            .strip_prefix("[mcp_servers.")
            .and_then(|s| s.strip_suffix(']'))
        else {
            continue;
        };
        // Ignore nested tables like `[mcp_servers.postgres.env]`
        if inner.contains('.') || inner.is_empty() {
            continue;
        }
        let server_name = inner.trim_matches('"').trim_matches('\'').to_string();
        let key = format!("mcp:{server_name}");
        let entry = out.entry(key).or_default();
        entry.server_name = server_name;
        entry.harnesses.insert("Codex CLI".to_string());
        entry.schema_token_tax = entry.schema_token_tax.max(1200);
        if entry.config_path.is_empty() {
            entry.config_path = path_str.clone();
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

    if let Some(root) = repo_root {
        scan_mcp_json(&root.join(".claude/settings.json"), "Claude Code", &mut discovered);
        scan_mcp_json(&root.join(".mcp.json"), "Claude Code", &mut discovered);
        scan_mcp_json(&root.join(".cursor/mcp.json"), "Cursor", &mut discovered);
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
        scan_mcp_json(&home.join(".claude.json"), "Claude Code", &mut discovered);
        scan_mcp_json(&home.join(".claude/settings.json"), "Claude Code", &mut discovered);
        scan_mcp_json(&home.join(".cursor/mcp.json"), "Cursor", &mut discovered);
        scan_mcp_json(&home.join(".gemini/config/mcp_config.json"), "Antigravity", &mut discovered);
        scan_mcp_json(&home.join(".gemini/antigravity/mcp_config.json"), "Antigravity", &mut discovered);
        scan_codex_mcp_toml(&home.join(".codex/config.toml"), &mut discovered);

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

    // Build usage lookup by normalized tool name, server prefix, and skill path reads.
    let mut usage_counts: HashMap<String, u64> = HashMap::new();
    for inv in invocations {
        let lower = inv.tool_name.to_ascii_lowercase();
        *usage_counts.entry(lower.clone()).or_insert(0) += 1;
        // Map `mcp__server__tool` -> `mcp:server` and `server.tool`
        if let Some(rest) = lower.strip_prefix("mcp__") {
            if let Some((srv, tool)) = rest.split_once("__") {
                *usage_counts.entry(format!("mcp:{srv}")).or_insert(0) += 1;
                *usage_counts.entry(format!("{srv}.{tool}")).or_insert(0) += 1;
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
            let calls = usage_counts.get(&lower_key).copied().unwrap_or(0);
            let policy = if is_rule {
                // Rule files are injected on every turn; flag bloated ones by token size.
                if info.schema_token_tax > 2_500 {
                    ToolPolicy::Prune
                } else if info.schema_token_tax > 1_000 {
                    ToolPolicy::Lazy
                } else {
                    ToolPolicy::Eager
                }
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
