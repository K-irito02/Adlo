#!/usr/bin/env node
/**
 * 等待本工作树的 dev 界面真正就绪（前端监听 + 后端/桌面 CDP），再交给 ui-probe。
 *
 * 用法（仓库根）：
 *   pnpm --dir adlo run dev:wait -- --mode preview [--timeout 300000]
 *   pnpm --dir adlo run dev:wait -- --mode tauri   [--timeout 300000]
 *
 * 判据：
 * - preview：本工作树 marker 为 preview，Vite 端口监听，且注入的 ad-server `/health` 为 2xx；
 * - tauri：本工作树 marker 为 tauri/both，Vite 端口监听，且本机某个 CDP 端口的 `/json/list`
 *   页面 URL 指向本工作树的前端端口（`[adl-run] cdp=` 在桌面编译前就会打印，不能单凭它连 CDP）。
 */
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import {
  evaluateCdpRowOwnership,
  portFromUrl,
  scanCdpPorts,
  worktreeOwnerForSuffix,
} from "./cdp-owner.mjs";
import { isPortOpen as probePortOpen } from "./dev-probe.mjs";
import { instanceMarkerPath, readInstanceMarkerState } from "./dev-instance.mjs";
import { resolveInstance } from "./instance-id.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ADLO_ROOT = path.resolve(HERE, "..");
const HOST = "127.0.0.1";
export const DEFAULT_WAIT_TIMEOUT_MS = 300_000;
export const DEFAULT_WAIT_INTERVAL_MS = 500;

