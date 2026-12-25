import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import {
  CDP_PORT_BASE,
  evaluateCdpOwnership,
  evaluateCdpRowOwnership,
  foreignCdpMessage,
  ownCdpContext,
  pickOwnershipUrl,
  portFromUrl,
  probeCdp,
  worktreeFromDevPort,
  worktreeOwnerForSuffix,
} from "./cdp-owner.mjs";

// ── 归属反推 ────────────────────────────────────────────────────────────
//
// 这些函数解决的是：CDP 端口彼此不隔离，探到的窗口可能属于别的工作树。
// 2026-12-06 实测把 slot-2 的「插件清单为空」当成自己的 bug 排查了 20+ 次调用。
// 归属靠 dev 前端端口反推（5173+N 是稳定派生规则）。

test("dev port 5173 maps to the main worktree", () => {
  assert.equal(worktreeFromDevPort(5173), "(main)");
});

test("slot worktrees map from 5173+N", () => {
  assert.equal(worktreeFromDevPort(5174), "slot-1");
  assert.equal(worktreeFromDevPort(5175), "slot-2");
  assert.equal(worktreeFromDevPort(5185), "slot-12");
});

test("ports outside the derivation range are not attributed", () => {
  assert.equal(worktreeFromDevPort(5172), null, "低于基准不猜");
  assert.equal(worktreeFromDevPort(9000), null, "超出范围不猜");
  assert.equal(worktreeFromDevPort(Number.NaN), null);
});

test("worktreeOwnerForSuffix labels main and slot worktrees without guessing others", () => {
  assert.equal(worktreeOwnerForSuffix(null), "(main)");
  assert.equal(worktreeOwnerForSuffix("slot-1"), "slot-1");
  assert.equal(worktreeOwnerForSuffix("slot-12"), "slot-12");
  assert.equal(worktreeOwnerForSuffix("custom-tenant"), "(unknown)");
});

test("evaluateCdpOwnership refuses a known foreign worktree page unless allowed", () => {
  const foreign = evaluateCdpOwnership({
    pageUrl: "http://127.0.0.1:5173/",
    ownOwner: "slot-1",
  });
  assert.equal(foreign.foreign, true);
  assert.equal(foreign.ok, false);
  assert.equal(foreign.owner, "(main)");
  assert.match(
    foreignCdpMessage({ port: 9333, pageUrl: "http://127.0.0.1:5173/", verdict: foreign }),
    /belongs to \(main\).*slot-1.*--allow-foreign/,
  );

  const allowed = evaluateCdpOwnership({
    pageUrl: "http://127.0.0.1:5173/",
    ownOwner: "slot-1",
    allowForeign: true,
  });
  assert.equal(allowed.foreign, true);
  assert.equal(allowed.ok, true);
});

test("evaluateCdpOwnership accepts own pages, marker ports and unknown non-dev pages", () => {
  assert.equal(
    evaluateCdpOwnership({ pageUrl: "http://127.0.0.1:5174/", ownOwner: "slot-1" }).ok,
    true,
  );
  assert.equal(
    evaluateCdpOwnership({ pageUrl: "http://127.0.0.1:5173/", ownOwner: "(main)" }).ok,
    true,
  );
  // 自定义端口的工作树由同工作树 launcher marker 端口兜底匹配。
  assert.equal(
    evaluateCdpOwnership({
      pageUrl: "http://127.0.0.1:5199/",
      ownOwner: "(unknown)",
      ownDevPort: 5199,
    }).ok,
    true,
  );
  // 非 dev 页面（owner unknown）不按工作树归属拦截，保持通用探针可用。
  assert.equal(
    evaluateCdpOwnership({ pageUrl: "https://example.com/", ownOwner: "slot-1" }).ok,
    true,
  );
  // Custom ADL_INSTANCE_ID: marker cdpPort identifies own window even when its
  // page still looks like the main worktree's 5173 dev port.
  const custom = evaluateCdpOwnership({
    pageUrl: "http://127.0.0.1:5173/",
    cdpPort: 9334,
    ownOwner: "(unknown)",
    ownDevPort: 5173,
    ownCdpPort: 9334,
  });
  assert.equal(custom.matchesCdpPort, true);
  assert.equal(custom.foreign, false);
  assert.equal(custom.ok, true);
  const customWrongPort = evaluateCdpOwnership({
    pageUrl: "http://127.0.0.1:5173/",
    cdpPort: 9334,
    ownOwner: "slot-1",
    ownDevPort: 5175,
    ownCdpPort: 9335,
  });
  assert.equal(customWrongPort.foreign, true);
});

