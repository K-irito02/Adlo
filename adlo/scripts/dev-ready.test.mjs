import test from "node:test";
import assert from "node:assert/strict";
import {
  evaluatePreviewReadiness,
  evaluateTauriReadiness,
  parseDevWaitArgs,
  waitForDevReady,
} from "./dev-ready.mjs";

test("parses dev:wait options and rejects invalid values", () => {
  assert.deepEqual(parseDevWaitArgs(["--mode", "preview", "--timeout", "120000"]), {
    mode: "preview",
    timeoutMs: 120000,
    intervalMs: 500,
    help: false,
  });
  assert.deepEqual(parseDevWaitArgs(["--mode=tauri", "--interval=250"]), {
    mode: "tauri",
    timeoutMs: 300_000,
    intervalMs: 250,
    help: false,
  });
  assert.throws(() => parseDevWaitArgs(["--mode", "browser"]), /preview or tauri/);
  assert.throws(() => parseDevWaitArgs(["--timeout", "0"]), /positive integer/);
  assert.throws(() => parseDevWaitArgs(["--nope"]), /unknown argument/);
});

test("preview readiness requires marker, listening port, ad-server URL and health", () => {
  const marker = { mode: "preview", port: 5173, serverUrl: "http://127.0.0.1:51838" };
  assert.equal(evaluatePreviewReadiness({ marker, portOpen: true, healthOk: true }).ready, true);
  assert.match(
    evaluatePreviewReadiness({ marker, portOpen: false, healthOk: false }).reason,
    /not listening/,
  );
  assert.match(
    evaluatePreviewReadiness({
      marker: { mode: "preview", port: 5173, serverUrl: null },
      portOpen: true,
      healthOk: false,
    }).reason,
    /mock fallback/,
  );
  assert.match(
    evaluatePreviewReadiness({ marker, portOpen: true, healthOk: false }).reason,
    /\/health is not ok/,
  );
  assert.equal(evaluatePreviewReadiness({ marker: null }).ready, false);
});

test("tauri readiness requires own CDP page matching the frontend port", () => {
  const marker = { mode: "tauri", port: 5173, serverUrl: null };
  const ready = evaluateTauriReadiness({
    marker,
    portOpen: true,
    cdpRows: [{ port: 9333, owner: "(main)", sampleUrl: "http://127.0.0.1:5173/" }],
  });
  assert.equal(ready.ready, true);
  assert.equal(ready.cdpPort, 9333);
  assert.equal(ready.cdpOwner, "(main)");
  const custom = evaluateTauriReadiness({
    marker: {
      mode: "tauri",
      port: 5173,
      serverUrl: null,
      cdpPort: 9334,
      instanceSuffix: "terminal-wsl-demo",
    },
    portOpen: true,
    cdpRows: [{ port: 9334, owner: "(main)", sampleUrl: "http://127.0.0.1:5173/" }],
  });
  assert.equal(custom.ready, true);
  assert.equal(custom.cdpPort, 9334);
  assert.equal(custom.cdpOwner, "terminal-wsl-demo");

  // CDP port open but belongs to another worktree / not loaded yet: still not ready.
  const foreign = evaluateTauriReadiness({
    marker,
    portOpen: true,
    cdpRows: [{ port: 9334, owner: "slot-1", sampleUrl: "http://127.0.0.1:5174/" }],
  });
  assert.equal(foreign.ready, false);
  assert.match(foreign.reason, /CDP page/);

  const compiling = evaluateTauriReadiness({ marker, portOpen: true, cdpRows: [] });
  assert.equal(compiling.ready, false);
});

test("waitForDevReady polls until ready and times out with the last reason", async () => {
  let calls = 0;
  let clock = 0;
  const ready = await waitForDevReady({
    timeoutMs: 1000,
    intervalMs: 300,
    now: () => clock,
    sleep: async (ms) => {
      clock += ms;
    },
    probe: async () => {
      calls += 1;
      return calls < 3
        ? { ready: false, reason: "desktop still compiling" }
        : { ready: true, mode: "tauri", url: "http://127.0.0.1:5173", health: "n/a" };
    },
  });
  assert.equal(ready.ready, true);
  assert.equal(calls, 3);

  await assert.rejects(
    waitForDevReady({
      timeoutMs: 600,
      intervalMs: 300,
      now: () => clock,
      sleep: async (ms) => {
        clock += ms;
      },
      probe: async () => ({ ready: false, reason: "marker missing" }),
    }),
    /timed out after 600ms waiting for dev readiness: marker missing/,
  );
});