export function parseDevWaitArgs(argv) {
  const args = argv.filter((arg) => arg !== "--");
  const options = {
    mode: null,
    timeoutMs: DEFAULT_WAIT_TIMEOUT_MS,
    intervalMs: DEFAULT_WAIT_INTERVAL_MS,
    help: false,
  };
  for (let i = 0; i < args.length; i += 1) {
    const arg = args[i];
    if (arg === "--help" || arg === "-h") {
      options.help = true;
    } else if (arg === "--mode" || arg.startsWith("--mode=")) {
      const value = arg === "--mode" ? args[(i += 1)] : arg.slice("--mode=".length);
      if (!["preview", "tauri"].includes(value)) {
        throw new Error(`--mode must be preview or tauri (got ${value ?? "missing"})`);
      }
      options.mode = value;
    } else if (arg === "--timeout" || arg.startsWith("--timeout=")) {
      const raw = arg === "--timeout" ? args[(i += 1)] : arg.slice("--timeout=".length);
      const value = Number.parseInt(raw ?? "", 10);
      if (!Number.isInteger(value) || value <= 0) {
        throw new Error(`--timeout must be a positive integer in ms (got ${raw ?? "missing"})`);
      }
      options.timeoutMs = value;
    } else if (arg === "--interval" || arg.startsWith("--interval=")) {
      const raw = arg === "--interval" ? args[(i += 1)] : arg.slice("--interval=".length);
      const value = Number.parseInt(raw ?? "", 10);
      if (!Number.isInteger(value) || value <= 0) {
        throw new Error(`--interval must be a positive integer in ms (got ${raw ?? "missing"})`);
      }
      options.intervalMs = value;
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return options;
}

export function evaluatePreviewReadiness({ marker, portOpen, healthOk }) {
  if (!marker) {
    return {
      ready: false,
      reason: "dev-instance marker missing (is the preview launcher running?)",
    };
  }
  if (marker.mode !== "preview") {
    return { ready: false, reason: `marker mode is ${marker.mode}, expected preview` };
  }
  if (!marker.port) {
    return { ready: false, reason: "marker has no frontend port" };
  }
  const url = `http://${HOST}:${marker.port}`;
  if (!portOpen) {
    return { ready: false, reason: `frontend port ${marker.port} is not listening yet` };
  }
  if (!marker.serverUrl) {
    return {
      ready: false,
      reason:
        "preview is running with mock fallback (no ad-server injected); check the launcher log",
    };
  }
  if (!healthOk) {
    return { ready: false, reason: `ad-server ${marker.serverUrl} /health is not ok yet` };
  }
  return {
    ready: true,
    mode: "preview",
    url,
    serverUrl: marker.serverUrl,
    health: "ok",
    cdpPort: null,
    cdpOwner: null,
    reason: null,
  };
}

export function evaluateTauriReadiness({ marker, portOpen, cdpRows }) {
  if (!marker) {
    return { ready: false, reason: "dev-instance marker missing (is the tauri launcher running?)" };
  }
  if (marker.mode !== "tauri" && marker.mode !== "both") {
    return { ready: false, reason: `marker mode is ${marker.mode}, expected tauri or both` };
  }
  if (!marker.port) {
    return { ready: false, reason: "marker has no frontend port" };
  }
  const url = `http://${HOST}:${marker.port}`;
  if (!portOpen) {
    return { ready: false, reason: `frontend port ${marker.port} is not listening yet` };
  }
  const row = (cdpRows ?? []).find(
    (candidate) => portFromUrl(candidate.sampleUrl) === Number(marker.port),
  );
  if (!row) {
    return {
      ready: false,
      reason: `own CDP page for ${url} is not ready yet (desktop still compiling or window not loaded)`,
    };
  }
  const suffix =
    typeof marker.instanceSuffix === "string" && marker.instanceSuffix.trim()
      ? marker.instanceSuffix.trim()
      : null;
  const owner = worktreeOwnerForSuffix(suffix);
  const ownLabel = owner === "(unknown)" && suffix ? suffix : owner;
  const ownership = evaluateCdpRowOwnership(row, {
    ownCdpPort:
      Number.isInteger(Number(marker.cdpPort)) && Number(marker.cdpPort) > 0
        ? Number(marker.cdpPort)
        : null,
    ownDevPort: Number(marker.port),
    ownLabel,
  });
  return {
    ready: true,
    mode: marker.mode,
    url,
    serverUrl: null,
    health: "n/a",
    cdpPort: row.port,
    cdpOwner: ownership.owner,
    reason: null,
  };
}

function isPortOpen(port) {
  return probePortOpen(HOST, port, { timeoutMs: 400 });
}

async function probeHealth(serverUrl) {
  try {
    const response = await fetch(`${serverUrl}/health`, { signal: AbortSignal.timeout(1000) });
    return response.ok;
  } catch {
    return false;
  }
}

async function probeDevReady({ adloRoot, expectedMode }) {
  const instance = resolveInstance({ repoRoot: adloRoot });
  const markerPath = instanceMarkerPath(adloRoot, instance.stateDir);
  const markerState = readInstanceMarkerState(markerPath);
  const marker = markerState.status === "ok" ? markerState.marker : null;
  const mode = expectedMode ?? (marker?.mode === "both" ? "tauri" : marker?.mode);
  if (!marker) {
    const reason =
      markerState.status === "corrupt"
        ? `dev-instance marker is unreadable: ${markerPath}`
        : "dev-instance marker missing (launcher has not registered yet)";
    return { ready: false, mode: expectedMode, reason };
  }
  const portOpen = marker.port ? await isPortOpen(Number(marker.port)) : false;
  if (mode === "preview") {
    const healthOk = portOpen && marker.serverUrl ? await probeHealth(marker.serverUrl) : false;
    return evaluatePreviewReadiness({ marker, portOpen, healthOk });
  }
  if (mode === "tauri") {
    const cdpRows = await scanCdpPorts();
    return evaluateTauriReadiness({ marker, portOpen, cdpRows });
  }
  return { ready: false, mode: mode ?? null, reason: `unknown dev mode: ${mode ?? "(none)"}` };
}

export async function waitForDevReady({
  adloRoot = ADLO_ROOT,
  mode = null,
  timeoutMs = DEFAULT_WAIT_TIMEOUT_MS,
  intervalMs = DEFAULT_WAIT_INTERVAL_MS,
  probe = null,
  now = Date.now,
  sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
} = {}) {
  const startedAt = now();
  const probeState = probe ?? (() => probeDevReady({ adloRoot, expectedMode: mode }));
  let last = null;
  while (now() - startedAt < timeoutMs) {
    last = await probeState();
    if (last?.ready) {
      return last;
    }
    await sleep(intervalMs);
  }
  throw new Error(
    `timed out after ${timeoutMs}ms waiting for dev readiness${last?.reason ? `: ${last.reason}` : ""}`,
  );
}

function printHelp() {
  console.log(
    [
      "Usage: pnpm --dir adlo run dev:wait -- [options]",
      "",
      "Options:",
      `  --mode <preview|tauri>   expected dev mode (default: from dev-instance marker)`,
      `  --timeout <ms>           max wait (default: ${DEFAULT_WAIT_TIMEOUT_MS})`,
      `  --interval <ms>          poll interval (default: ${DEFAULT_WAIT_INTERVAL_MS})`,
      "  --help                   show this help",
    ].join("\n"),
  );
}

async function main() {
  const options = parseDevWaitArgs(process.argv.slice(2));
  if (options.help) {
    printHelp();
    return;
  }
  const state = await waitForDevReady({
    adloRoot: ADLO_ROOT,
    mode: options.mode,
    timeoutMs: options.timeoutMs,
    intervalMs: options.intervalMs,
  });
  const parts = [
    `[dev:wait] ready`,
    `mode=${state.mode}`,
    `url=${state.url}`,
    `health=${state.health}`,
  ];
  if (state.serverUrl) parts.push(`server=${state.serverUrl}`);
  if (state.cdpPort) parts.push(`cdp=${state.cdpPort}`, `owner=${state.cdpOwner}`);
  console.log(parts.join(" "));
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();
if (isMain) {
  main().catch((error) => {
    console.error(`[dev:wait] ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  });
}
