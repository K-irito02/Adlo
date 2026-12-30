/**
 * CDP（WebView2 调试端口）归属查询。
 *
 * # 为什么需要它
 *
 * `ADL_WEBVIEW_DEBUG_PORT` 决定桌面实例的 `--remote-debugging-port`。这个端口**彼此不隔离**：
 * 两个工作树同时设成 9333 时，后启动的那个静默拿不到端口，先启动的照常响应。
 * 于是 `curl 127.0.0.1:9333/json/list` 返回的是**另一个工作树**的窗口——而它的
 * 页面内容、插件清单、标签页状态都是别人的。
 *
 * 2026-12-06 实测踩过：把 slot-2 窗口的「插件清单为空 / 标签页不存在」当成自己的
 * bug 排查了 20+ 次工具调用。判断依据本可以一步拿到：CDP 的 `/json/list` 里有
 * `url`，而每个工作树的 dev 前端端口是稳定的（5173+N），一比对就知道是谁。
 *
 * # 用法
 *
 * - 工具脚本用它判断当前工作树的 CDP 端口归属。
 */

import { resolveInstance } from "./instance-id.mjs";

/** 当前工作树在 CDP 归属里的标签：主工作树 `(main)`，`slot-N` 保持原名；其它目录无法反推。 */
export function worktreeOwnerForSuffix(suffix) {
  if (!suffix) {
    return "(main)";
  }
  return /^slot-\d+$/.test(suffix) ? suffix : "(unknown)";
}

function positivePort(value) {
  const parsed = Number(value);
  return Number.isInteger(parsed) && parsed > 0 && parsed <= 65_535 ? parsed : null;
}

/**
 * 当前工作树的 CDP 归属上下文。
 *
 * 后缀按实例标识解析（`ADL_INSTANCE_ID` 覆盖或 `slot-N` 目录名派生），
 * CDP 端口取当前环境显式设置的 `ADL_WEBVIEW_DEBUG_PORT`。
 */
export function ownCdpContext(adloRoot, { env = process.env } = {}) {
  const instance = resolveInstance({ repoRoot: adloRoot, env });
  const suffix = instance.suffix;
  const owner = worktreeOwnerForSuffix(suffix);
  const label = owner === "(unknown)" && suffix ? suffix : owner;
  const envCdpPort = positivePort(env?.ADL_WEBVIEW_DEBUG_PORT);
  return {
    owner,
    label,
    suffix,
    devPort: null,
    cdpPort: envCdpPort,
  };
}

/**
 * 判定一个 CDP 页面是否属于当前工作树。已知属于别的工作树的页面视为 foreign
 * （`--allow-foreign` 可显式放行）；非 dev 页面（owner unknown）不拦，保持通用探针能力。
 * `cdpPort` 与 `ownCdpPort` 命中时直接视为本实例（显式端口），
 * 避免自定义实例页面端口仍落到 5173 等基准端口时被目录反推成 `(main)`。
 */
export function evaluateCdpOwnership({
  pageUrl,
  cdpPort = null,
  ownOwner,
  ownDevPort = null,
  ownCdpPort = null,
  allowForeign = false,
}) {
  const devPort = portFromUrl(pageUrl);
  const owner = devPort === null ? "(unknown)" : (worktreeFromDevPort(devPort) ?? "(unknown)");
  const matchesMarker = ownDevPort !== null && devPort === ownDevPort;
  const matchesCdpPort =
    ownCdpPort !== null &&
    cdpPort !== null &&
    positivePort(ownCdpPort) !== null &&
    positivePort(cdpPort) === positivePort(ownCdpPort);
  const foreign =
    !matchesCdpPort &&
    owner !== "(unknown)" &&
    owner !== ownOwner &&
    !matchesMarker &&
    ownOwner !== "(unknown)";
  return {
    ok: !foreign || allowForeign,
    foreign,
    owner,
    ownOwner,
    devPort,
    matchesCdpPort,
    matchesMarker,
    allowForeign,
  };
}

export function foreignCdpMessage({ port, pageUrl, verdict }) {
  return (
    `[cdp] refused: CDP port ${port} belongs to ${verdict.owner} (${pageUrl}), ` +
    `but current worktree is ${verdict.ownOwner}. Use this worktree's own CDP port ` +
    `(pass this worktree's own CDP port) or --allow-foreign to override.`
  );
}

/** 从 dev 前端 URL 的端口反推工作树目录名（`5173` → 主工作树，`5174` → `slot-1`）。 */
export function worktreeFromDevPort(devPort, devPortBase = 5173) {
  if (!Number.isInteger(devPort)) {
    return null;
  }
  if (devPort === devPortBase) {
    return "(main)";
  }
  const offset = devPort - devPortBase;
  if (offset >= 1 && offset <= 200) {
    return `slot-${offset}`;
  }
  return null;
}

/** 从 URL 里取端口（`http://127.0.0.1:5174/` → 5174）；取不到返回 `null`。 */
export function portFromUrl(url) {
  if (typeof url !== "string") {
    return null;
  }
  const match = /:(\d{2,5})(?:\/|$)/.exec(url);
  return match ? Number.parseInt(match[1], 10) : null;
}
