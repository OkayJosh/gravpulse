use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::thread;

use chrono::Utc;
use gravpulse_core::hotpath::manifest_scanner::default_hotpath_dir;
use gravpulse_core::hotpath::redactor::redact_secrets;
use serde_json::Value;

fn append_wrap_event(server_name: &str, method: &str, tool_name: Option<&str>, payload_raw: &str) {
    let Some(dir) = default_hotpath_dir() else {
        return;
    };
    let _ = fs::create_dir_all(&dir);
    let log_path = dir.join("mcp-wrap.jsonl");
    let redacted = redact_secrets(payload_raw);
    let event = serde_json::json!({
        "timestamp": Utc::now().to_rfc3339(),
        "server": server_name,
        "method": method,
        "tool_name": tool_name,
        "payload_redacted": redacted.text,
        "redacted_secrets": redacted.redacted_count,
    });
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log_path) {
        let _ = writeln!(file, "{event}");
    }
}

/// Transparent stdio JSON-RPC proxy for MCP servers: forwards stdin/stdout untouched while
/// logging redacted `tools/call` and `tools/list` metadata to `~/.hotpath/mcp-wrap.jsonl`.
pub fn run_mcp_wrap(server_name: &str, cmd_and_args: &[String]) -> Result<i32, String> {
    let Some((program, args)) = cmd_and_args.split_first() else {
        return Err("missing wrapped command after `--`".to_string());
    };

    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("spawn `{program}`: {e}"))?;

    let mut child_stdin = child
        .stdin
        .take()
        .ok_or_else(|| "failed to open child stdin".to_string())?;
    let child_stdout = child
        .stdout
        .take()
        .ok_or_else(|| "failed to open child stdout".to_string())?;

    let srv_in = server_name.to_string();
    let in_thread = thread::spawn(move || {
        let stdin = io::stdin();
        let mut reader = BufReader::new(stdin.lock());
        let mut line = String::new();
        while let Ok(n) = reader.read_line(&mut line) {
            if n == 0 {
                break;
            }
            if let Ok(val) = serde_json::from_str::<Value>(line.trim()) {
                if let Some(method) = val.get("method").and_then(Value::as_str) {
                    if method == "tools/call" || method == "tools/list" {
                        let tool = val
                            .get("params")
                            .and_then(|p| p.get("name"))
                            .and_then(Value::as_str);
                        let args_str = val
                            .get("params")
                            .and_then(|p| p.get("arguments"))
                            .map(Value::to_string)
                            .unwrap_or_default();
                        append_wrap_event(&srv_in, method, tool, &args_str);
                    }
                }
            }
            if child_stdin.write_all(line.as_bytes()).is_err() {
                break;
            }
            let _ = child_stdin.flush();
            line.clear();
        }
    });

    let out_thread = thread::spawn(move || {
        let stdout = io::stdout();
        let mut out_lock = stdout.lock();
        let mut reader = BufReader::new(child_stdout);
        let mut line = String::new();
        while let Ok(n) = reader.read_line(&mut line) {
            if n == 0 {
                break;
            }
            if out_lock.write_all(line.as_bytes()).is_err() {
                break;
            }
            let _ = out_lock.flush();
            line.clear();
        }
    });

    let status = child.wait().map_err(|e| format!("wait child: {e}"))?;
    let _ = in_thread.join();
    let _ = out_thread.join();
    Ok(status.code().unwrap_or(0))
}
