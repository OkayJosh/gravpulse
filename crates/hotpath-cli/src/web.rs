use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use gravpulse_core::hotpath::entities::HotPathReport;

const WEB_HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>Hotpath — Local Telemetry &amp; Skill Studio</title>
<style>
  :root {
    --bg: #05070c; --panel: #0a0e18; --border: rgba(255,255,255,0.07);
    --text: #f8fafc; --muted: #94a3b8; --dim: #64748b;
    --cyan: #22d3ee; --emerald: #34d399; --amber: #fbbf24; --rose: #fb7185;
  }
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body { background: var(--bg); color: var(--text); font-family: ui-sans-serif, system-ui, -apple-system, sans-serif; min-height: 100vh; display: flex; flex-direction: column; }
  .mono { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-variant-numeric: tabular-nums; }
  header { height: 56px; border-bottom: 1px solid var(--border); padding: 0 24px; display: flex; align-items: center; justify-content: space-between; background: rgba(10,14,24,0.85); }
  .brand { display: flex; align-items: center; gap: 12px; font-weight: 600; letter-spacing: -0.01em; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--cyan); box-shadow: 0 0 10px var(--cyan); }
  .pill { font-size: 11px; padding: 4px 10px; border-radius: 999px; border: 1px solid var(--border); color: var(--muted); }
  .pill.ok { border-color: rgba(52,211,153,0.3); color: var(--emerald); background: rgba(52,211,153,0.08); }
  .layout { flex: 1; display: flex; }
  aside { width: 210px; border-right: 1px solid var(--border); padding: 18px 12px; display: flex; flex-direction: column; gap: 4px; background: rgba(10,14,24,0.5); }
  nav button { width: 100%; text-align: left; background: transparent; border: 0; color: var(--muted); padding: 10px 12px; border-radius: 8px; cursor: pointer; font-size: 13px; display: flex; justify-content: space-between; }
  nav button.active { background: rgba(34,211,238,0.1); color: #fff; border-left: 2px solid var(--cyan); }
  main { flex: 1; padding: 28px 36px; max-width: 1180px; }
  .kpis { display: grid; grid-template-columns: repeat(4, 1fr); gap: 16px; margin-bottom: 24px; }
  .card { background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 16px 18px; }
  .kpi-val { font-size: 26px; font-weight: 300; margin-bottom: 4px; }
  .kpi-lbl { font-size: 11px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.14em; }
  table { width: 100%; border-collapse: collapse; background: var(--panel); border: 1px solid var(--border); border-radius: 10px; overflow: hidden; }
  th { text-align: left; font-size: 10px; text-transform: uppercase; letter-spacing: 0.16em; color: var(--dim); padding: 12px 16px; border-bottom: 1px solid var(--border); white-space: nowrap; }
  td { padding: 12px 16px; border-bottom: 1px solid rgba(255,255,255,0.04); font-size: 13px; vertical-align: middle; }
  tr.hot-row { cursor: pointer; transition: background 120ms ease; }
  tr.hot-row:hover { background: rgba(34,211,238,0.05); }
  tr.detail-row td { background: #060911; padding: 16px 20px; border-bottom: 1px solid var(--border); }
  .detail-grid { display: flex; flex-direction: column; gap: 12px; }
  .detail-lbl { font-size: 10px; text-transform: uppercase; letter-spacing: 0.16em; color: var(--dim); margin-bottom: 6px; }
  pre.script-box { background: #0a0e18; border: 1px solid var(--border); border-radius: 8px; padding: 12px 14px; font-size: 12px; line-height: 1.55; color: #e2e8f0; overflow-x: auto; white-space: pre-wrap; word-break: break-word; }
  .meta-row { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; font-size: 12px; color: var(--muted); }
  .copy-btn { background: rgba(34,211,238,0.12); color: var(--cyan); border: 1px solid rgba(34,211,238,0.3); border-radius: 6px; padding: 4px 9px; font-size: 11px; cursor: pointer; }
  .copy-btn:hover { background: rgba(34,211,238,0.22); }
  .nowrap { white-space: nowrap; }
  .badge { font-size: 11px; padding: 2px 8px; border-radius: 999px; border: 1px solid var(--border); }
  .badge.prune { color: var(--rose); border-color: rgba(251,113,133,0.35); background: rgba(251,113,133,0.08); }
  .badge.lazy { color: var(--cyan); border-color: rgba(34,211,238,0.35); background: rgba(34,211,238,0.08); }
  .badge.eager { color: var(--emerald); border-color: rgba(52,211,153,0.35); background: rgba(52,211,153,0.08); }
  code { background: #060911; border: 1px solid var(--border); padding: 3px 7px; border-radius: 6px; font-size: 12px; color: var(--cyan); white-space: nowrap; }
</style>
</head>
<body>
  <header>
    <div class="brand"><span class="dot"></span><span>Hotpath</span><span id="win-pill" class="pill mono">14d</span></div>
  </header>
  <div class="layout">
    <aside>
      <nav>
        <button id="nav-hot" class="active" onclick="showTab('hot')">Hot Paths <span id="cnt-hot" class="mono">0</span></button>
        <button id="nav-dead" onclick="showTab('dead')">Dead Tools <span id="cnt-dead" class="mono">0</span></button>
      </nav>
    </aside>
    <main>
      <div class="kpis">
        <div class="card"><div id="k-runs" class="kpi-val mono">0</div><div class="kpi-lbl">Tool Invocations</div></div>
        <div class="card"><div id="k-hot" class="kpi-val mono" style="color:var(--cyan)">0</div><div class="kpi-lbl">Hot Path Clusters</div></div>
        <div class="card"><div id="k-tok" class="kpi-val mono" style="color:var(--emerald)">0</div><div class="kpi-lbl">Reclaimable Tok/Turn</div></div>
        <div class="card"><div id="k-save" class="kpi-val mono" style="color:var(--emerald)">$0.00</div><div class="kpi-lbl">Est. Monthly Savings</div></div>
      </div>
      <div id="view-hot"></div>
      <div id="view-dead" style="display:none"></div>
    </main>
  </div>
<script>
function esc(s){
  return String(s).replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;').replace(/"/g,'&quot;');
}
function toggleDetail(id){
  const el = document.getElementById('detail-' + id);
  if (el) el.style.display = el.style.display === 'none' ? 'table-row' : 'none';
}
function copyText(btn, text, e){
  e.stopPropagation();
  if (navigator.clipboard) navigator.clipboard.writeText(text);
  const old = btn.textContent;
  btn.textContent = 'Copied';
  setTimeout(() => { btn.textContent = old; }, 1200);
}
function showTab(t){
  document.getElementById('view-hot').style.display = t==='hot' ? 'block' : 'none';
  document.getElementById('view-dead').style.display = t==='dead' ? 'block' : 'none';
  document.getElementById('nav-hot').classList.toggle('active', t==='hot');
  document.getElementById('nav-dead').classList.toggle('active', t==='dead');
}
fetch('/api/report').then(r=>r.json()).then(d=>{
  document.getElementById('win-pill').textContent = d.window_days + 'd';
  document.getElementById('cnt-hot').textContent = d.hot_paths.length;
  document.getElementById('cnt-dead').textContent = d.dead_tool_count;
  document.getElementById('k-runs').textContent = d.total_tool_invocations.toLocaleString();
  document.getElementById('k-hot').textContent = d.hot_paths.length;
  document.getElementById('k-tok').textContent = '-' + d.reclaimable_tokens_per_turn.toLocaleString();
  document.getElementById('k-save').textContent = '-$' + d.estimated_monthly_prompt_savings_usd.toFixed(2);
  const hotRows = d.hot_paths.map((c, idx) => {
    const cmd = 'hotpath promote ' + c.cluster_id + ' --test';
    const providers = Object.entries(c.provider_counts || {}).map(([k,v]) => esc(k) + ': ' + v + '×').join(' · ');
    const samples = (c.sample_commands && c.sample_commands.length ? c.sample_commands : [c.normalized_template])
      .map((s, i) => '<pre class="script-box mono">' + esc(s) + '</pre>').join('');
    const params = (c.parameters && c.parameters.length) ? 'Params: ' + c.parameters.map(p => '<code>' + esc(p) + '</code>').join(' ') : '';
    return `<tr class="hot-row" onclick="toggleDetail(${idx})">
      <td class="mono nowrap" style="color:var(--cyan)">${esc(c.cluster_id)}</td>
      <td class="mono">${esc(c.slug)} <span style="color:var(--dim);font-size:11px">▾</span></td>
      <td class="mono nowrap">${c.invocations}×</td>
      <td class="mono nowrap" style="color:${c.retry_rate>=25?'var(--amber)':'var(--muted)'}">${c.retry_rate.toFixed(0)}%</td>
      <td class="mono nowrap">$${c.attributed_cost_usd.toFixed(2)}</td>
      <td class="nowrap"><code>${esc(cmd)}</code> <button class="copy-btn mono" onclick="copyText(this, '${esc(cmd)}', event)">Copy</button></td>
    </tr>
    <tr id="detail-${idx}" class="detail-row" style="display:none">
      <td colspan="6">
        <div class="detail-grid">
          <div class="meta-row mono">
            <span>${providers}</span>
            <span style="color:var(--emerald)">Est. savings: -$${(c.estimated_monthly_savings_usd||0).toFixed(2)}/mo</span>
            ${params}
          </div>
          <div>
            <div class="detail-lbl mono">Normalized Template</div>
            <pre class="script-box mono" style="color:var(--cyan)">${esc(c.normalized_template)}</pre>
          </div>
          <div>
            <div class="detail-lbl mono">Actual Executed Script Samples (${(c.sample_commands||[]).length})</div>
            ${samples}
          </div>
        </div>
      </td>
    </tr>`;
  }).join('');
  document.getElementById('view-hot').innerHTML = `<table><thead><tr><th>Cluster</th><th>Script Slug (click to inspect)</th><th>Runs</th><th>Retry</th><th>Cost</th><th>Promote Command</th></tr></thead><tbody>${hotRows || '<tr><td colspan="6" class="mono" style="color:var(--dim)">No repeated shell clusters in this window.</td></tr>'}</tbody></table>`;
  const deadRows = d.installed_tools.map(t => `<tr>
    <td class="mono">${t.tool_name}</td>
    <td class="mono" style="color:var(--muted)">${t.harnesses.join(', ')}</td>
    <td class="mono">${t.calls_in_window} calls</td>
    <td class="mono" style="color:var(--amber)">${t.schema_token_tax.toLocaleString()} tok/turn</td>
    <td><span class="badge mono ${t.policy}">${t.policy}</span></td>
  </tr>`).join('');
  document.getElementById('view-dead').innerHTML = `<table><thead><tr><th>Tool / Skill</th><th>Harnesses</th><th>Calls</th><th>Prompt Tax</th><th>Policy</th></tr></thead><tbody>${deadRows || '<tr><td colspan="5" class="mono" style="color:var(--dim)">No installed tools found.</td></tr>'}</tbody></table>`;
});
</script>
</body>
</html>
"#;

fn handle_connection(mut stream: TcpStream, report_json: Arc<String>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let mut buf = [0u8; 4096];
    let Ok(n) = stream.read(&mut buf) else {
        return;
    };
    if n == 0 {
        return;
    }
    let req = String::from_utf8_lossy(&buf[..n]);
    let is_api = req.starts_with("GET /api/report");
    let (content_type, body): (&str, &str) = if is_api {
        ("application/json; charset=utf-8", report_json.as_str())
    } else {
        ("text/html; charset=utf-8", WEB_HTML)
    };
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

/// Starts a 100% local concurrent HTTP server on `127.0.0.1:<port>` serving the Hotpath web report.
pub fn serve_local_report(report: &HotPathReport, port: u16) -> Result<(), String> {
    let addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&addr).map_err(|e| format!("bind {addr}: {e}"))?;
    let report_json = Arc::new(serde_json::to_string(report).unwrap_or_else(|_| "{}".to_string()));

    println!("Hotpath local web UI listening at http://{addr} (Ctrl+C to stop)");

    for stream in listener.incoming().flatten() {
        let json = Arc::clone(&report_json);
        thread::spawn(move || handle_connection(stream, json));
    }
    Ok(())
}