test("ownCdpContext reads marker cdpPort, instanceSuffix and dev port", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-cdp-own-"));
  try {
    const markerDir = path.join(root, ".adl-instance");
    fs.mkdirSync(markerDir, { recursive: true });
    fs.writeFileSync(
      path.join(markerDir, "dev-instance.json"),
      JSON.stringify({
        mode: "tauri",
        port: 5175,
        cdpPort: 9334,
        instanceSuffix: "terminal-wsl-demo",
        launcherPid: 123,
      }),
      "utf8",
    );
    const own = ownCdpContext(root, { env: {} });
    assert.equal(own.owner, "(unknown)");
    assert.equal(own.label, "terminal-wsl-demo");
    assert.equal(own.devPort, 5175);
    assert.equal(own.cdpPort, 9334);
    // Explicit env is honored only when the marker did not record one.
    fs.writeFileSync(
      path.join(markerDir, "dev-instance.json"),
      JSON.stringify({ mode: "tauri", port: 5175, launcherPid: 123 }),
      "utf8",
    );
    const fromEnv = ownCdpContext(root, { env: { ADL_WEBVIEW_DEBUG_PORT: "9340" } });
    assert.equal(fromEnv.cdpPort, 9340);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("evaluateCdpRowOwnership labels marker-owned custom instances", () => {
  const row = { port: 9334, owner: "(main)", sampleUrl: "http://127.0.0.1:5173/" };
  assert.deepEqual(
    evaluateCdpRowOwnership(row, {
      ownCdpPort: 9334,
      ownDevPort: 5173,
      ownLabel: "terminal-wsl-demo",
    }),
    {
      owned: true,
      owner: "terminal-wsl-demo",
      matchesCdpPort: true,
      matchesDevPort: true,
      pageDevPort: 5173,
    },
  );
  assert.deepEqual(
    evaluateCdpRowOwnership(row, {
      ownCdpPort: 9335,
      ownDevPort: 5175,
      ownLabel: "slot-2",
    }),
    {
      owned: false,
      owner: "(main)",
      matchesCdpPort: false,
      matchesDevPort: false,
      pageDevPort: 5173,
    },
  );
});

test("portFromUrl reads the port and rejects non-urls", () => {
  assert.equal(portFromUrl("http://127.0.0.1:5174/"), 5174);
  assert.equal(portFromUrl("https://example.com:8443/x"), 8443);
  assert.equal(portFromUrl("not a url"), null);
  assert.equal(portFromUrl(null), null);
});

// ── 该拿哪个 target 判归属 ──────────────────────────────────────────────

test("prefers a dev frontend page over other http pages", () => {
  // 浏览器标签页通常是用户访问的站点；dev 前端页面才携带工作树信息。
  const targets = [
    { type: "page", url: "https://github.com/" },
    { type: "page", url: "http://127.0.0.1:5174/" },
  ];
  assert.equal(pickOwnershipUrl(targets), "http://127.0.0.1:5174/");
});

test("falls back to any http page when no dev page exists", () => {
  const targets = [{ type: "page", url: "https://github.com/" }];
  assert.equal(pickOwnershipUrl(targets), "https://github.com/");
});

test("ignores internal pages that carry no ownership information", () => {
  // chrome-extension / devtools 是 WebView2 内部页面，反推不出工作树。
  const targets = [
    { type: "webview", url: "chrome-extension://abc/edge_pdf/index.html" },
    { type: "page", url: "https://example.com/x" },
  ];
  assert.equal(pickOwnershipUrl(targets), "https://example.com/x");
});

test("returns null when nothing is usable", () => {
  assert.equal(pickOwnershipUrl([]), null);
  assert.equal(pickOwnershipUrl(null), null);
  assert.equal(pickOwnershipUrl([{ type: "page", url: "devtools://devtools/x" }]), null);
});

// ── 端口探测 ────────────────────────────────────────────────────────────

test("probeCdp returns null for a closed port instead of throwing", async () => {
  // 用一个几乎不可能有监听的高位端口：探测必须安静失败（dev:status 会扫 10 个端口）。
  const result = await probeCdp(1, { timeoutMs: 150 });
  assert.equal(result, null);
});

test("CDP base port matches the dev-port derivation base", async () => {
  // 与 dev-port.mjs 的 preferredCdpPort 共用同一个基准，避免两处漂移。
  const { preferredCdpPort } = await import("./dev-port.mjs");
  assert.equal(preferredCdpPort(""), CDP_PORT_BASE);
  assert.equal(preferredCdpPort("slot-1"), CDP_PORT_BASE + 1);
  assert.equal(preferredCdpPort("slot-2"), CDP_PORT_BASE + 2);
});
