#!/usr/bin/env node
/**
 * Rune desktop dev launcher: starts an isolated `adl-server`, waits for its
 * port line, then runs `cargo run -p adlo-rune` with `ADL_SERVER_URL`.
 */
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const adloRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const cargo = process.platform === "win32" ? "cargo.exe" : "cargo";
const serverExe = path.join(
  adloRoot,
  "target",
  "debug",
  process.platform === "win32" ? "adl-server.exe" : "adl-server",
);

function main() {
  const build = spawnSync(cargo, ["build", "-p", "adl-server"], { cwd: adloRoot, stdio: "inherit" });
  if (build.status !== 0) {
    process.exit(build.status ?? 1);
  }
  const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), "adl-rune-dev-"));
  const server = spawn(serverExe, ["--port", "0", "--data-dir", dataDir], {
    cwd: adloRoot,
    env: {
      ...process.env,
      ADL_STORAGE_LOCATOR_PATH: path.join(dataDir, "storage-locator.json"),
      ADL_LOG_DIR: path.join(dataDir, "logs"),
    },
    stdio: ["ignore", "pipe", "pipe"],
  });
  server.stderr.pipe(process.stderr);
  let pending = "";
  let started = false;
  const cleanup = () => {
    try {
      server.kill();
    } catch {
      // already stopped
    }
    try {
      fs.rmSync(dataDir, { recursive: true, force: true });
    } catch {
      // ignore cleanup failure
    }
  };
  process.on("SIGINT", () => {
    cleanup();
    process.exit(0);
  });
  process.on("SIGTERM", () => {
    cleanup();
    process.exit(0);
  });
  server.once("exit", (code) => {
    if (!started) {
      cleanup();
      process.exit(code ?? 1);
    }
  });
  server.stdout.setEncoding("utf8");
  server.stdout.on("data", (chunk) => {
    process.stdout.write(chunk);
    pending += chunk;
    const match = /^AD_SERVER_PORT=(\d+)$/m.exec(pending);
    if (!match || started) return;
    started = true;
    const url = `http://127.0.0.1:${match[1]}`;
    console.log(`[rune-dev] server=${url}`);
    const app = spawn(cargo, ["run", "-p", "adlo-rune"], {
      cwd: adloRoot,
      env: { ...process.env, ADL_SERVER_URL: url },
      stdio: "inherit",
    });
    app.once("exit", (code) => {
      cleanup();
      process.exit(code ?? 0);
    });
  });
}

main();
