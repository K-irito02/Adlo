import test from "node:test";
import assert from "node:assert/strict";
import {
  CDP_PORT_BASE,
  pickOwnershipUrl,
  portFromUrl,
  probeCdp,
  worktreeFromDevPort,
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
