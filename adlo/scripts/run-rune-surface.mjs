#!/usr/bin/env node
/**
 * Rune dev launcher for desktop, wasm32 browser preview, or both.
 *
 * Each run gets an isolated temp data dir, storage locator, adl-server port,
 * preview port and log dir. Worktrees derive distinct `ADL_INSTANCE_ID` values
 * (through `instance-id.mjs`), and paths are resolved from this worktree's
 * `adlo/` directory so parallel sessions use separate data, ports, logs and
 * process targets.
 *
 * Usage:
 *   node scripts/run-rune-surface.mjs [--mode desktop|web|both]
 *     [--server-port <n>] [--web-port <n>] [--web-dir <dir>] [--no-build] [--open]
 *     [--log-level <error|warn|info|debug|trace>]
 *     [--log-mode <overwrite|append|multi>]
 *     [--terminal-log-mode <overwrite|append|multi>]
 *     [--debug-log-mode <overwrite|append|multi>]
 *     [--perf-telemetry] [--log-dir <dir>] [--keep-logs]
 */
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { resolveInstance } from "./instance-id.mjs";
import { startPreviewServer } from "./rune-web-preview.mjs";

const ADLO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const MODES = new Set(["desktop", "web", "both"]);
const LOG_LEVELS = new Set(["error", "warn", "info", "debug", "trace"]);
const LOG_MODES = new Set(["overwrite", "append", "multi"]);
const EXE_SUFFIX = process.platform === "win32" ? ".exe" : "";

export function usage() {
  return [
    "usage: node scripts/run-rune-surface.mjs [options]",
    "",
    "  --mode <desktop|web|both>       desktop (default), browser preview, or both",
    "  --server-port <n>               adl-server port (default: 0 = ephemeral)",
    "  --web-port <n>                  browser preview port (default: 0 = ephemeral)",
    "  --web-dir <dir>                 serve a prebuilt web bundle (skips wasm build)",
    "  --no-build                      reuse existing server/desktop binaries (web still builds unless --web-dir)",
    "  --open                          open the browser preview URL",
    "  --log-level <level>             error|warn|info|debug|trace",
    "  --log-mode <mode>               overwrite|append|multi (server terminal+debug)",
    "  --terminal-log-mode <mode>      overwrite|append|multi",
    "  --debug-log-mode <mode>         overwrite|append|multi",
    "  --perf-telemetry                enable adl-server perf telemetry",
    "  --log-dir <dir>                 write logs outside the temp data dir",
    "  --keep-logs                     keep the run data dir (logs + web stage)",
    "  --help                          show this help",
  ].join("\n");
}

function parsePort(value, flag) {
  const port = Number(value);
  if (!Number.isInteger(port) || port < 0 || port > 65535) {
    throw new Error(`${flag} must be an integer between 0 and 65535`);
  }
  return port;
}

function parseModeValue(value, flag, allowed, label) {
  const normalized = String(value).trim().toLowerCase();
  if (!allowed.has(normalized)) {
    throw new Error(`${flag} must be ${label}`);
  }
  return normalized;
}

function nextValue(argv, index, flag) {
  const value = argv[index + 1];
  if (value === undefined || value.startsWith("--")) {
    throw new Error(`missing value for ${flag}`);
  }
  return value;
}

