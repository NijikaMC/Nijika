import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const targets = process.argv.slice(2);
if (targets.length === 0) targets.push("web", "bundler");
if (targets.some((target) => !["web", "bundler", "nodejs"].includes(target))) {
  console.error("Usage: node build-wasm.mjs [web|bundler|nodejs ...]");
  process.exit(1);
}

for (const target of new Set(targets)) {
  const output = target === "nodejs"
    ? resolve(root, "wasm/pkg")
    : resolve(root, "crates/nijika-wasm", `pkg-${target}`);
  const result = spawnSync(
    process.platform === "win32" ? "wasm-pack.exe" : "wasm-pack",
    ["build", "crates/nijika-wasm", "--target", target, "--out-dir", output],
    { cwd: root, stdio: "inherit" },
  );
  if (result.error) {
    console.error(`Unable to start wasm-pack: ${result.error.message}`);
    process.exit(1);
  }
  if (result.status !== 0) process.exit(result.status ?? 1);
  mkdirSync(output, { recursive: true });
  for (const asset of ["README.md", "LICENSE"]) {
    copyFileSync(resolve(root, asset), resolve(output, asset));
  }
}
