#!/usr/bin/env node
/**
 * Atomically bumps GravPulse version across:
 *   - package.json
 *   - src-tauri/Cargo.toml
 *   - src-tauri/tauri.conf.json
 *
 * Usage:
 *   npm run release:bump -- patch
 *   npm run release:bump -- minor
 *   npm run release:bump -- major
 *   npm run release:bump -- 0.2.0
 */

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const pkgPath = path.join(root, "package.json");
const cargoPath = path.join(root, "src-tauri", "Cargo.toml");
const tauriConfPath = path.join(root, "src-tauri", "tauri.conf.json");

const arg = process.argv[2]?.trim();
if (!arg) {
  console.error(
    "Usage: npm run release:bump -- <patch|minor|major|X.Y.Z>"
  );
  process.exit(1);
}

const pkg = JSON.parse(fs.readFileSync(pkgPath, "utf8"));
const current = pkg.version;
const semverRe = /^(\d+)\.(\d+)\.(\d+)$/;
const match = semverRe.exec(current);
if (!match) {
  console.error(`Current version in package.json is not valid semver: ${current}`);
  process.exit(1);
}

let [major, minor, patch] = match.slice(1).map(Number);
let nextVersion;

if (arg === "patch") {
  nextVersion = `${major}.${minor}.${patch + 1}`;
} else if (arg === "minor") {
  nextVersion = `${major}.${minor + 1}.0`;
} else if (arg === "major") {
  nextVersion = `${major + 1}.0.0`;
} else if (semverRe.test(arg.replace(/^v/, ""))) {
  nextVersion = arg.replace(/^v/, "");
} else {
  console.error(
    `Invalid version argument "${arg}". Use patch, minor, major, or X.Y.Z.`
  );
  process.exit(1);
}

// 1. Update package.json
pkg.version = nextVersion;
fs.writeFileSync(pkgPath, `${JSON.stringify(pkg, null, 2)}\n`, "utf8");

// 2. Update src-tauri/tauri.conf.json
const tauriConf = JSON.parse(fs.readFileSync(tauriConfPath, "utf8"));
tauriConf.version = nextVersion;
fs.writeFileSync(tauriConfPath, `${JSON.stringify(tauriConf, null, 2)}\n`, "utf8");

// 3. Update [package] version in src-tauri/Cargo.toml
const cargoToml = fs.readFileSync(cargoPath, "utf8");
const updatedCargo = cargoToml.replace(
  /^version = "[^"]+"$/m,
  `version = "${nextVersion}"`
);
if (updatedCargo === cargoToml && current !== nextVersion) {
  console.error("Failed to locate version field in src-tauri/Cargo.toml");
  process.exit(1);
}
fs.writeFileSync(cargoPath, updatedCargo, "utf8");

console.log(`Bumped GravPulse version: ${current} -> ${nextVersion}`);
console.log("\nNext steps to publish the release:");
console.log(`  git add package.json src-tauri/Cargo.toml src-tauri/tauri.conf.json`);
console.log(`  git commit -m "chore(release): bump version to v${nextVersion}"`);
console.log(`  git tag v${nextVersion}`);
console.log(`  git push origin main --tags`);
