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
 * - `dev:status` 用它打印每个 CDP 端口的归属；
 * - 启动器用它选端口（见 `dev-port.mjs` 的 `preferredCdpPort`）。
 */

import { instanceMarkerPath, readInstanceMarker } from "./dev-instance.mjs";
import { resolveInstance } from "./instance-id.mjs";

/** CDP 端口基准与扫描宽度（主工作树 9333，slot-N 顺延）。 */
export const CDP_PORT_BASE = 9333;
export const CDP_PORT_SPAN = 10;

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
 * 归属按 launcher marker 优先（`instanceSuffix` / `port` / `cdpPort`）：自定义
 * `ADL_INSTANCE_ID` 实例的目录名无法反推，且显式 `ADL_WEBVIEW_DEBUG_PORT` 不等于
 * 目录派生端口；marker 记录 instanceSuffix/port/cdpPort，作为识别本实例的本地证据。
 * 没有 marker 时回退到目录派生（主工作树 / `slot-N`）或当前环境显式端口。
 */
export function ownCdpContext(adloRoot, { env = process.env } = {}) {
  const instance = resolveInstance({ repoRoot: adloRoot, env });
  const marker = readInstanceMarker(instanceMarkerPath(adloRoot, instance.stateDir));
  const markerSuffix =
    typeof marker?.instanceSuffix === "string" && marker.instanceSuffix.trim()
      ? marker.instanceSuffix.trim()
      : null;
  const suffix = markerSuffix ?? instance.suffix;
  const owner = worktreeOwnerForSuffix(suffix);
  const label = owner === "(unknown)" && suffix ? suffix : owner;
  const devPort = marker ? positivePort(marker.port) : null;
  const markerCdpPort = marker ? positivePort(marker.cdpPort) : null;
  const envCdpPort = positivePort(env?.ADL_WEBVIEW_DEBUG_PORT);
  return {
    owner,
    label,
    suffix,
    devPort,
    cdpPort: markerCdpPort ?? envCdpPort,
  };
}

/**
 * 判定一个 CDP 页面是否属于当前工作树。已知属于别的工作树的页面视为 foreign
 * （`--allow-foreign` 可显式放行）；非 dev 页面（owner unknown）不拦，保持通用探针能力。
 * `cdpPort` 与 `ownCdpPort` 命中时直接视为本实例（显式端口或 marker 记录），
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

/** Display ownership for `dev:status` rows (marker-labeled custom instances included). */
export function evaluateCdpRowOwnership(
  row,
  { ownCdpPort = null, ownDevPort = null, ownLabel = "(unknown)" } = {},
) {
  const pageDevPort = portFromUrl(row?.sampleUrl);
  const matchesCdpPort =
    ownCdpPort !== null && positivePort(ownCdpPort) === positivePort(row?.port);
  const matchesDevPort = ownDevPort !== null && pageDevPort === ownDevPort;
  const owned = matchesCdpPort || matchesDevPort;
  return {
    owned,
    owner: owned ? ownLabel : (row?.owner ?? "(unknown)"),
    matchesCdpPort,
    matchesDevPort,
    pageDevPort,
  };
}

export function foreignCdpMessage({ port, pageUrl, verdict }) {
  return (
    `[cdp] refused: CDP port ${port} belongs to ${verdict.owner} (${pageUrl}), ` +
    `but current worktree is ${verdict.ownOwner}. Use this worktree's own CDP port ` +
    `(pnpm run dev:status) or pass --allow-foreign to override.`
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

/**
 * 从 CDP 的 `/json/list` 响应里挑出「可判断归属」的 URL。
 *
 * 优先级：dev 前端页面（`http://127.0.0.1:517x/`）> 任意 http(s) 页面。
 * 前者能直接反推工作树，后者只能说明这是*某个*浏览器标签页。
 * 忽略 `chrome-extension://`、`devtools://` 等内部页面——它们不携带归属信息。
 */
export function pickOwnershipUrl(targets) {
  if (!Array.isArray(targets)) {
    return null;
  }
  const pages = targets.filter((t) => t && typeof t.url === "string" && /^https?:\/\//.test(t.url));
  const devPage = pages.find((t) => /^http:\/\/127\.0\.0\.1:517\d\//.test(t.url));
  const chosen = devPage ?? pages[0];
  return chosen ? chosen.url : null;
}

/** 从 URL 里取端口（`http://127.0.0.1:5174/` → 5174）；取不到返回 `null`。 */
export function portFromUrl(url) {
  if (typeof url !== "string") {
    return null;
  }
  const match = /:(\d{2,5})(?:\/|$)/.exec(url);
  return match ? Number.parseInt(match[1], 10) : null;
}

/**
 * 查询一个 CDP 端口的归属。
 *
 * 返回 `{ port, owner, sampleUrl }`：
 * - `owner` 是工作树目录名（`(main)` / `slot-N`），能从 dev 前端端口反推时给出；
 *   否则是 `"(unknown)"`（例如只开了浏览器标签页、没有 dev 页面）。
 * - 端口无人监听时返回 `null`，让调用方跳过。
 *
 * 超时 400ms：探测不能拖慢 `dev:status`。
 */
export async function probeCdp(port, { host = "127.0.0.1", timeoutMs = 400 } = {}) {
  let targets;
  try {
    const response = await fetch(`http://${host}:${port}/json/list`, {
      signal: AbortSignal.timeout(timeoutMs),
    });
    if (!response.ok) {
      return null;
    }
    targets = await response.json();
  } catch {
    return null;
  }

  const sampleUrl = pickOwnershipUrl(targets);
  const devPort = sampleUrl ? portFromUrl(sampleUrl) : null;
  const owner = devPort === null ? "(unknown)" : (worktreeFromDevPort(devPort) ?? "(unknown)");
  return { port, owner, sampleUrl: sampleUrl ?? "(no page)" };
}

/** 扫描一段 CDP 端口，返回所有有响应的（按端口升序）。 */
export async function scanCdpPorts({
  base = CDP_PORT_BASE,
  span = CDP_PORT_SPAN,
  host = "127.0.0.1",
} = {}) {
  const ports = Array.from({ length: span }, (_, index) => base + index);
  const probes = await Promise.all(ports.map((port) => probeCdp(port, { host })));
  return probes.filter(Boolean).sort((a, b) => a.port - b.port);
}