export function parseArgs(argv) {
  const options = {
    mode: "desktop",
    help: false,
    noBuild: false,
    open: false,
    serverPort: 0,
    webPort: 0,
    webDir: null,
    logLevel: null,
    logMode: null,
    terminalLogMode: null,
    debugLogMode: null,
    perfTelemetry: false,
    logDir: null,
    keepLogs: false,
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--") {
      continue;
    }
    if (arg === "--help" || arg === "-h") {
      options.help = true;
    } else if (arg === "--no-build") {
      options.noBuild = true;
    } else if (arg === "--open") {
      options.open = true;
    } else if (arg === "--perf-telemetry") {
      options.perfTelemetry = true;
    } else if (arg === "--keep-logs") {
      options.keepLogs = true;
    } else if (arg === "--mode") {
      options.mode = parseModeValue(nextValue(argv, index, arg), arg, MODES, "desktop, web or both");
      index += 1;
    } else if (arg === "--server-port") {
      options.serverPort = parsePort(nextValue(argv, index, arg), arg);
      index += 1;
    } else if (arg === "--web-port") {
      options.webPort = parsePort(nextValue(argv, index, arg), arg);
      index += 1;
    } else if (arg === "--web-dir") {
      options.webDir = nextValue(argv, index, arg);
      index += 1;
    } else if (arg === "--log-dir") {
      options.logDir = nextValue(argv, index, arg);
      index += 1;
    } else if (arg === "--log-level") {
      options.logLevel = parseModeValue(
        nextValue(argv, index, arg),
        arg,
        LOG_LEVELS,
        "error, warn, info, debug or trace",
      );
      index += 1;
    } else if (arg === "--log-mode") {
      options.logMode = parseModeValue(
        nextValue(argv, index, arg),
        arg,
        LOG_MODES,
        "overwrite, append or multi",
      );
      index += 1;
    } else if (arg === "--terminal-log-mode") {
      options.terminalLogMode = parseModeValue(
        nextValue(argv, index, arg),
        arg,
        LOG_MODES,
        "overwrite, append or multi",
      );
      index += 1;
    } else if (arg === "--debug-log-mode") {
      options.debugLogMode = parseModeValue(
        nextValue(argv, index, arg),
        arg,
        LOG_MODES,
        "overwrite, append or multi",
      );
      index += 1;
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return options;
}

/** Arguments for this run's isolated `adl-server` process. */
export function buildServerArgs({ options, dataDir }) {
  const args = ["--port", String(options.serverPort), "--data-dir", dataDir];
  if (options.logLevel) args.push("--log-level", options.logLevel);
  if (options.logMode) args.push("--log-mode", options.logMode);
  if (options.terminalLogMode) args.push("--terminal-log-mode", options.terminalLogMode);
  if (options.debugLogMode) args.push("--debug-log-mode", options.debugLogMode);
  if (options.perfTelemetry) args.push("--perf-telemetry");
  return args;
}

/** Resolve the effective log dir (explicit flag wins over the run temp dir). */
export function resolveLogDir({ runDir, logDir, cwd = process.cwd() }) {
  return logDir ? path.resolve(cwd, logDir) : path.join(runDir, "logs");
}

/** Build an isolated child env for one worktree run. */
export function buildDevEnv({ adloRoot, baseEnv = process.env, dataDir, logDir, serverUrl = null }) {
  const instance = resolveInstance({ repoRoot: adloRoot, env: baseEnv });
  const env = {
    ...baseEnv,
    ADL_STORAGE_LOCATOR_PATH: path.join(dataDir, "storage-locator.json"),
    ADL_LOG_DIR: logDir,
  };
  if (instance.suffix) {
    env.ADL_INSTANCE_ID = instance.suffix;
  }
  if (serverUrl) {
    env.ADL_SERVER_URL = serverUrl;
  }
  return { env, instance };
}

/** Cargo target dir for this worktree (honours CARGO_TARGET_DIR if set). */
export function cargoTargetDir(adloRoot, env = process.env) {
  const configured = env.CARGO_TARGET_DIR?.trim();
  return configured ? path.resolve(adloRoot, configured) : path.join(adloRoot, "target");
}

/** Parse the `wasm-bindgen` crate version from Cargo.lock. */
export function expectedWasmBindgenVersion(lockText) {
  const lines = lockText.split(/\r?\n/);
  for (let index = 0; index < lines.length; index += 1) {
    if (lines[index].trim() !== 'name = "wasm-bindgen"') continue;
    for (let cursor = index + 1; cursor < lines.length; cursor += 1) {
      const trimmed = lines[cursor].trim();
      if (trimmed.startsWith("version = ")) {
        const match = /^version = "([^"]+)"$/.exec(trimmed);
        if (match) return match[1];
      }
      if (trimmed.startsWith("[[package]]")) break;
    }
  }
  return null;
}

