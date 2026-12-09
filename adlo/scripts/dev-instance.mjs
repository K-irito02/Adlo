/**
 * Dev-instance helpers shared by dev and worktree tooling (importers name
 * themselves at their call sites).
 *
 * The desktop app and its adl-server child live under `<adlo>/target/debug/`.
 * A running instance keeps both images open, which makes sidecar staging and
 * `cargo check -p adlo` fail with `PermissionDenied`. Detection is path-scoped so
 * another worktree's instance (or an installed release build) is never touched.
 */
import fs from "node:fs";
import net from "node:net";
import path from "node:path";
import { spawn, spawnSync } from "node:child_process";
import { INSTANCE_STATE_DIRNAME } from "./instance-id.mjs";

export function devExecutables(repoRoot) {
  const base = path.join(path.resolve(repoRoot), "target", "debug");
  return {
    app: path.join(base, process.platform === "win32" ? "adlo.exe" : "adlo"),
    server: path.join(base, process.platform === "win32" ? "adl-server.exe" : "adl-server"),
  };
}

/** Path of the launcher marker consumed by `dev:status` / `dev:stop`. */
export function instanceMarkerPath(repoRoot, stateDir = null) {
  return path.join(
    stateDir ?? path.join(path.resolve(repoRoot), INSTANCE_STATE_DIRNAME),
    "dev-instance.json",
  );
}

export function readInstanceMarker(markerPath) {
  return readInstanceMarkerState(markerPath).marker;
}

/** Distinguish a missing marker from an unreadable/corrupt one for diagnostics. */
export function readInstanceMarkerState(markerPath) {
  let text;
  try {
    text = fs.readFileSync(markerPath, "utf8");
  } catch (error) {
    return { status: error?.code === "ENOENT" ? "missing" : "corrupt", marker: null };
  }
  try {
    return { status: "ok", marker: JSON.parse(text) };
  } catch {
    return { status: "corrupt", marker: null };
  }
}

export function writeInstanceMarker(markerPath, data) {
  fs.mkdirSync(path.dirname(markerPath), { recursive: true });
  const temp = `${markerPath}.${process.pid}.${Date.now()}.tmp`;
  try {
    fs.writeFileSync(temp, `${JSON.stringify(data, null, 2)}\n`, "utf8");
    fs.renameSync(temp, markerPath);
  } finally {
    try {
      fs.rmSync(temp, { force: true });
    } catch {
      // rename already removed the temp file.
    }
  }
}

export function clearInstanceMarker(markerPath) {
  try {
    fs.rmSync(markerPath, { force: true });
  } catch {
    // 标记只是诊断线索；清理失败不影响退出。
  }
}

/** `dev:status` 的 managed/server 判定；抽成纯函数便于测试。 */
export function describeDevServer(marker, port) {
  const owns = marker !== null && Number(marker.port) === port;
  if (!owns) {
    return { owns: false, server: "(unknown)", warnMockFallback: false };
  }
  if (marker.serverUrl) {
    return { owns: true, server: marker.serverUrl, warnMockFallback: false };
  }
  if (marker.mode === "tauri") {
    return { owns: true, server: "(embedded in app)", warnMockFallback: false };
  }
  if (marker.mode === "both") {
    // 桌面壳有内嵌 server，但 launcher 的浏览器页没有 VITE_ADL_SERVER_URL。
    return {
      owns: true,
      server: "(embedded in app; browser tab mock fallback)",
      warnMockFallback: true,
    };
  }
  return { owns: true, server: "(mock fallback)", warnMockFallback: true };
}

/** 只有 marker 仍属于本次实例时才允许清理，避免删掉并发新实例的登记。 */
export function shouldClearMarker(before, after) {
  if (!after) {
    return true;
  }
  if (!before) {
    return false;
  }
  return (
    Number(before.port) === Number(after.port) &&
    Number(before.launcherPid) === Number(after.launcherPid)
  );
}

/** True when the file exists and cannot be opened for writing (typically a running image). */
export function isExeLocked(file) {
  try {
    const fd = fs.openSync(file, "r+");
    fs.closeSync(fd);
    return false;
  } catch (error) {
    return !(error && error.code === "ENOENT");
  }
}

/** Paths among this worktree's dev images that are currently locked by a running process. */
export function findLockedDevExecutables(repoRoot) {
  const { app, server } = devExecutables(repoRoot);
  return [app, server].filter((file) => isExeLocked(file));
}

function killLauncher(markerPath) {
  const marker = readInstanceMarker(markerPath);
  if (!marker) {
    return;
  }
  const pid = Number(marker?.launcherPid);
  if (!Number.isInteger(pid) || pid <= 0) {
    return;
  }
  if (process.platform === "win32") {
    spawnSync("taskkill", ["/PID", String(pid), "/T", "/F"], { stdio: "ignore" });
  } else {
    try {
      process.kill(pid, "SIGTERM");
    } catch {
      // already gone
    }
  }
}

export function stopDevInstances(repoRoot) {
  const root = path.resolve(repoRoot);
  const { app, server } = devExecutables(root);
  const marker = instanceMarkerPath(root);
  killLauncher(marker);

  if (process.platform === "win32") {
    const quoted = [app, server].map((file) => file.replace(/'/g, "''"));
    const script =
      `$targets = @('${quoted[0]}', '${quoted[1]}'); ` +
      `Get-Process -ErrorAction SilentlyContinue | Where-Object { $targets -contains $_.Path } | ` +
      `Stop-Process -Force -ErrorAction SilentlyContinue`;
    spawnSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", script], {
      stdio: "ignore",
    });
  } else {
    const ps = spawnSync("ps", ["-eo", "pid=,command="], { encoding: "utf8" });
    for (const line of (ps.stdout ?? "").split(/\r?\n/)) {
      if (!line.includes(app) && !line.includes(server)) {
        continue;
      }
      const pid = Number(line.trim().split(/\s+/, 1)[0]);
      if (Number.isInteger(pid) && pid > 0) {
        try {
          process.kill(pid, "SIGTERM");
        } catch {
          // already gone
        }
      }
    }
  }

  return { app, server };
}

/** Wait until the dev images are no longer locked. Resolves to the files still locked. */
export function waitForDevUnlock(repoRoot, timeoutMs = 2500) {
  const deadline = Date.now() + timeoutMs;
  return new Promise((resolve) => {
    const probe = () => {
      const locked = findLockedDevExecutables(repoRoot);
      if (locked.length === 0 || Date.now() >= deadline) {
        resolve(locked);
        return;
      }
      setTimeout(probe, 50);
    };
    probe();
  });
}

/** Wait until the dev frontend port is closed; returns false if it is still listening. */
export function waitForPortClosed(port, timeoutMs = 3000) {
  const target = Number(port);
  if (!Number.isInteger(target) || target <= 0) {
    return Promise.resolve(true);
  }
  const deadline = Date.now() + timeoutMs;
  const probe = () =>
    new Promise((resolve) => {
      const socket = net.createConnection({ host: "127.0.0.1", port: target });
      socket.setTimeout(300);
      const finish = (open) => {
        socket.destroy();
        resolve(open);
      };
      socket.once("connect", () => finish(true));
      socket.once("timeout", () => finish(false));
      socket.once("error", () => finish(false));
    });
  const loop = async () => {
    while (Date.now() < deadline) {
      if (!(await probe())) {
        return true;
      }
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    return false;
  };
  return loop();
}

/** A one-line hint for fail-fast messages. */
export function devStopHint() {
  return "先运行 `pnpm run dev:stop`（在 adlo/ 下）后再重试";
}
