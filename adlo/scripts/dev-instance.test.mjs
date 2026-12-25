import assert from "node:assert/strict";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import {
  clearInstanceMarker,
  describeDevServer,
  instanceMarkerPath,
  readInstanceMarker,
  readInstanceMarkerState,
  shouldClearMarker,
  waitForPortClosed,
  writeInstanceMarker,
} from "./dev-instance.mjs";

test("instanceMarkerPath defaults to the worktree state dir and honors an explicit stateDir", () => {
  const root = path.resolve("E:/tmp/adl-instance-example");
  assert.equal(instanceMarkerPath(root), path.join(root, ".adl-instance", "dev-instance.json"));
  assert.equal(
    instanceMarkerPath(root, path.join(root, "custom-state")),
    path.join(root, "custom-state", "dev-instance.json"),
  );
});

test("write/read/clear marker round trip", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-instance-marker-"));
  const marker = instanceMarkerPath(root);
  try {
    writeInstanceMarker(marker, {
      mode: "browser",
      port: 5174,
      launcherPid: 1234,
    });
    assert.deepEqual(readInstanceMarker(marker), {
      mode: "browser",
      port: 5174,
      launcherPid: 1234,
    });
    assert.equal(readInstanceMarkerState(marker).status, "ok");
    clearInstanceMarker(marker);
    assert.equal(readInstanceMarker(marker), null);
    assert.equal(readInstanceMarkerState(marker).status, "missing");
    assert.equal(fs.existsSync(marker), false);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("readInstanceMarkerState reports corrupt JSON instead of pretending it is missing", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-instance-corrupt-"));
  const marker = instanceMarkerPath(root);
  try {
    fs.mkdirSync(path.dirname(marker), { recursive: true });
    fs.writeFileSync(marker, '{"schema":1,', "utf8");
    assert.deepEqual(readInstanceMarkerState(marker), { status: "corrupt", marker: null });
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("describeDevServer distinguishes browser, tauri and both", () => {
  assert.deepEqual(describeDevServer({ port: 5174, mode: "browser" }, 5174), {
    owns: true,
    server: "(mock fallback)",
    warnMockFallback: true,
  });
  assert.deepEqual(describeDevServer({ port: 5174, mode: "tauri" }, 5174), {
    owns: true,
    server: "(embedded in app)",
    warnMockFallback: false,
  });
  assert.deepEqual(describeDevServer({ port: 5174, mode: "both" }, 5174), {
    owns: true,
    server: "(embedded in app; browser tab mock fallback)",
    warnMockFallback: true,
  });
  assert.deepEqual(describeDevServer({ port: 5174, mode: "tauri" }, 5175), {
    owns: false,
    server: "(unknown)",
    warnMockFallback: false,
  });
});

test("shouldClearMarker only clears the same instance registration", () => {
  const owner = { port: 5174, launcherPid: 1234 };
  assert.equal(shouldClearMarker(owner, null), true);
  assert.equal(shouldClearMarker(null, null), true);
  assert.equal(shouldClearMarker(null, owner), false);
  assert.equal(shouldClearMarker(owner, { ...owner }), true);
  assert.equal(shouldClearMarker(owner, { ...owner, launcherPid: 5678 }), false);
  assert.equal(shouldClearMarker(owner, { ...owner, port: 5175 }), false);
});

test("waitForPortClosed detects a live listener and a closed port", async () => {
  const server = net.createServer();
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address();
  try {
    assert.equal(await waitForPortClosed(port, 200), false);
    await new Promise((resolve) => server.close(resolve));
    assert.equal(await waitForPortClosed(port, 1000), true);
  } finally {
    if (server.listening) {
      await new Promise((resolve) => server.close(resolve));
    }
  }
});

test("dev scripts wire ownership and status helpers", () => {
  const source = (file) => fs.readFileSync(new URL(`./${file}`, import.meta.url), "utf8");
  const runProject = source("run-project-surface.mjs");
  const status = source("dev-status.mjs");
  const stop = source("stop-project-surface.mjs");
  const devPreview = fs.readFileSync(
    new URL("../frontend/dev/ad-server-launch.mjs", import.meta.url),
    "utf8",
  );
  assert.match(status, /describeDevServer\(marker, port\)/);
  assert.match(status, /row\.warnMockFallback/);
  assert.match(status, /markerState\.status === "corrupt"/);
  assert.match(runProject, /writeInstanceMarker\(instanceMarker, markerOwner\)/);
  assert.match(runProject, /vite\.once\("exit"/);
  assert.match(runProject, /shouldClearMarker\(markerOwner, currentMarker\)/);
  assert.match(stop, /waitForPortClosed\(Number\(before\.port\)\)/);
  assert.match(stop, /shouldClearMarker\(before, finalMarker\)/);
  assert.match(devPreview, /shouldClearMarker\(currentMarker\.owner, readInstanceMarker\(path\)\)/);
  // dev:preview --ephemeral 不占用 target/debug sidecar，也不污染持久 dev 数据。
  assert.match(devPreview, /parseDevPreviewArgs\(process\.argv\.slice\(2\)\)/);
  assert.match(devPreview, /createEphemeralRuntime\(repoRoot\)/);
  assert.match(devPreview, /ephemeral preview runtime:/);
  // dev:tauri 在构建前识别被 dev:preview 锁住的 debug sidecar，给出可操作提示。
  assert.match(runProject, /isExeLocked\(serverDevExePath\)/);
  assert.match(runProject, /dev:preview -- --ephemeral/);
  assert.match(runProject, /devStopHint\(\)/);
  // 自定义实例的显式 CDP 端口必须透传并写入 marker，dev:status 据此归属。
  assert.match(runProject, /explicitCdpPort\(process\.env\)/);
  assert.match(runProject, /appEnv\.ADL_WEBVIEW_DEBUG_PORT = cdpPort/);
  assert.match(runProject, /cdpPort: cdpPort/);
  assert.match(runProject, /instanceSuffix: instance\.suffix/);
  assert.match(status, /ownCdpContext\(adloRoot\)/);
  assert.match(status, /evaluateCdpRowOwnership\(row, ownershipOptions\)/);
  assert.match(status, /marker 的 cdpPort\/port\/instanceSuffix/);
});