function findWasmBindgen(expectedVersion) {
  const candidates = [];
  if (process.env.WASM_BINDGEN_BIN) candidates.push(process.env.WASM_BINDGEN_BIN);
  candidates.push(path.join(os.homedir(), ".cargo", "bin", `wasm-bindgen${EXE_SUFFIX}`));
  candidates.push(`wasm-bindgen${EXE_SUFFIX}`);
  for (const candidate of candidates) {
    const probe = spawnSync(candidate, ["--version"], { encoding: "utf8" });
    if (probe.status !== 0) continue;
    const versionLine = (probe.stdout ?? "").trim();
    if (expectedVersion && versionLine !== `wasm-bindgen ${expectedVersion}`) {
      throw new Error(
        `wasm-bindgen CLI version mismatch (${versionLine || "unknown"}); install wasm-bindgen-cli ${expectedVersion}: ` +
          `cargo install wasm-bindgen-cli --version ${expectedVersion} --locked`,
      );
    }
    return candidate;
  }
  throw new Error(
    `wasm-bindgen CLI not found${expectedVersion ? ` (need ${expectedVersion})` : ""}; install it with: ` +
      `cargo install wasm-bindgen-cli --version ${expectedVersion ?? "<Cargo.lock version>"} --locked`,
  );
}

function previewHtml() {
  return `<!doctype html>
<html lang="zh-CN">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>Adlo preview</title>
    <style>
      html, body { margin: 0; width: 100%; height: 100%; background: #111; color: #eee; overflow: hidden; }
      #adl-preview-error { box-sizing: border-box; padding: 24px; font: 14px/1.5 ui-monospace, monospace; white-space: pre-wrap; }
    </style>
  </head>
  <body>
    <pre id="adl-preview-error" hidden></pre>
    <script type="module">
      import init from "./app.js";
      init().catch((error) => {
        const box = document.getElementById("adl-preview-error");
        box.hidden = false;
        box.textContent = String(error && error.stack ? error.stack : error);
        console.error(error);
      });
    </script>
  </body>
</html>
`;
}

function appendLog(filePath, chunk) {
  try {
    fs.appendFileSync(filePath, chunk);
  } catch {
    // logging must not break the dev run
  }
}

function runCommand({ command, args, cwd, env, logPath }) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, {
      cwd,
      env,
      stdio: ["ignore", "pipe", "pipe"],
      windowsHide: true,
    });
    child.stdout.on("data", (chunk) => {
      process.stdout.write(chunk);
      appendLog(logPath, chunk);
    });
    child.stderr.on("data", (chunk) => {
      process.stderr.write(chunk);
      appendLog(logPath, chunk);
    });
    child.once("error", reject);
    child.once("exit", (code, signal) => {
      if (code === 0) {
        resolve();
      } else {
        reject(new Error(`${command} ${args.join(" ")} failed (${code ?? signal})`));
      }
    });
  });
}

/** Copy Rune's optional wasm assets (full Inter faces, highlights, math) beside app.js. */
export function copyRuneWebAssets({ metadata, outDir }) {
  const packages = Array.isArray(metadata?.packages) ? metadata.packages : [];
  const byName = new Map(packages.map((pkg) => [pkg.name, pkg]));
  const copied = [];
  const faces = ["Inter-Regular.ttf", "Inter-Medium.ttf", "Inter-SemiBold.ttf"];
  for (const name of [
    "rune-text-fonts",
    "rune-ui-text-fonts",
    "rune-text",
    "rune-ui-text",
    "rune",
  ]) {
    const pkg = byName.get(name);
    if (!pkg?.manifest_path) continue;
    const webDir = path.join(path.dirname(pkg.manifest_path), "assets", "web");
    if (!faces.every((face) => fs.existsSync(path.join(webDir, face)))) continue;
    for (const face of faces) {
      fs.copyFileSync(path.join(webDir, face), path.join(outDir, face));
      copied.push(face);
    }
    break;
  }
  const highlights = byName.get("rune-highlights");
  if (highlights?.manifest_path) {
    const source = path.join(path.dirname(highlights.manifest_path), "vendor", "highlights.wasm");
    if (fs.existsSync(source)) {
      fs.copyFileSync(source, path.join(outDir, "highlights.wasm"));
      copied.push("highlights.wasm");
    }
  }
  const kit = byName.get("rune-kit-core");
  if (kit?.manifest_path) {
    const mathDir = path.join(path.dirname(kit.manifest_path), "assets", "math");
    for (const asset of ["ratex-math.wasm.deflate", "katex-fonts.pack.deflate"]) {
      const source = path.join(mathDir, asset);
      if (!fs.existsSync(source)) continue;
      fs.mkdirSync(path.join(outDir, "math"), { recursive: true });
      fs.copyFileSync(source, path.join(outDir, "math", asset));
      copied.push(`math/${asset}`);
    }
  }
  return copied;
}

