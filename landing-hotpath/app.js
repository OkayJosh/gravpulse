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
    report: {
      title: "report · 14d",
      status: "● 100% local",
      statusWarn: false,
      note: "Local SQLite WAL cache · 12,493 invocations scanned in 0.72s",
      lines: [
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath report --days 14</span>',
        '<span class="t-dim">HOTPATH REPORT · gravpulse · 14d window · 100% local</span>',
        ' ',
        '<span class="t-dim">CLUSTER      SCRIPT SLUG               RUNS   RETRY    COST</span>',
        '<span class="t-prompt">cluster-01</span>   pg-migration-check         42×    <span class="t-warn">31%</span>   $18.40',
        '<span class="t-prompt">cluster-02</span>   docker-compose-reset       27×    11%   $11.20',
        '<span class="t-prompt">cluster-03</span>   parse-ci-flake-logs        19×    <span class="t-err">42%</span>    $8.90',
        ' ',
        '<span class="t-ok">✓ 18 unused MCP tools &amp; skills · Reclaimable: -15,143 tok/turn (-$45.43/mo)</span>',
      ],
      steps: [
        { label: "scan local logs", badge: "12,493 calls", cls: "cyan" },
        { label: "simhash clusters", badge: "3 hot paths", cls: "violet" },
        { label: "audit MCP + skills", badge: "18 unused", cls: "amber" },
        { label: "ready to promote", badge: "-$45.43/mo", cls: "emerald" },
      ],
    },
    promote: {
      title: "promote · cluster-01",
      status: "● tests pass",
      statusWarn: false,
      note: "Compiles repeated ad-hoc commands into a versioned Git-reviewable skill bundle",
      lines: [
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath promote cluster-01 --test</span>',
        '<span class="t-dim">Inspecting 5 redacted runs of cluster-01 (pg-migration-check)...</span>',
        'Extracted parameters: <span class="t-prompt">$DATABASE_URL</span>, <span class="t-prompt">--schema</span>',
        '<span class="t-ok">+</span> .hotpath/skills/pg-migration-check/SKILL.md',
        '<span class="t-ok">+</span> .hotpath/skills/pg-migration-check/run.sh',
        '<span class="t-ok">+</span> .hotpath/skills/pg-migration-check/test.sh',
        '<span class="t-ok">✓ bash -n syntax check passed</span>',
        '<span class="t-ok">✓ smoke test fixture passed (3/3 assertions)</span>',
      ],
      steps: [
        { label: "extract params", badge: "2 vars", cls: "cyan" },
        { label: "write SKILL.md", badge: "v1.0.0", cls: "violet" },
        { label: "run smoke test", badge: "3/3 pass", cls: "emerald" },
        { label: "sync harnesses", badge: "3 targets", cls: "emerald" },
      ],
    },
    prune: {
      title: "prune · 30d",
      status: "● -13.6k tok",
      statusWarn: true,
      note: "Non-destructive: writes .bak backup and sets defer_loading: true on unused MCP servers",
      lines: [
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath prune --days 30 --dry-run</span>',
        '<span class="t-dim">41 installed tools, skills &amp; rule files audited</span>',
        'mcp:google-kubernetes-engine    0 calls   <span class="t-warn">1,223 tok</span>   <span class="t-err">→ prune</span>',
        'mcp:elasticsearch-mcp-server    0 calls   <span class="t-warn">1,200 tok</span>   <span class="t-err">→ prune</span>',
        'mcp:postgres                    0 calls   <span class="t-warn">1,200 tok</span>   <span class="t-err">→ prune</span>',
        'skill:cloudflare                0 calls     <span class="t-warn">260 tok</span>   <span class="t-err">→ prune</span>',
        ' ',
        '<span class="t-ok">Reclaimed: -13,683 tokens/turn · Est. savings: -$41.05/mo</span>',
      ],
      steps: [
        { label: "audit MCP schemas", badge: "9 unused", cls: "amber" },
        { label: "audit local skills", badge: "11 unused", cls: "amber" },
        { label: "check rule files", badge: "healthy", cls: "cyan" },
        { label: "defer_loading", badge: "-13.6k tok", cls: "emerald" },
      ],
    },
    profile: {
      title: "profile · writing",
      status: "● exclusive",
      statusWarn: false,
      note: "Parks unused skills in ~/.hotpath/skill-library/ (0 tok/turn) and restores anytime",
      lines: [
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath archive unused</span>',
        '<span class="t-ok">✓</span> Parked 11 unused skills → ~/.hotpath/skill-library/ (-2,860 tok/turn)',
        ' ',
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath profile apply writing --exclusive</span>',
        '<span class="t-ok">✓</span> Activated: personal-writing-voice, ai-detector-eval',
        '<span class="t-dim">○ Parked 12 other global skills (0 tok/turn, reversible)</span>',
        '<span class="t-prompt">$</span> <span class="t-cmd">hotpath use cua-driver --repo</span>',
        '<span class="t-ok">✓</span> Linked cua-driver into current repo only',
      ],
      steps: [
        { label: "archive unused", badge: "11 parked", cls: "cyan" },
        { label: "apply profile", badge: "writing", cls: "violet" },
        { label: "repo-only skill", badge: "cua-driver", cls: "emerald" },
        { label: "global prompt", badge: "lean", cls: "emerald" },
      ],
    },
  };

  const demoOrder = ["report", "promote", "prune", "profile"];
  let activeDemo = "report";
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
  playDemo("report");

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
      desc: "Read-only Hot Paths discovery built into GravPulse Desktop alongside your live concentric token rings.",
      cmd: "GravPulse Desktop v0.3 (Read-Only)",
    },
  };

  const tabs = document.querySelectorAll(".showcase-tab");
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
