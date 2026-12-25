/**
 * 列出本机正在运行的各工作树 dev 前端实例（端口 / 实例令牌 / PID / 后端地址 / 后端健康）。
 *
 * 用途：排查「这个窗口连的是哪个工作树的前端、有没有真的连上 ad-server、是不是孤儿进程」。
 * - 实例令牌与 `[adl-run]` 启动行里的 `token=` 前缀一致；`/__adl_dev_instance__` 是启动器自证探针。
 * - 启动器会把本次运行写进 `<worktree>/adlo/.adl-instance/dev-instance.json`
 *   （字段见各启动器的 `writeInstanceMarker` 调用），dev:status 据此区分「本工作树启动器管理的实例」与孤儿。
 *
 * 用法：`pnpm run dev:status`
 */
import fs from "node:fs";
import path from "node:path";
import { evaluateCdpRowOwnership, ownCdpContext, scanCdpPorts } from "./cdp-owner.mjs";
import { DEV_PORT_BASE, PROTOTYPE_PORT_BASE, preferredCdpPort } from "./dev-port.mjs";
import { probeInstancePorts, readToken } from "./dev-probe.mjs";
import { resolveInstance } from "./instance-id.mjs";
import { instanceMarkerPath, readInstanceMarkerState, describeDevServer } from "./dev-instance.mjs";
import { prototypeMarkerPath, readPrototypeToken } from "./prototype-instance.mjs";

const HOST = "127.0.0.1";
const PORTS = Array.from({ length: 10 }, (_, index) => DEV_PORT_BASE + index);
const PROTOTYPE_PORTS = Array.from({ length: 10 }, (_, index) => PROTOTYPE_PORT_BASE + index);
const TOKEN_PATH = "/__adl_dev_instance__";

function markerPathFor(repoRoot) {
  const instance = resolveInstance({ repoRoot });
  return instanceMarkerPath(repoRoot, instance.stateDir);
}

async function probeHealth(serverUrl) {
  try {
    const response = await fetch(`${serverUrl}/health`, { signal: AbortSignal.timeout(800) });
    return response.ok ? "ok" : `http-${response.status}`;
  } catch {
    return "fail";
  }
}

const adloRoot = fs.existsSync(path.join(process.cwd(), "adlo", "package.json"))
  ? path.join(process.cwd(), "adlo")
  : process.cwd();
const markerFile = markerPathFor(adloRoot);
const markerState = readInstanceMarkerState(markerFile);
const marker = markerState.marker;
const worktreeRoot = fs.existsSync(path.join(process.cwd(), "adlo", "package.json"))
  ? process.cwd()
  : path.dirname(process.cwd());
/** 本工作树目录名（`slot-1` / 主工作树为 `(main)`），用于 CDP 归属比对。 */
const ownSuffix = path.basename(worktreeRoot);
const ownInstance = resolveInstance({ repoRoot: adloRoot });
const ownCdp = ownCdpContext(adloRoot);
const ownCdpPort = ownCdp.cdpPort ?? preferredCdpPort(ownInstance.suffix) ?? null;
const ownLabel = ownCdp.label;
const ownDevPort = ownCdp.devPort;

const prototypeMarkerFile = prototypeMarkerPath(adloRoot, ownInstance.stateDir);
const prototypeMarkerState = readInstanceMarkerState(prototypeMarkerFile);
const prototypeMarker = prototypeMarkerState.marker;

const {
  openDevPorts,
  openPrototypePorts,
  pids: listenerPids,
} = await probeInstancePorts(PORTS, PROTOTYPE_PORTS, { host: HOST });
const pidFor = (port) => listenerPids.get(Number(port)) ?? "—";

const rows = [];
for (const port of openDevPorts) {
  const token = await readToken(`http://${HOST}:${port}${TOKEN_PATH}`, { timeoutMs: 1000 });
  const described = describeDevServer(marker, port);
  const serverUrl = described.owns ? (marker.serverUrl ?? null) : null;
  rows.push({
    port,
    token: token ? `${token.slice(0, 8)}…` : "(no token)",
    pid: pidFor(port),
    server: described.server,
    health: serverUrl ? await probeHealth(serverUrl) : "n/a",
    managed: described.owns,
    warnMockFallback: described.warnMockFallback,
  });
}

if (markerState.status === "corrupt") {
  console.warn(`[dev:status] 警告：标记文件存在但无法解析（可能写到一半或损坏）：${markerFile}`);
}

