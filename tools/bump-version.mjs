// Bump the MicTap version in one shot so nothing drifts.
// Cargo.toml is the source of truth (Tauri reads its version from there);
// package.json is kept in sync for tidiness.
//
// Usage:  node tools/bump-version.mjs 0.2.0
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const version = process.argv[2];

if (!/^\d+\.\d+\.\d+$/.test(version || "")) {
  console.error("Usage: node tools/bump-version.mjs X.Y.Z  (e.g. 0.2.0)");
  process.exit(1);
}

// package.json
const pkgPath = path.join(root, "package.json");
const pkg = JSON.parse(fs.readFileSync(pkgPath, "utf8"));
pkg.version = version;
fs.writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + "\n");

// src-tauri/Cargo.toml — only the [package] version line (starts at column 0,
// so `rust-version` and dependency `version = "2"` entries are untouched).
const cargoPath = path.join(root, "src-tauri", "Cargo.toml");
let cargo = fs.readFileSync(cargoPath, "utf8");
if (!/^version = ".*"$/m.test(cargo)) {
  console.error("Could not find the package version line in Cargo.toml");
  process.exit(1);
}
cargo = cargo.replace(/^version = ".*"$/m, `version = "${version}"`);
fs.writeFileSync(cargoPath, cargo);

console.log(`Version set to ${version}. Next:`);
console.log(`  git commit -am "Release v${version}"`);
console.log(`  git tag v${version}`);
console.log(`  git push && git push origin v${version}`);
