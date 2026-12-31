use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use gravpulse_core::hotpath::entities::{InstalledToolAudit, ToolPolicy};
use serde_json::Value;

#[derive(Debug)]
pub struct PruneApplyResult {
    pub config_path: PathBuf,
    pub backup_path: PathBuf,
    pub deferred_servers: Vec<String>,
}

/// Safely updates JSON MCP manifests to mark unused (`ToolPolicy::Prune`) servers with
/// `"defer_loading": true`, writing a `.bak` backup file before modifying any config.
pub fn apply_prune_to_json_manifests(
    audits: &[InstalledToolAudit],
) -> Result<Vec<PruneApplyResult>, String> {
    let mut by_file: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
    for audit in audits {
        if audit.policy != ToolPolicy::Prune || audit.server_name == "local-skill" {
            continue;
        }
        let path = PathBuf::from(&audit.config_path);
        if path.extension().and_then(|e| e.to_str()) != Some("json") || !path.is_file() {
            continue;
        }
        let entry = by_file.entry(path).or_default();
        if !entry.contains(&audit.server_name) {
            entry.push(audit.server_name.clone());
        }
    }

    let mut results = Vec::new();
    for (config_path, servers_to_defer) in by_file {
        let raw = fs::read_to_string(&config_path)
            .map_err(|e| format!("read {}: {e}", config_path.display()))?;
        let mut doc: Value = serde_json::from_str(&raw)
            .map_err(|e| format!("parse {}: {e}", config_path.display()))?;

        let servers_key = if doc.get("mcpServers").is_some() {
            "mcpServers"
        } else {
            "mcp_servers"
        };
        let servers_obj = doc
            .get_mut(servers_key)
            .and_then(Value::as_object_mut);
        let Some(servers_obj) = servers_obj else {
            continue;
        };

        let mut modified = Vec::new();
        for srv_name in &servers_to_defer {
            if let Some(cfg) = servers_obj.get_mut(srv_name).and_then(Value::as_object_mut) {
                if cfg.get("defer_loading").and_then(Value::as_bool) != Some(true) {
                    cfg.insert("defer_loading".to_string(), Value::Bool(true));
                    modified.push(srv_name.clone());
                }
            }
        }

        if modified.is_empty() {
            continue;
        }

        let backup_path = config_path.with_extension("json.hotpath.bak");
        fs::write(&backup_path, &raw)
            .map_err(|e| format!("write backup {}: {e}", backup_path.display()))?;
        let updated = serde_json::to_string_pretty(&doc)
            .map_err(|e| format!("serialize {}: {e}", config_path.display()))?;
        fs::write(&config_path, format!("{updated}\n"))
            .map_err(|e| format!("write {}: {e}", config_path.display()))?;

        results.push(PruneApplyResult {
            config_path,
            backup_path,
            deferred_servers: modified,
        });
    }

    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn defers_unused_mcp_servers_and_creates_backup() {
        let tmp = TempDir::new().unwrap();
        let mcp_path = tmp.path().join("mcp.json");
        fs::write(
            &mcp_path,
            r#"{"mcpServers":{"atlassian":{"command":"npx","args":["mcp-atlassian"]},"git":{"command":"npx","args":["mcp-git"]}}}"#,
        )
        .unwrap();

        let audits = vec![
            InstalledToolAudit {
                tool_name: "mcp:atlassian".to_string(),
                server_name: "atlassian".to_string(),
                harnesses: vec!["Cursor".to_string()],
                calls_in_window: 0,
                schema_token_tax: 2200,
                policy: ToolPolicy::Prune,
                config_path: mcp_path.to_string_lossy().to_string(),
                already_deferred: false,
                token_tax_measured: false,
            },
            InstalledToolAudit {
                tool_name: "mcp:git".to_string(),
                server_name: "git".to_string(),
                harnesses: vec!["Cursor".to_string()],
                calls_in_window: 14,
                schema_token_tax: 600,
                policy: ToolPolicy::Eager,
                config_path: mcp_path.to_string_lossy().to_string(),
                already_deferred: false,
                token_tax_measured: false,
            },
        ];

        let applied = apply_prune_to_json_manifests(&audits).unwrap();
        assert_eq!(applied.len(), 1);
        assert_eq!(applied[0].deferred_servers, vec!["atlassian"]);
        assert!(applied[0].backup_path.is_file());

        let updated: Value =
            serde_json::from_str(&fs::read_to_string(&mcp_path).unwrap()).unwrap();
        assert_eq!(updated["mcpServers"]["atlassian"]["defer_loading"], true);
        assert!(updated["mcpServers"]["git"].get("defer_loading").is_none());
    }
}
