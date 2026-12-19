/**
 * Prototype static-server lifecycle helpers (shared by serve-prototype.mjs,
 * stop-prototype.mjs, dev-status.mjs and stop-project-surface.mjs).
 *
 * Each worktree gets its own marker in `<adlo>/.adl-instance/prototype-server.json`
 * (or the per-instance state dir) and its own derived port (dev-port.mjs), so
 * parallel worktrees no longer fight over a single fixed 5200 listener. The
 * server exposes its per-run token on PROTOTYPE_TOKEN_PATH; status/stop verify
 * the token before treating a listener as ours.
 */
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import { INSTANCE_STATE_DIRNAME } from "./instance-id.mjs";
import {
  clearInstanceMarker,
  readInstanceMarkerState,
  waitForPortClosed,
} from "./dev-instance.mjs";

/** HTTP path exposed by serve-prototype.mjs with the per-run instance token. */
export const PROTOTYPE_TOKEN_PATH = "/__adl_prototype_instance__";

/** Marker file path for this worktree's prototype static server. */
export function prototypeMarkerPath(repoRoot, stateDir = null) {
  return path.join(
    stateDir ?? path.join(path.resolve(repoRoot), INSTANCE_STATE_DIRNAME),
    "prototype-server.json",
  );
}

/** Only clear a marker that still describes the same server instance. */
export function shouldClearPrototypeMarker(before, after) {
  if (!after) {
    return true;
  }
  if (!before) {
    return false;
  }
  return Number(before.pid) === Number(after.pid) && Number(before.port) === Number(after.port);
}

/** Read the per-run token from a listening prototype server; null when absent/unrelated. */
export async function readPrototypeToken(port, fetchImpl = fetch) {
  try {
    const response = await fetchImpl(`http://127.0.0.1:${port}${PROTOTYPE_TOKEN_PATH}`, {
      signal: AbortSignal.timeout(1000),
    });
    if (!response?.ok) {
      return null;
    }
    const text = String(await response.text()).trim();
    return text || null;
  } catch {
    return null;
  }
}

function killPid(pid) {
  if (!Number.isInteger(pid) || pid <= 0) {
    return;
  }
  if (process.platform === "win32") {
    spawnSync("taskkill", ["/PID", String(pid), "/T", "/F"], {
      stdio: "ignore",
      windowsHide: true,
    });
    return;
  }
  try {
    process.kill(pid, "SIGTERM");
  } catch {
    // process already exited
  }
}

/**
 * Stop this worktree's prototype server and clear its marker.
 *
 * Statuses: `missing` (nothing registered), `stale` (port already closed, marker
 * removed), `stopped`, or error statuses `corrupt` / `mismatch` (the listener on
 * the marked port has a different token) / `still-listening`.
 */
export async function stopPrototypeInstance(
  repoRoot,
  {
    stateDir = null,
    fetchImpl = fetch,
    waitClosed = waitForPortClosed,
    killProcess = killPid,
  } = {},
) {
  const markerPath = prototypeMarkerPath(repoRoot, stateDir);
  const state = readInstanceMarkerState(markerPath);
  if (state.status === "missing") {
    return { status: "missing", markerPath };
  }
  if (state.status === "corrupt") {
    return { status: "corrupt", markerPath };
  }
  const before = state.marker;
  const port = Number(before?.port);
  const pid = Number(before?.pid);
  if (!Number.isInteger(port) || port <= 0 || !Number.isInteger(pid) || pid <= 0) {
    return { status: "corrupt", markerPath };
  }
  const token = await readPrototypeToken(port, fetchImpl);
  if (token !== null && before.token && token !== before.token) {
    return { status: "mismatch", port, pid, markerPath };
  }
  if (token === null) {
    // Port closed (or the server died without cleanup): clear only our stale marker.
    const current = readInstanceMarkerState(markerPath).marker;
    if (shouldClearPrototypeMarker(before, current)) {
      clearInstanceMarker(markerPath);
    }
    return { status: "stale", port, pid, markerPath };
  }
  killProcess(pid);
  const closed = await waitClosed(port);
  if (!closed) {
    return { status: "still-listening", port, pid, markerPath };
  }
  const finalMarker = readInstanceMarkerState(markerPath).marker;
  if (shouldClearPrototypeMarker(before, finalMarker)) {
    clearInstanceMarker(markerPath);
  }
  return { status: "stopped", port, pid, markerPath };
}
