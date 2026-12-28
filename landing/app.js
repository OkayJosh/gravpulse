// GravPulse Landing Page Interactions (mirrors Sprout Studio pattern)

(() => {
  const RELEASES_API = "https://api.github.com/repos/OkayJosh/gravpulse-releases/releases/latest";
  const RELEASES_PAGE = "https://github.com/OkayJosh/gravpulse-releases/releases/latest";

  const announcer = document.getElementById("live-announcer");
  const announce = (msg) => {
    if (!announcer) return;
    announcer.textContent = "";
    requestAnimationFrame(() => {
      announcer.textContent = msg;
    });
  };

  // ==================== INTERACTIVE HERO INNER RING ====================
  const innerGroup = document.getElementById("hero-inner-segments");
  const stage = document.getElementById("hero-ring-stage");
  const coreLabel = document.getElementById("hero-core-label");
  const coreValue = document.getElementById("hero-core-value");
  const coreSub = document.getElementById("hero-core-sub");

  const R_IN = 76;
  const CIRC = 2 * Math.PI * R_IN;

  const LENS_DATA = {
    providers: [
      { id: "antigravity", label: "ANTIGRAVITY", share: 74.5, sub: "5.03B · 39,884 calls", color: "#22d3ee" },
      { id: "codex", label: "CODEX CLI", share: 21.3, sub: "1.44B · 15,240 calls", color: "#2dd4bf" },
      { id: "claude", label: "CLAUDE CODE", share: 2.8, sub: "189M · 2,610 calls", color: "#fb923c" },
      { id: "grok", label: "GROK BUILD", share: 1.4, sub: "94M · 1,247 calls", color: "#facc15" },
    ],
    models: [
      { id: "gemini-3.8-flash", label: "GEMINI 3.8 FLASH", share: 48.2, sub: "3.25B · $394.88", color: "#38bdf8" },
      { id: "gemini-4-neon", label: "GEMINI 4 NEON", share: 24.1, sub: "1.63B · $1,760.79", color: "#34d399" },
      { id: "gpt-5.4", label: "GPT-5.4", share: 14.5, sub: "979M · $1,025.96", color: "#2dd4bf" },
      { id: "claude-sonnet", label: "CLAUDE SONNET", share: 8.2, sub: "554M · $189.10", color: "#fb923c" },
      { id: "other", label: "OTHER (6)", share: 5.0, sub: "337M · est/std", color: "#94a3b8" },
    ],
  };

  let activeLens = "providers";

  const resetCore = () => {
    if (!coreLabel || !coreValue || !coreSub) return;
    coreLabel.textContent = activeLens === "providers" ? "ALL TOOLS" : "TOTAL PULSE";
    coreValue.textContent = "6.75B";
    coreSub.textContent = "58,981 calls";
    stage?.classList.remove("is-paused");
  };

  const renderInnerSegments = () => {
    if (!innerGroup) return;
    const items = LENS_DATA[activeLens];
    const gap = activeLens === "providers" ? 6 : 5;
    const usable = CIRC - gap * items.length;
    let cursor = 0;

    innerGroup.innerHTML = "";
    items.forEach((item) => {
      const len = Math.max(5, (item.share / 100) * usable);
      const circle = document.createElementNS("http://www.w3.org/2000/svg", "circle");
      circle.setAttribute("cx", "160");
      circle.setAttribute("cy", "160");
      circle.setAttribute("r", String(R_IN));
      circle.setAttribute("stroke", item.color);
      circle.setAttribute("stroke-width", activeLens === "providers" ? "9" : "8");
      if (activeLens === "providers") circle.setAttribute("stroke-linecap", "round");
      circle.setAttribute("stroke-dasharray", `${len.toFixed(2)} ${CIRC.toFixed(2)}`);
      circle.setAttribute("stroke-dashoffset", `${(-cursor).toFixed(2)}`);
      circle.setAttribute("transform", "rotate(-90 160 160)");
      circle.classList.add("wave-inner", "ring-interactive");

      circle.addEventListener("mouseenter", () => {
        stage?.classList.add("is-paused");
        if (coreLabel && coreValue && coreSub) {
          coreLabel.textContent = item.label;
          coreValue.textContent = `${item.share.toFixed(1)}%`;
          coreSub.textContent = item.sub;
        }
      });
      circle.addEventListener("mouseleave", resetCore);

      innerGroup.appendChild(circle);
      cursor += len + gap;
    });
  };

  renderInnerSegments();

  document.querySelectorAll("[data-hover-ring]").forEach((el) => {
    el.addEventListener("mouseenter", () => {
      stage?.classList.add("is-paused");
      const kind = el.dataset.hoverRing;
      if (!coreLabel || !coreValue || !coreSub) return;
      if (kind === "input") {
        coreLabel.textContent = "INPUT · DEC";
        coreValue.textContent = "1.57B";
        coreSub.textContent = "94.2% cached";
      } else if (kind === "output") {
        coreLabel.textContent = "OUTPUT · DEC";
        coreValue.textContent = "8.6M";
        coreSub.textContent = "incl. thinking";
      }
    });
    el.addEventListener("mouseleave", resetCore);
  });

  document.querySelectorAll(".lens-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      activeLens = btn.dataset.lens || "providers";
      document.querySelectorAll(".lens-btn").forEach((b) => b.classList.toggle("is-active", b === btn));
      renderInnerSegments();
      resetCore();
      announce(`Switched ring lens to ${activeLens}`);
    });
  });

  // ==================== MINI DRAWER TABS ====================
  document.querySelectorAll(".drawer-tab").forEach((tab) => {
    tab.addEventListener("click", () => {
      const target = tab.dataset.drawerTab;
      document.querySelectorAll(".drawer-tab").forEach((t) => t.classList.toggle("is-active", t === tab));
      document.getElementById("panel-projects").hidden = target !== "projects";
      document.getElementById("panel-efficiency").hidden = target !== "efficiency";
    });
  });

  // ==================== DEMO CHAPTER SEEK PILLS ====================
  const demoVideo = document.getElementById("demo-video");
  const chapterPills = Array.from(document.querySelectorAll(".chapter-pill[data-seek]"));
  if (demoVideo && chapterPills.length > 0) {
    const chapters = chapterPills
      .map((pill) => ({ pill, time: Number.parseFloat(pill.dataset.seek || "0") }))
      .sort((a, b) => a.time - b.time);

    const setActiveChapter = (activePill) => {
      chapters.forEach(({ pill }) => {
        const active = pill === activePill;
        pill.classList.toggle("is-active", active);
        pill.setAttribute("aria-pressed", active ? "true" : "false");
      });
    };

    chapters.forEach(({ pill, time }) => {
      pill.addEventListener("click", () => {
        demoVideo.currentTime = time;
        setActiveChapter(pill);
        const playPromise = demoVideo.play();
        if (playPromise && typeof playPromise.catch === "function") {
          playPromise.catch(() => {});
        }
        announce(`Jumped demo to ${pill.textContent.trim()}`);
      });
    });

    demoVideo.addEventListener("timeupdate", () => {
      const t = demoVideo.currentTime;
      let current = chapters[0].pill;
      for (const item of chapters) {
        if (t + 0.15 >= item.time) current = item.pill;
      }
      setActiveChapter(current);
    });
  }

  // ==================== COPY DNF COMMAND ====================
  const copyBtn = document.getElementById("copy-dnf-btn");
  const cmdText = document.getElementById("dnf-cmd-text");
  const copyHint = document.getElementById("copy-hint");
  if (copyBtn && cmdText) {
    copyBtn.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(cmdText.textContent.trim());
        if (copyHint) copyHint.textContent = "Copied";
        announce("Install command copied");
        setTimeout(() => {
          if (copyHint) copyHint.textContent = "Copy";
        }, 1800);
      } catch {
        if (copyHint) copyHint.textContent = "Select";
      }
    });
  }

  // ==================== DOWNLOAD DIALOG + OS DETECTION ====================
  const dialog = document.getElementById("download-dialog");
  const closeBtn = document.getElementById("close-download-dialog");
  const primaryBtn = document.getElementById("primary-download-btn");
  const versionNote = document.getElementById("release-version-note");
  const navVersion = document.getElementById("nav-version-pill");
  const footerVersion = document.getElementById("footer-version-pill");

  const detectOS = () => {
    const ua = navigator.userAgent.toLowerCase();
    if (ua.includes("mac")) return "macos";
    if (ua.includes("win")) return "windows";
    if (ua.includes("ubuntu") || ua.includes("debian")) return "ubuntu";
    return "fedora";
  };

  const detected = detectOS();
  const detectedCard = document.querySelector(`.os-card[data-os="${detected}"]`);
  if (detectedCard) {
    detectedCard.classList.add("is-detected");
    const badge = detectedCard.querySelector(".os-badge");
    if (badge) badge.textContent = "Recommended";
  }

  const labelByOs = {
    fedora: "Download for Fedora (.rpm)",
    ubuntu: "Download for Linux (.deb)",
    macos: "Download for macOS (.dmg)",
    windows: "Download for Windows (.exe)",
  };
  if (primaryBtn && labelByOs[detected]) {
    primaryBtn.textContent = labelByOs[detected];
  }

  const openDialog = () => {
    if (!dialog) return;
    if (typeof dialog.showModal === "function") dialog.showModal();
    else dialog.setAttribute("open", "");
  };

  document.querySelectorAll("[data-open-download]").forEach((btn) => {
    btn.addEventListener("click", openDialog);
  });

  if (closeBtn && dialog) {
    closeBtn.addEventListener("click", () => dialog.close());
    dialog.addEventListener("click", (e) => {
      if (e.target === dialog) dialog.close();
    });
  }

  // ==================== HYDRATE LIVE GITHUB RELEASE ASSETS ====================
  fetch(RELEASES_API)
    .then((res) => (res.ok ? res.json() : null))
    .then((release) => {
      if (!release || !Array.isArray(release.assets)) return;
      const tag = release.tag_name || "v0.2.0";
      if (navVersion) navVersion.textContent = tag;
      if (footerVersion) footerVersion.textContent = tag;
      if (versionNote) {
        versionNote.innerHTML = `Version <strong>${tag}</strong> · 100% local &amp; read-only desktop binary.`;
      }

      const findAsset = (patterns) =>
        release.assets.find((a) => patterns.some((p) => a.name.toLowerCase().endsWith(p)));

      const rpm = findAsset([".rpm"]);
      const deb = findAsset([".deb"]);
      const appimage = findAsset([".appimage"]);
      const dmg = findAsset(["arm64.dmg", "aarch64.dmg", ".dmg"]);
      const exe = findAsset(["-setup.exe", ".exe", ".msi"]);

      const fallback = release.html_url || RELEASES_PAGE;
      const map = {
        fedora: rpm?.browser_download_url || fallback,
        ubuntu: deb?.browser_download_url || appimage?.browser_download_url || fallback,
        appimage: appimage?.browser_download_url || fallback,
        macos: dmg?.browser_download_url || fallback,
        windows: exe?.browser_download_url || fallback,
      };

      Object.entries(map).forEach(([os, url]) => {
        document.querySelectorAll(`.os-card[data-os="${os}"], .dialog-os[data-modal-os="${os}"]`).forEach((el) => {
          el.href = url;
        });
      });

      if (primaryBtn && map[detected]) {
        primaryBtn.href = map[detected];
      }
      if (rpm && cmdText) {
        cmdText.textContent = `sudo dnf install ./${rpm.name}`;
      }
    })
    .catch(() => {
      // Fallback links point to latest GitHub Releases page
    });
})();
