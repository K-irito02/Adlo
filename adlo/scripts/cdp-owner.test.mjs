import test from "node:test";
import assert from "node:assert/strict";
import {
  evaluateCdpOwnership,
  foreignCdpMessage,
  ownCdpContext,
  portFromUrl,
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

test("evaluateCdpOwnership accepts own pages, explicit ports and unknown non-dev pages", () => {
  assert.equal(
    evaluateCdpOwnership({ pageUrl: "http://127.0.0.1:5174/", ownOwner: "slot-1" }).ok,
    true,
  );
  assert.equal(
    evaluateCdpOwnership({ pageUrl: "http://127.0.0.1:5173/", ownOwner: "(main)" }).ok,
    true,
  );
  // 自定义端口的工作树由同工作树显式 dev 端口兜底匹配。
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
  // Custom ADL_INSTANCE_ID: explicit cdpPort identifies own window even when its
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

test("ownCdpContext derives instance suffix and honors explicit env cdp port", () => {
  const root = "E:/tmp/adl-cdp-own-example";
  const own = ownCdpContext(root, { env: { ADL_INSTANCE_ID: "terminal-wsl-demo" } });
  assert.equal(own.owner, "(unknown)");
  assert.equal(own.label, "terminal-wsl-demo");
  assert.equal(own.suffix, "terminal-wsl-demo");
  assert.equal(own.devPort, null);
  assert.equal(own.cdpPort, null);
  const fromEnv = ownCdpContext(root, {
    env: { ADL_INSTANCE_ID: "slot-1", ADL_WEBVIEW_DEBUG_PORT: "9340" },
  });
  assert.equal(fromEnv.owner, "slot-1");
  assert.equal(fromEnv.cdpPort, 9340);
});

test("portFromUrl reads the port and rejects non-urls", () => {
  assert.equal(portFromUrl("http://127.0.0.1:5174/"), 5174);
  assert.equal(portFromUrl("https://example.com:8443/x"), 8443);
  assert.equal(portFromUrl("not a url"), null);
  assert.equal(portFromUrl(null), null);
});
