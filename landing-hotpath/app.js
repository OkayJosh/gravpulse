(() => {
  const shots = {
    cli: {
      src: "./assets/cli-init-report.jpg",
      alt: "Hotpath CLI Init and Report TUI",
      desc: "Backfills local agent logs in seconds, clusters repeated scripts, and quantifies dead-weight MCP/skill token tax.",
      cmd: "$ hotpath report --days 14",
    },
    promote: {
      src: "./assets/web-skill-promotion.jpg",
      alt: "Hotpath Skill Promotion and Sync",
      desc: "Inspect generated SKILL.md, parameterized run.sh, smoke test results, and cross-harness sync targets before writing.",
      cmd: "$ hotpath promote cluster-01 --test",
    },
    prune: {
      src: "./assets/web-context-pruner.jpg",
      alt: "Hotpath Context-Window Pruner",
      desc: "Audit every MCP server, local skill, and rule file by 30-day call count and per-turn token tax.",
      cmd: "$ hotpath prune --days 30 --dry-run",
    },
    sync: {
      src: "./assets/web-harness-sync.jpg",
      alt: "Hotpath Cross-Harness Skill Sync",
      desc: "Keep promoted skill bundles synchronized across Claude Code, Cursor, Codex CLI, and Antigravity.",
      cmd: "$ hotpath sync --targets claude,cursor,agents",
    },
    gravpulse: {
      src: "./assets/gravpulse-drawer.jpg",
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
      const key = btn.dataset.shot;
      const item = shots[key];
      if (!item) return;
      tabs.forEach((t) => t.classList.remove("active"));
      btn.classList.add("active");
      img.src = item.src;
      img.alt = item.alt;
      desc.textContent = item.desc;
      cmd.textContent = item.cmd;
    });
  });

  // Copy install command
  const copyBtn = document.getElementById("copy-install");
  const installCmd = document.getElementById("install-cmd");
  if (copyBtn && installCmd) {
    copyBtn.addEventListener("click", () => {
      if (navigator.clipboard) {
        navigator.clipboard.writeText(installCmd.textContent.trim());
      }
      copyBtn.textContent = "Copied";
      setTimeout(() => {
        copyBtn.textContent = "Copy";
      }, 1400);
    });
  }

  // Interactive savings calculator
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

    // Model assumptions:
    // - Each repeated improvised script run costs ~$0.32 in LLM turns/retries (22 workdays/mo)
    // - Each unused MCP/skill adds ~800 tokens/turn across ~1,000 turns/dev/mo at $3/1M input tokens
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