if (rows.length === 0) {
  console.log(`[dev:status] no dev frontend listening on ${HOST}:${PORTS[0]}..${PORTS.at(-1)}`);
  if (marker && markerState.status !== "corrupt") {
    console.warn(
      `[dev:status] 警告：存在上一位启动器留下的标记（port=${marker.port}），但该端口已无监听——进程可能被外部杀掉，标记可删：${markerFile}`,
    );
  }
} else {
  console.log("[dev:status] host=%s", HOST);
  for (const row of rows) {
    console.log(
      `  port=${row.port} token=${row.token} pid=${row.pid} server=${row.server} health=${row.health}`,
    );
  }
  console.log("[dev:status] 对应启动行：[adl-run] … token=<同上 8 位>");
  console.log(
    `[dev:status] logs(本工作树): ${path.join(worktreeRoot, ".adl-logs")} (壳/浏览器) | ${path.join(worktreeRoot, "adlo", ".adl-logs")} (adl-server)`,
  );
  for (const row of rows) {
    if (!row.managed) {
      console.warn(
        `[dev:status] 警告：端口 ${row.port} 不是本工作树启动器登记的实例（可能是孤儿或别的工作树），` +
          "前端可能没有注入 VITE_ADL_SERVER_URL；重启前先结束该进程（按 pid 精确定位，勿按进程名误杀）。",
      );
    } else if (row.warnMockFallback) {
      const message =
        marker?.mode === "both"
          ? `端口 ${row.port} 的浏览器标签页走 preview/mock 回退（桌面窗口仍用内嵌 ad-server），浏览器页的 app 域调用会失败。`
          : `端口 ${row.port} 运行在 preview/mock 回退（无 ad-server），app 域调用会失败。`;
      console.warn(`[dev:status] 警告：${message}`);
    }
  }
}

// ── 原型静态服务（prototype:serve）──────────────────────────────────────
const prototypeRows = [];
for (const port of openPrototypePorts) {
  const token = await readPrototypeToken(port);
  if (!token) {
    continue;
  }
  const managed =
    Boolean(prototypeMarker) &&
    Number(prototypeMarker.port) === port &&
    prototypeMarker.token === token;
  prototypeRows.push({
    port,
    token: `${token.slice(0, 8)}…`,
    pid: pidFor(port),
    managed,
  });
}

if (prototypeMarkerState.status === "corrupt") {
  console.warn(
    `[dev:status] 警告：prototype 标记文件存在但无法解析（可能写到一半或损坏）：${prototypeMarkerFile}`,
  );
}
if (prototypeRows.length === 0) {
  console.log(
    `[dev:status] no prototype server listening on ${HOST}:${PROTOTYPE_PORTS[0]}..${PROTOTYPE_PORTS.at(-1)}`,
  );
  if (prototypeMarker && prototypeMarkerState.status === "ok") {
    console.warn(
      `[dev:status] 警告：存在上一位 prototype 启动器留下的标记（port=${prototypeMarker.port}），但该端口已无监听——可运行 \`pnpm run prototype:stop\` 清理：${prototypeMarkerFile}`,
    );
  }
} else {
  console.log("[dev:status] prototype static server:");
  for (const row of prototypeRows) {
    console.log(
      `  port=${row.port} token=${row.token} pid=${row.pid} owner=${row.managed ? "this worktree" : "other worktree or orphan"}`,
    );
    if (!row.managed) {
      console.warn(
        `[dev:status] 警告：端口 ${row.port} 不是本工作树登记的 prototype 服务（可能是其他工作树或孤儿）。` +
          "本工作树用 `pnpm run prototype:stop`；其它来源请按 pid 精确定位，勿按进程名误杀。",
      );
    }
  }
}

// ── CDP（WebView2 调试端口）归属 ─────────────────────────────────────────
//
// CDP 端口彼此不隔离：多个工作树用同一个 ADL_WEBVIEW_DEBUG_PORT 时，后启动的那个
// 静默拿不到端口，先启动的照常响应。于是探到的窗口可能属于**别的工作树**——
// 2026-12-06 实测把 slot-2 的「插件清单为空」当成自己的 bug 排查了很久。
// 这里按 /json/list 的 url 反推归属，让「我连的是谁」一步可查。
const cdpRows = await scanCdpPorts();
if (cdpRows.length === 0) {
  console.log(
    `[dev:status] 无 CDP 端口在监听（${9333}..${9333 + 9}）；桌面实例未开调试端口或未启动。`,
  );
} else {
  console.log("[dev:status] CDP（WebView2 调试端口）所有权：");
  const ownershipOptions = { ownCdpPort, ownDevPort, ownLabel };
  const cdpOwners = cdpRows.map((row) => ({
    row,
    ownership: evaluateCdpRowOwnership(row, ownershipOptions),
  }));
  for (const { row, ownership } of cdpOwners) {
    const flag = ownership.owned ? "  ← 本工作树" : "  ← 其它工作树";
    console.log(`  cdp=${row.port} owner=${ownership.owner}${flag}  page=${row.sampleUrl}`);
  }
  const foreign = cdpOwners.filter((entry) => !entry.ownership.owned).map((entry) => entry.row);
  if (foreign.length > 0) {
    console.warn(
      "[dev:status] 警告：存在不属于本工作树的 CDP 端口。连 CDP 前先确认端口归属，" +
        "否则读到的可能是别的工作树的窗口状态（表现为「插件清单为空」「标签页不存在」这类假象）。" +
        "本实例归属按 dev-instance marker 的 cdpPort/port/instanceSuffix 判定（自定义 ADL_INSTANCE_ID 也据此识别）。",
    );
  }
  if (ownCdpPort === null) {
    console.warn(
      `[dev:status] 提示：无法从目录名（${ownSuffix}）或 marker 派生 CDP 端口；本工作树请显式设 ADL_WEBVIEW_DEBUG_PORT 到一个未占用端口，或确认启动器已写入 marker.cdpPort。`,
    );
  }
}
