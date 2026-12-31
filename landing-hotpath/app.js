(() => {
  // 1. 3D Hollow Undulating Dot-Plane Canvas with Glowing Cyan/Violet Hotpath Curve
  const canvas = document.getElementById("dot-plane");
  if (canvas) {
    const ctx = canvas.getContext("2d");
    let w = 0, h = 0, dpr = Math.min(window.devicePixelRatio || 1, 2);
    const resize = () => {
      const rect = canvas.parentElement.getBoundingClientRect();
      w = rect.width;
      h = rect.height;
      canvas.width = Math.floor(w * dpr);
      canvas.height = Math.floor(h * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };
    resize();
    window.addEventListener("resize", resize);

    const cols = 64;
    const rows = 34;
    let t = 0;

    function renderPlane() {
      ctx.clearRect(0, 0, w, h);
      const horizonY = h * 0.44;
      const spreadX = w * 1.35;
      const fov = 420;
      const pathPts = [];

      for (let r = 0; r < rows; r++) {
        const zNorm = r / (rows - 1); // 0 = far, 1 = near
        const z = 120 + (1 - zNorm) * 760;
        const scale = fov / z;
        const depthFade = Math.pow(zNorm, 0.85) * (1 - Math.pow(zNorm, 4) * 0.35);

        for (let c = 0; c < cols; c++) {
          const xNorm = (c / (cols - 1)) - 0.5;
          const worldX = xNorm * spreadX;
          // Undulating hollow valley wave
          const wave =
            Math.sin(c * 0.22 + t * 0.9) * 26 +
            Math.cos(r * 0.32 - t * 0.7) * 18 +
            Math.pow(xNorm * 2.0, 2) * 75;
          const worldY = 175 - wave;

          const sx = w * 0.5 + worldX * scale;
          const sy = horizonY + worldY * scale;

          // Center hotpath spine (curved line through the terrain)
          const pathCenter = Math.sin(zNorm * 3.1 + 0.4) * 0.08;
          const distToPath = Math.abs(xNorm - pathCenter);

          if (c === Math.round((pathCenter + 0.5) * (cols - 1))) {
            pathPts.push({ x: sx, y: sy, alpha: depthFade });
          }

          const isNearPath = distToPath < 0.025;
          const size = Math.max(1.1, scale * (isNearPath ? 2.5 : 1.7));
          if (isNearPath) {
            ctx.fillStyle = `rgba(34, 211, 238, ${Math.min(0.95, depthFade * 1.15)})`;
          } else {
            ctx.fillStyle = `rgba(203, 213, 225, ${depthFade * 0.38})`;
          }
          ctx.fillRect(sx, sy, size, size);
        }
      }

      // Draw glowing cyan -> violet hotpath beam through the dot valley
      if (pathPts.length > 2) {
        ctx.save();
        const grad = ctx.createLinearGradient(w * 0.5, horizonY, w * 0.5, h);
        grad.addColorStop(0, "rgba(192, 132, 252, 0.2)");
        grad.addColorStop(0.45, "rgba(34, 211, 238, 0.95)");
        grad.addColorStop(1, "rgba(34, 211, 238, 0.35)");
        ctx.strokeStyle = grad;
        ctx.lineWidth = 2.2;
        ctx.shadowColor = "rgba(34, 211, 238, 0.8)";
        ctx.shadowBlur = 18;
        ctx.beginPath();
        pathPts.forEach((p, i) => (i === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)));
        ctx.stroke();
        ctx.restore();
      }

      t += 0.012;
      if (!window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
        requestAnimationFrame(renderPlane);
      }
    }
    renderPlane();
  }

  // 2. Interactive Hero Terminal + Step-Trace Inspector
  const demos = {
    audit: {
      title: "audit · 10s",
      status: "● -$54.30/mo found",
      statusWarn: true,
      note: "Real anonymized audit card · 100% local SQLite · 0 cloud uploads · 1,896 secrets redacted",
      lines: [
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath report --card</span>',
        '<span class="t-prompt">╭──────────────────────────────────────────────────────────────╮</span>',
        '<span class="t-prompt">│</span> <span class="t-cmd">HOTPATH AI WASTE AUDIT</span> · fintech-api        · 14d window      <span class="t-prompt">│</span>',
        '<span class="t-prompt">├──────────────────────────────────────────────────────────────┤</span>',
        '<span class="t-prompt">│</span> Dead MCP/Skill Tax : <span class="t-warn">-16,479 tok/turn</span> (<span class="t-ok">-$49.44/mo</span>) [23 dead] <span class="t-prompt">│</span>',
        '<span class="t-prompt">│</span> 0-Token Jobs Saved : <span class="t-ok">$4.62</span> (2 runs · 0 LLM tokens)           <span class="t-prompt">│</span>',
        '<span class="t-prompt">│</span> Est. Monthly Waste : <span class="t-err">-$54.30/mo</span> reclaimable locally          <span class="t-prompt">│</span>',
        '<span class="t-prompt">│</span> <span class="t-ok">100% local</span> · 1,896 secrets redacted · 0 cloud uploads        <span class="t-prompt">│</span>',
        '<span class="t-prompt">╰──────────────────────────────────────────────────────────────╯</span>',
      ],
      steps: [
        { label: "scan 4 harnesses", badge: "0.4s", cls: "cyan" },
        { label: "redact secrets", badge: "1,896 scrubbed", cls: "violet" },
        { label: "dead MCP tax", badge: "-16.5k tok", cls: "amber" },
        { label: "graduated ROI", badge: "$2.31/run", cls: "emerald" },
      ],
    },
    capture: {
      title: "capture · day 1",
      status: "● tests pass",
      statusWarn: false,
      note: "Distills exploratory chatter into clean parameterized steps & guards mutating commands",
      lines: [
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath capture --distill --name prod-auth-triage --test</span>',
        '<span class="t-ok">✓</span> Distilled <span class="t-cmd">19 → 4 step(s)</span> from Antigravity session <span class="t-dim">a644956f</span>',
        '<span class="t-warn">!</span> Guarded 1 mutating command with <span class="t-cmd">[HOTPATH GUARD]</span>',
        '<span class="t-ok">✓</span> Baseline agent cost recorded: <span class="t-warn">$2.31 / run</span> (6.1M tokens)',
        '<span class="t-ok">✓</span> bash -n syntax check &amp; smoke test passed',
        ' ',
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath schedule prod-auth-triage --cron "0 * * * *"</span>',
        '<span class="t-ok">✓</span> Scheduled hourly via native OS timer · <span class="t-prompt">$0.00 / run</span>',
      ],
      steps: [
        { label: "distill session", badge: "19 → 4 steps", cls: "cyan" },
        { label: "safety guard", badge: "0 mutations", cls: "violet" },
        { label: "smoke test", badge: "pass", cls: "emerald" },
        { label: "native OS timer", badge: "hourly $0", cls: "emerald" },
      ],
    },
    run: {
      title: "run · days 2–13",
      status: "● 0 tokens",
      statusWarn: false,
      note: "Supports --dry-run (untouched ROI), typed params, OS keychain secrets & hotpath logs",
      lines: [
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath run prod-auth-triage --window-hours 12</span>',
        '<span class="t-dim">PROD signup blocks: 5× SIGNUP_DEVICE_CAP_HIT · 0 trip switches</span>',
        '<span class="t-ok">✓</span> prod-auth-triage completed in 19.3s · <span class="t-prompt">0 tokens · $0.00</span> <span class="t-dim">(saved ~$2.31)</span>',
        ' ',
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath list</span>',
        '<span class="t-prompt">prod-auth-triage</span>   <span class="t-ok">● healthy</span>   hourly          12×   <span class="t-ok">$27.72</span>',
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath logs prod-auth-triage</span>',
        '<span class="t-ok">✓</span> 2026-12-31 09:59 UTC  exit=0  19.37s  saved=$2.31',
      ],
      steps: [
        { label: "typed params", badge: "--window-hours", cls: "cyan" },
        { label: "LLM calls", badge: "0 tokens", cls: "emerald" },
        { label: "update streak", badge: "12× pass", cls: "violet" },
        { label: "avoided spend", badge: "$27.72 saved", cls: "emerald" },
      ],
    },
    repair: {
      title: "repair · day 14 drift",
      status: "● escalate once",
      statusWarn: true,
      note: "Pings desktop/Slack on failure, hands your agent only the redacted diff, then resumes $0 runs",
      lines: [
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath run prod-auth-triage</span>',
        '<span class="t-err">✗</span> prod-auth-triage failed (exit 5) — marked <span class="t-warn">needs_repair</span>',
        '<span class="t-dim">→ Sent desktop + Slack alert with redacted stderr excerpt</span>',
        ' ',
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath repair prod-auth-triage</span>',
        '<span class="t-dim">→ Emitted minimal repair prompt (run.sh + test.sh + stderr diff)</span>',
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath repair prod-auth-triage --resume</span>',
        '<span class="t-ok">✓</span> Smoke test passed — back to <span class="t-ok">healthy</span> ($0.00 runs resumed)',
      ],
      steps: [
        { label: "catch drift", badge: "exit 5", cls: "amber" },
        { label: "notify user", badge: "Slack/desktop", cls: "cyan" },
        { label: "agent patches", badge: "1 line", cls: "violet" },
        { label: "resume $0 runs", badge: "healthy", cls: "emerald" },
      ],
    },
    prune: {
      title: "prune · 30d",
      status: "● -16.5k tok",
      statusWarn: true,
      note: "Exact token counts from local MCP schemas (`~` = estimate) · already-deferred servers excluded",
      lines: [
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath prune --days 30 --dry-run</span>',
        '<span class="t-dim">48 installed tools, skills &amp; rule files audited</span>',
        'mcp:google-kubernetes-engine    0 calls   <span class="t-warn"> 5,899 tok</span>   <span class="t-err">→ prune</span>',
        'mcp:elasticsearch-mcp-server    0 calls   <span class="t-warn">~1,200 tok</span>   <span class="t-err">→ prune</span>',
        'mcp:postgres                    0 calls   <span class="t-warn">~1,200 tok</span>   <span class="t-err">→ prune</span>',
        'mcp:stripe                      0 calls   <span class="t-dim"> 2,140 tok</span>   <span class="t-dim">deferred</span>',
        ' ',
        '<span class="t-ok">Reclaimed (eager unused only): -16,479 tok/turn · -$49.44/mo</span>',
      ],
      steps: [
        { label: "exact schemas", badge: "disk JSON", cls: "cyan" },
        { label: "alias matching", badge: "0 false flags", cls: "violet" },
        { label: "skip deferred", badge: "honest ROI", cls: "emerald" },
        { label: "reclaim eager", badge: "-16.5k tok", cls: "emerald" },
      ],
    },
  };

  const demoOrder = ["audit", "capture", "run", "repair", "prune"];
  let activeDemo = "audit";
  let autoTimer = null;
  let paused = false;
  const termWindow = document.querySelector(".term-window");
  const termOut = document.getElementById("term-output");
  const traceTitle = document.getElementById("trace-title");
  const traceStatus = document.getElementById("trace-status");
  const traceSteps = document.getElementById("trace-steps");
  const termNote = document.getElementById("term-note");

  function scheduleNext() {
    if (autoTimer) clearTimeout(autoTimer);
    if (paused || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    autoTimer = setTimeout(() => {
      const nextIdx = (demoOrder.indexOf(activeDemo) + 1) % demoOrder.length;
      playDemo(demoOrder[nextIdx]);
    }, 4600);
  }

  function playDemo(key) {
    activeDemo = key;
    const d = demos[key];
    if (!d || !termOut) return;
    document.querySelectorAll(".term-tab").forEach((b) => b.classList.toggle("active", b.dataset.demo === key));
    traceTitle.textContent = d.title;
    traceStatus.textContent = d.status;
    traceStatus.classList.toggle("warn", d.statusWarn);
    termNote.textContent = d.note;
    termOut.innerHTML = d.lines
      .map((html, i) => `<div class="t-line" style="animation-delay:${i * 110}ms">${html}</div>`)
      .join("");
    traceSteps.innerHTML = d.steps
      .map((s, i) => `<div class="trace-card ${s.cls} t-line" style="animation-delay:${180 + i * 160}ms"><span>${s.label}</span><span class="trace-badge">${s.badge}</span></div>`)
      .join("");
    scheduleNext();
  }

  document.querySelectorAll(".term-tab").forEach((b) =>
    b.addEventListener("click", () => {
      paused = false;
      playDemo(b.dataset.demo);
    })
  );
  const replayBtn = document.getElementById("replay-demo");
  if (replayBtn) {
    replayBtn.addEventListener("click", () => {
      paused = false;
      playDemo(activeDemo);
    });
  }
  if (termWindow) {
    termWindow.addEventListener("mouseenter", () => {
      paused = true;
      if (autoTimer) clearTimeout(autoTimer);
    });
    termWindow.addEventListener("mouseleave", () => {
      paused = false;
      scheduleNext();
    });
  }
  playDemo("audit");

  // 2b. Story Demo Video Chapter Seek Pills
  const demoVideo = document.getElementById("demo-video");
  const seekBtns = document.querySelectorAll("[data-seek]");
  if (demoVideo && seekBtns.length) {
    seekBtns.forEach((btn) => {
      btn.addEventListener("click", () => {
        seekBtns.forEach((b) => b.classList.remove("active"));
        btn.classList.add("active");
        demoVideo.currentTime = Number(btn.dataset.seek) || 0;
        demoVideo.play().catch(() => {});
      });
    });
  }

  // 3. Product Showcase Tabs
  const shots = {
    cli: {
      src: "./assets/cli-init-report.jpg?v=2",
      alt: "Hotpath CLI Init and Report TUI",
      desc: "Backfills local agent logs in seconds, clusters repeated scripts, and quantifies dead-weight MCP/skill token tax.",
      cmd: "$ hotpath report --days 14",
    },
    promote: {
      src: "./assets/web-skill-promotion.jpg?v=2",
      alt: "Hotpath Skill Promotion and Sync",
      desc: "Inspect generated SKILL.md, parameterized run.sh, smoke test results, and cross-harness sync targets before writing.",
      cmd: "$ hotpath promote cluster-01 --test",
    },
    prune: {
      src: "./assets/web-context-pruner.jpg?v=2",
      alt: "Hotpath Context-Window Pruner",
      desc: "Audit every MCP server, local skill, and rule file by 30-day call count and per-turn token tax.",
      cmd: "$ hotpath prune --days 30 --dry-run",
    },
    sync: {
      src: "./assets/web-harness-sync.jpg?v=2",
      alt: "Hotpath Cross-Harness Skill Sync",
      desc: "Keep promoted skill bundles synchronized across Claude Code, Cursor, Codex CLI, and Antigravity.",
      cmd: "$ hotpath sync --targets claude,cursor,agents",
    },
    gravpulse: {
      src: "./assets/gravpulse-drawer.jpg?v=2",
      alt: "GravPulse v0.3 Hot Paths Drawer",
      desc: "See graduated zero-token jobs, streaks, and cumulative dollars saved alongside your live concentric token rings in GravPulse Desktop.",
      cmd: "GravPulse Desktop v0.3 (Graduated Jobs + Savings)",
    },
  };

  const tabs = document.querySelectorAll("[data-shot]");
  const img = document.getElementById("showcase-img");
  const desc = document.getElementById("showcase-desc");
  const cmd = document.getElementById("showcase-cmd");
  tabs.forEach((btn) => {
    btn.addEventListener("click", () => {
      const item = shots[btn.dataset.shot];
      if (!item) return;
      tabs.forEach((t) => t.classList.remove("active"));
      btn.classList.add("active");
      img.src = item.src;
      img.alt = item.alt;
      desc.textContent = item.desc;
      cmd.textContent = item.cmd;
    });
  });

  // 4. Copy Install Command
  const copyBtn = document.getElementById("copy-install");
  const installCmd = document.getElementById("install-cmd");
  if (copyBtn && installCmd) {
    copyBtn.addEventListener("click", () => {
      if (navigator.clipboard) navigator.clipboard.writeText(installCmd.textContent.trim());
      copyBtn.textContent = "Copied";
      setTimeout(() => { copyBtn.textContent = "Copy"; }, 1400);
    });
  }

  // 5. Interactive Savings Calculator
  const slDevs = document.getElementById("sl-devs");
  const slRuns = document.getElementById("sl-runs");
  const slDead = document.getElementById("sl-dead");
  const valDevs = document.getElementById("val-devs");
  const valRuns = document.getElementById("val-runs");
  const valDead = document.getElementById("val-dead");
  const outBefore = document.getElementById("out-before");
  const outSaved = document.getElementById("out-saved");
  const outTok = document.getElementById("out-tok");

  function updateCalc() {
    const devs = Number(slDevs.value);
    const runs = Number(slRuns.value);
    const dead = Number(slDead.value);
    valDevs.textContent = `${devs} ${devs === 1 ? "dev" : "devs"}`;
    valRuns.textContent = `${runs} runs`;
    valDead.textContent = `${dead} tools`;
    const scriptWaste = devs * runs * 22 * 0.32;
    const tokPerTurn = dead * 800;
    const promptWaste = devs * (tokPerTurn * 1000 / 1_000_000) * 3.0;
    const totalBefore = scriptWaste + promptWaste;
    const reclaimed = scriptWaste * 0.85 + promptWaste * 0.9;
    outBefore.textContent = `$${Math.round(totalBefore).toLocaleString()}/mo`;
    outSaved.textContent = `-$${Math.round(reclaimed).toLocaleString()}/mo`;
    outTok.textContent = `-${tokPerTurn.toLocaleString()} tok/turn`;
  }
  [slDevs, slRuns, slDead].forEach((el) => el && el.addEventListener("input", updateCalc));
  updateCalc();
})();
