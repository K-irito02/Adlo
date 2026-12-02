import test from "node:test";
import assert from "node:assert/strict";

import { isReachable, PROBES } from "./net-probe.mjs";

/**
 * 2026-12-02 发版：`probe:net` 把 Gitee 的 404（`/api/v5/zen` 在 Gitee 不存在）当成断网，
 * 虚警了一次「长操作前先修网络」。本用例锁住的判据：拿到 HTTP 状态码即视为可达。
 */

test("any HTTP status counts as reachable", () => {
  for (const status of [200, 204, 301, 401, 403, 404, 500]) {
    assert.equal(isReachable(status), true, `HTTP ${status} means the host answered`);
  }
});

test("network-level failures are not reachable", () => {
  assert.equal(isReachable("ERR (timeout 8000ms)"), false);
  assert.equal(isReachable("ERR (fetch failed)"), false);
});

test("every probe targets an https endpoint", () => {
  for (const probe of PROBES) {
    assert.match(probe.url, /^https:\/\//, `${probe.name} must use https`);
  }
});

test("probes cover both the GitHub and Gitee API surfaces", () => {
  const names = PROBES.map((probe) => probe.name);
  assert.ok(names.includes("gitee api"), "gitee api probe is required");
  assert.ok(names.includes("github api"), "github api probe is required");
  const giteeApi = PROBES.find((probe) => probe.name === "gitee api");
  // Gitee 没有 GitHub 的 /zen：换成真实存在的 v5 仓库端点，401/200 都能证明可达。
  assert.match(giteeApi.url, /gitee\.com\/api\/v5\/repos\//);
});
