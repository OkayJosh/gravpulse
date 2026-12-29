#!/usr/bin/env node
"use strict";

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const https = require("node:https");
const os = require("node:os");
const path = require("node:path");
const pkg = require("../package.json");

const REPO = process.env.HOTPATH_RELEASE_REPO || "OkayJosh/hotpath-releases";
const VERSION = pkg.version;

function resolveTarget() {
  const platform = process.platform;
  const arch = process.arch;
  if (platform === "linux" && arch === "x64") return "hotpath-linux-x86_64";
  if (platform === "darwin" && arch === "arm64") return "hotpath-macos-aarch64";
  if (platform === "darwin" && arch === "x64") return "hotpath-macos-x86_64";
  if (platform === "win32" && arch === "x64") return "hotpath-windows-x86_64.exe";
  throw new Error(`Unsupported platform/arch: ${platform}/${arch}`);
}

function downloadFile(url, dest) {
  return new Promise((resolve, reject) => {
    const req = https.get(url, { headers: { "User-Agent": "etentlabs-hotpath-cli" } }, (res) => {
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
        return downloadFile(res.headers.location, dest).then(resolve, reject);
      }
      if (res.statusCode !== 200) {
        return reject(new Error(`Failed to download ${url} (HTTP ${res.statusCode})`));
      }
      const out = fs.createWriteStream(dest);
      res.pipe(out);
      out.on("finish", () => out.close(resolve));
      out.on("error", reject);
    });
    req.on("error", reject);
  });
}

async function main() {
  const asset = resolveTarget();
  const binDir = path.join(os.homedir(), ".hotpath", "bin", `v${VERSION}`);
  const binPath = path.join(binDir, asset);

  if (!fs.existsSync(binPath)) {
    fs.mkdirSync(binDir, { recursive: true });
    const url = `https://github.com/${REPO}/releases/download/hotpath-v${VERSION}/${asset}`;
    process.stderr.write(`Downloading ${asset} (v${VERSION})...\n`);
    await downloadFile(url, binPath);
    if (process.platform !== "win32") {
      fs.chmodSync(binPath, 0o755);
    }
  }

  const res = spawnSync(binPath, process.argv.slice(2), { stdio: "inherit" });
  process.exit(res.status ?? 1);
}

main().catch((err) => {
  process.stderr.write(`@etentlabs/hotpath error: ${err.message}\n`);
  process.exit(1);
});