function cargoMetadata(adloRoot, env, cargo, logPath) {
  const baseArgs = ["metadata", "--format-version", "1", "--filter-platform", "wasm32-unknown-unknown"];
  let result = spawnSync(cargo, [...baseArgs, "--offline"], {
    cwd: adloRoot,
    env,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.status !== 0) {
    result = spawnSync(cargo, baseArgs, {
      cwd: adloRoot,
      env,
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    });
  }
  if (result.status !== 0) {
    appendLog(logPath, result.stderr ?? "");
    throw new Error("cargo metadata failed while locating Rune web assets");
  }
  return JSON.parse(result.stdout);
}

async function buildRuneWebBundle({ adloRoot, targetDir, outDir, env, logPath }) {
  const lockText = fs.readFileSync(path.join(adloRoot, "Cargo.lock"), "utf8");
  const expectedVersion = expectedWasmBindgenVersion(lockText);
  const rustup = spawnSync("rustup", ["target", "list", "--installed"], { encoding: "utf8" });
  if (rustup.status === 0 && !rustup.stdout.split(/\s+/).includes("wasm32-unknown-unknown")) {
    throw new Error("missing wasm32 target; run: rustup target add wasm32-unknown-unknown");
  }
  const cargo = process.platform === "win32" ? "cargo.exe" : "cargo";
  console.log("[rune-dev] building adlo-rune wasm32 (cargo build --lib --target wasm32-unknown-unknown)...");
  await runCommand({
    command: cargo,
    args: ["build", "-p", "adlo-rune", "--lib", "--target", "wasm32-unknown-unknown"],
    cwd: adloRoot,
    env,
    logPath,
  });
  const wasmPath = path.join(
    targetDir,
    "wasm32-unknown-unknown",
    "debug",
    "adlo_rune.wasm",
  );
  if (!fs.existsSync(wasmPath)) {
    throw new Error(`wasm artifact not found: ${wasmPath}`);
  }
  const wasmBindgen = findWasmBindgen(expectedVersion);
  fs.rmSync(outDir, { recursive: true, force: true });
  fs.mkdirSync(outDir, { recursive: true });
  await runCommand({
    command: wasmBindgen,
    args: ["--target", "web", "--out-dir", outDir, "--out-name", "app", "--no-typescript", wasmPath],
    cwd: adloRoot,
    env,
    logPath,
  });
  if (!fs.existsSync(path.join(outDir, "app.js")) || !fs.existsSync(path.join(outDir, "app_bg.wasm"))) {
    throw new Error(`wasm-bindgen did not produce app.js/app_bg.wasm in ${outDir}`);
  }
  const metadata = cargoMetadata(adloRoot, env, cargo, logPath);
  const assets = copyRuneWebAssets({ metadata, outDir });
  fs.writeFileSync(path.join(outDir, "index.html"), previewHtml(), "utf8");
  return { outDir, wasmPath, wasmBindgenVersion: expectedVersion, assets };
}

function openBrowser(url) {
  try {
    if (process.platform === "win32") {
      spawn("cmd", ["/c", "start", "", url], { detached: true, stdio: "ignore" }).unref();
    } else if (process.platform === "darwin") {
      spawn("open", [url], { detached: true, stdio: "ignore" }).unref();
    } else {
      spawn("xdg-open", [url], { detached: true, stdio: "ignore" }).unref();
    }
  } catch {
    // opening a browser is best-effort; the URL is printed separately
  }
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[rune-dev] ${error.message}\n${usage()}`);
    process.exit(2);
  }
  if (options.help) {
    console.log(usage());
    return;
  }

  const baseEnv = { ...process.env };
  const initialInstance = resolveInstance({ repoRoot: ADLO_ROOT, env: baseEnv });
  const label = initialInstance.suffix ?? "main";
  const runDir = fs.mkdtempSync(path.join(os.tmpdir(), `adl-rune-dev-${label}-${options.mode}-`));
  const logDir = resolveLogDir({ runDir, logDir: options.logDir });
  fs.mkdirSync(logDir, { recursive: true });
  const devLogPath = path.join(logDir, "dev.log");
  const buildLogPath = path.join(logDir, "build.log");
  const logLine = (line) => {
    const text = line.endsWith("\n") ? line : `${line}\n`;
    process.stdout.write(text);
    appendLog(devLogPath, text);
  };
  const { env: childEnv, instance } = buildDevEnv({
    adloRoot: ADLO_ROOT,
    baseEnv,
    dataDir: runDir,
    logDir,
  });
  const targetDir = cargoTargetDir(ADLO_ROOT, process.env);
  const cargo = process.platform === "win32" ? "cargo.exe" : "cargo";
  const serverExe = path.join(targetDir, "debug", `adl-server${EXE_SUFFIX}`);
  const appExe = path.join(targetDir, "debug", `adlo-rune${EXE_SUFFIX}`);

  let server = null;
  let app = null;
  let preview = null;
  let shuttingDown = null;
  let onServerExit = null;

  const shutdown = () => {
    if (shuttingDown) return shuttingDown;
    shuttingDown = (async () => {
      try {
        if (app && app.exitCode === null) app.kill();
      } catch {
        // already gone
      }
      try {
        if (preview) await preview.close();
      } catch {
        // already closed
      }
      try {
        if (server && server.exitCode === null) server.kill();
      } catch {
        // already gone
      }
      if (options.keepLogs) {
        process.stdout.write(`[rune-dev] kept=${runDir}\n`);
      } else {
        try {
          fs.rmSync(runDir, { recursive: true, force: true });
        } catch {
          // ignore cleanup failure
        }
      }
    })();
    return shuttingDown;
  };

  const stop = () => {
    void shutdown().then(() => process.exit(0));
  };
  process.on("SIGINT", stop);
  process.on("SIGTERM", stop);

  const startServer = () =>
    new Promise((resolve, reject) => {
      const serverLogPath = path.join(logDir, "adl-server.log");
      fs.writeFileSync(serverLogPath, "", "utf8");
      const child = spawn(serverExe, buildServerArgs({ options, dataDir: runDir }), {
        cwd: ADLO_ROOT,
        env: childEnv,
        stdio: ["ignore", "pipe", "pipe"],
        windowsHide: true,
      });
      server = child;
      let pending = "";
      let started = false;
      const timer = setTimeout(() => {
        if (!started) {
          clearTimeout(timer);
          reject(new Error(`timed out waiting for adl-server; see ${serverLogPath}`));
        }
      }, 180_000);
      child.stdout.on("data", (chunk) => {
        process.stdout.write(chunk);
        appendLog(serverLogPath, chunk);
        pending += chunk;
        const match = /^AD_SERVER_PORT=(\d+)$/m.exec(pending);
        if (match && !started) {
          started = true;
          clearTimeout(timer);
          resolve({ child, url: `http://127.0.0.1:${match[1]}` });
        }
      });
      child.stderr.on("data", (chunk) => {
        process.stderr.write(chunk);
        appendLog(serverLogPath, chunk);
      });
      child.once("error", (error) => {
        if (!started) {
          clearTimeout(timer);
          reject(error);
        }
      });
      child.once("exit", (code) => {
        if (!started) {
          clearTimeout(timer);
          reject(new Error(`adl-server exited before ready (code=${code ?? 0}); see ${serverLogPath}`));
          return;
        }
        if (onServerExit) onServerExit(code);
      });
    });

  const run = async () => {
    try {
      if (!options.noBuild) {
        fs.writeFileSync(buildLogPath, "", "utf8");
        console.log("[rune-dev] building adl-server (cargo build -p adl-server)...");
        await runCommand({
          command: cargo,
          args: ["build", "-p", "adl-server"],
          cwd: ADLO_ROOT,
          env: childEnv,
          logPath: buildLogPath,
        });
        if (options.mode === "desktop" || options.mode === "both") {
          console.log("[rune-dev] building adlo-rune (cargo build -p adlo-rune --bin adlo-rune)...");
          await runCommand({
            command: cargo,
            args: ["build", "-p", "adlo-rune", "--bin", "adlo-rune"],
            cwd: ADLO_ROOT,
            env: childEnv,
            logPath: buildLogPath,
          });
        }
      }
      if (!fs.existsSync(serverExe)) {
        throw new Error(`adl-server binary not found: ${serverExe} (run without --no-build)`);
      }
      if (
        (options.mode === "desktop" || options.mode === "both") &&
        !fs.existsSync(appExe)
      ) {
        throw new Error(`adlo-rune binary not found: ${appExe} (run without --no-build)`);
      }

      let webOutDir = null;
      if (options.mode === "web" || options.mode === "both") {
        if (options.webDir) {
          webOutDir = path.resolve(process.cwd(), options.webDir);
          if (!fs.existsSync(path.join(webOutDir, "index.html"))) {
            throw new Error(`--web-dir must contain index.html: ${webOutDir}`);
          }
        } else {
          webOutDir = path.join(runDir, "web");
          await buildRuneWebBundle({
            adloRoot: ADLO_ROOT,
            targetDir,
            outDir: webOutDir,
            env: childEnv,
            logPath: buildLogPath,
          });
        }
      }

      const { url: serverUrl } = await startServer();
      logLine(`[rune-dev] mode=${options.mode}`);
      logLine(`[rune-dev] instance=${instance.identifier}`);
      logLine(`[rune-dev] data=${runDir}`);
      logLine(`[rune-dev] logs=${logDir}`);
      logLine(`[rune-dev] server=${serverUrl}`);

      if (options.mode === "web" || options.mode === "both") {
        const previewLogPath = path.join(logDir, "web-preview.log");
        fs.writeFileSync(previewLogPath, "", "utf8");
        preview = await startPreviewServer({
          outDir: webOutDir,
          serverUrl,
          instanceId: instance.suffix,
          host: "127.0.0.1",
          port: options.webPort,
          log: (chunk) => {
            process.stdout.write(chunk);
            appendLog(previewLogPath, chunk);
          },
        });
        logLine(`[rune-dev] web=${preview.url}`);
        if (options.open) {
          openBrowser(preview.url);
        }
      }

      if (options.mode === "desktop" || options.mode === "both") {
        const appLogPath = path.join(logDir, "adlo-rune.log");
        fs.writeFileSync(appLogPath, "", "utf8");
        const appEnv = { ...childEnv, ADL_SERVER_URL: serverUrl };
        app = spawn(appExe, [], {
          cwd: ADLO_ROOT,
          env: appEnv,
          stdio: ["ignore", "pipe", "pipe"],
          windowsHide: false,
        });
        app.stdout.on("data", (chunk) => {
          process.stdout.write(chunk);
          appendLog(appLogPath, chunk);
        });
        app.stderr.on("data", (chunk) => {
          process.stderr.write(chunk);
          appendLog(appLogPath, chunk);
        });
        app.once("error", (error) => {
          console.error(`[rune-dev] failed to start ${appExe}: ${error.message}`);
          void shutdown().then(() => process.exit(1));
        });
        app.once("exit", (code) => {
          void shutdown().then(() => process.exit(code ?? 0));
        });
      }

      onServerExit = (code) => {
        if (shuttingDown) return;
        console.error(`[rune-dev] adl-server exited (code=${code ?? 0}); stopping dev session`);
        void shutdown().then(() => process.exit(code ?? 1));
      };

      if (options.mode === "web" && preview) {
        preview.server.once("error", () => {
          if (shuttingDown) return;
          console.error("[rune-dev] web preview server failed");
          void shutdown().then(() => process.exit(1));
        });
      }
    } catch (error) {
      console.error(`[rune-dev] ${error instanceof Error ? error.message : String(error)}`);
      if (fs.existsSync(logDir)) {
        console.error(`[rune-dev] logs=${logDir}`);
      }
      await shutdown();
      process.exit(1);
    }
  };

  void run();
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();

if (isMain) {
  main();
}
