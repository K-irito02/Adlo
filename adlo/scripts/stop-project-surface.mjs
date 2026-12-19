/**
 * Stop this worktree's dev surface (`pnpm run dev:stop`).
 *
 * Only processes whose executable path is exactly `<adlo>/target/debug/adlo(.exe)`
 * or `<adlo>/target/debug/adl-server(.exe)` are targeted, plus the launcher pid
 * recorded in `.adl-instance/dev-instance.json`. Other worktrees and an
 * installed release build are left untouched.
 */
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import {
  clearInstanceMarker,
  devExecutables,
  instanceMarkerPath,
  readInstanceMarker,
  readInstanceMarkerState,
  shouldClearMarker,
  stopDevInstances,
  waitForDevUnlock,
  waitForPortClosed,
} from "./dev-instance.mjs";
import { resolveInstance } from "./instance-id.mjs";
import { stopPrototypeInstance } from "./prototype-instance.mjs";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

const { app, server } = devExecutables(repoRoot);
console.log(`[dev:stop] worktree: ${repoRoot}`);
console.log(`[dev:stop] targets: ${app}, ${server}`);

const markerPath = instanceMarkerPath(repoRoot);
const beforeState = readInstanceMarkerState(markerPath);
const before = beforeState.marker;
if (beforeState.status === "corrupt") {
  console.warn(`[dev:stop] 警告：标记文件无法解析，可能无法定位浏览器模式 launcher：${markerPath}`);
}

stopDevInstances(repoRoot);
const stillLocked = await waitForDevUnlock(repoRoot);
if (stillLocked.length > 0) {
  console.error("[dev:stop] 仍有进程占用构建产物：");
  for (const file of stillLocked) {
    console.error(`  - ${file}`);
  }
  console.error("[dev:stop] 可能由管理员权限实例占用；请手动关闭后重试。");
  process.exit(1);
}

const after = readInstanceMarker(markerPath);
if (after && !shouldClearMarker(before, after)) {
  console.warn("[dev:stop] 检测到新的 dev 实例已登记；保留 marker，不停止新实例。");
  process.exit(0);
}

if (before?.port) {
  const closed = await waitForPortClosed(Number(before.port));
  if (!closed) {
    console.error(
      `[dev:stop] 端口 ${before.port} 仍在监听；launcher/Vite 可能未停止，保留 marker。`,
    );
    process.exit(1);
  }
}

// taskkill /F 不给 launcher 执行退出清理的机会；确认端口已关闭后再收口标记。
const finalMarker = readInstanceMarker(markerPath);
if (shouldClearMarker(before, finalMarker)) {
  clearInstanceMarker(markerPath);
} else {
  console.warn("[dev:stop] marker 已被新实例替换；保留新实例登记。");
}

const instance = resolveInstance({ repoRoot });
const prototype = await stopPrototypeInstance(repoRoot, { stateDir: instance.stateDir });
if (prototype.status === "stopped") {
  console.log(`[dev:stop] prototype stopped (pid=${prototype.pid}, port=${prototype.port})`);
} else if (prototype.status === "stale") {
  console.log(`[dev:stop] prototype stale marker cleared (port=${prototype.port})`);
} else if (prototype.status === "corrupt") {
  console.error(`[dev:stop] prototype marker unreadable or invalid: ${prototype.markerPath}`);
  process.exit(1);
} else if (prototype.status === "mismatch") {
  console.error(
    `[dev:stop] prototype not stopped: port ${prototype.port} responded with a different token; marker kept.`,
  );
  process.exit(1);
} else if (prototype.status === "still-listening") {
  console.error(
    `[dev:stop] prototype port ${prototype.port} still listening after stopping pid=${prototype.pid}; marker kept.`,
  );
  process.exit(1);
}
console.log("[dev:stop] stopped (or nothing was running)");
