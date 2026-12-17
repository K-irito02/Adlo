/**
 * 真实渲染探针：用本机 Edge/Chrome 的 CDP 读取目标页面的 `getComputedStyle`。
 *
 * 为什么不用 Playwright：仓库没有 Playwright 依赖；而 Tauri/WebView2 环境必然有 Edge。
 * 本脚本只用 Node 内置 `fetch` + `WebSocket`（Node 22+），不引入任何新依赖。
 *
 * 前置：待探测页面已可访问（例如先跑 `pnpm --dir adlo run dev:preview`）。
 *
 * 用法：
 *   node scripts/ui-probe.mjs --url http://127.0.0.1:5174 \
 *     --selector ".adl-titlebar__drag-lane" --props width,position,cursor
 *   node scripts/ui-probe.mjs --url <url> --selector A --selector B --pseudo ::after
 *   # 强制 :hover / :active 后再读伪元素（状态在退出前恢复；适合审阅 CSS 拖拽/悬停态）
 *   node scripts/ui-probe.mjs --attach 9334 \
 *     --force-pseudo '.adl-rightpanel__resize-handle=hover,active' \
 *     --selector '.adl-rightpanel__resize-handle' --pseudo '::before' \
 *     --props opacity,background-color,transition-duration
 *   node scripts/ui-probe.mjs --url <url> --selector .adl-terminal-region-actions \
 *     --props opacity --hover .adl-terminal-region-actions
 *   # 需要注入 DOM / 读取应用挂载后的状态时：--eval 在导航前执行，改用 --eval-after-load。
 *   # --eval-when 可选，先等该 selector 出现（例如 "#app > *"）再执行。
 *   node scripts/ui-probe.mjs --url <url> --eval-when "#app > *" \
 *     --eval-after-load "document.body.append(...)" --selector .probe --props color
 *   # 面板内 UI（设置 → 关于）：先点击进入目标面板，再取样式；`text=` 精确匹配可见文本
 *   node scripts/ui-probe.mjs --url <url> --click 'button[aria-label="设置"]' \
 *     --click 'text=关于' --selector '.adl-about__links' --props flex-direction,justify-content
 *   # 主题 / 动效偏好（亮暗两套与 reduced-motion 取证各跑一次）
 *   node scripts/ui-probe.mjs --url <url> --theme dark \
 *     --selector '.adl-toast__message--shimmer' --props color,animation-name
 *   node scripts/ui-probe.mjs --url <url> --reduced-motion \
 *     --selector '.adl-toast__message--shimmer' --props animation-name,color
 *   # 附着已运行的 WebView2/Chromium（不再新开 Edge）；url 可选，用作 target 过滤
 *   node scripts/ui-probe.mjs --attach 9334 --url http://127.0.0.1:5174/ \
 *     --selector '.adl-empty-hint' --props text-align
 *   # 长脚本从文件读；任意 JS 结果走 --eval-json / --eval-json-file（无需再塞 CSS 自定义属性）
 *   node scripts/ui-probe.mjs --url <url> --eval-file inject.js \
 *     --eval-json "({ height: document.body.scrollHeight })"
 *   # 冷启动 / 大依赖图：等应用挂载点而不是固定 --settle（Vite 首次编译可能超过 6s）
 *   node scripts/ui-probe.mjs --url <url> --wait-for "#app .adl-shell" \
 *     --eval-json-file probe.js
 *   # 触屏 / 媒体特性（hover、pointer）+ 截图 + 未封装的原始 CDP（避免手写临时客户端）
 *   node scripts/ui-probe.mjs --attach 9334 --touch \
 *     --eval-json "matchMedia('(hover: none)').matches" --screenshot .review-diffs/touch.png
 *   node scripts/ui-probe.mjs --attach 9334 --cdp-json '{"method":"Page.bringToFront"}' \
 *     --selector .adl-clipboard-viewer__image-nav-btn --props pointer-events
 *   # --cdp-file 接收一个对象或对象数组（按顺序执行）
 *   # spawn 模式默认自动选择空闲 CDP 端口；显式 --port 被占用会报错；--attach 连已有窗口
 *
 * 输出：JSON（每个 selector 的计算样式；缺失的 selector 标记 missing；--eval-json 结果在 json 字段，无法序列化时输出 null；
 * 截图路径在 screenshot；原始 CDP 的返回值在 cdp）。
 */
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const DEFAULT_PROPS = ["color", "background-color"];

/** `--force-pseudo` 允许的伪类状态（CSS.forcePseudoState 的支持子集）。 */
export const FORCE_PSEUDO_STATES = new Set([
  "hover",
  "active",
  "focus",
  "focus-visible",
  "focus-within",
]);

/**
 * 解析 `--force-pseudo '<selector>=<state,state>'`。
 *
 * 在真实元素上强制伪类，用于 `::before` / `::after` 这类没有真实指针状态的
 * CSS 证据（例如拖拽期 `:active` 的引导线）。选择器里允许出现 `=`（属性选择器），
 * 因此从最后一个 `=` 切分。
 */
export function parseForcePseudo(value) {
  const index = value.lastIndexOf("=");
  if (index <= 0) {
    throw new Error("--force-pseudo must be <selector>=<state,state>");
  }
  const selector = value.slice(0, index).trim();
  const states = value
    .slice(index + 1)
    .split(",")
    .map((state) => state.trim())
    .filter(Boolean);
  if (!selector || states.length === 0) {
    throw new Error("--force-pseudo must be <selector>=<state,state>");
  }
  const unknown = states.filter((state) => !FORCE_PSEUDO_STATES.has(state));
  if (unknown.length > 0) {
    throw new Error(
      `--force-pseudo unknown state(s): ${unknown.join(", ")}; allowed: ${[...FORCE_PSEUDO_STATES].join(", ")}`,
    );
  }
  return { selector, states: [...new Set(states)] };
}

export function parseArgs(argv) {
  const options = {
    url: "",
    selectors: [],
    props: [...DEFAULT_PROPS],
    pseudo: "",
    hover: "",
    forcePseudos: [],
    clicks: [],
    prelude: "",
    preludeFile: "",
    afterLoad: "",
    afterLoadFile: "",
    jsonExpression: "",
    jsonFile: "",
    evalWhen: "",
    focus: "",
    viewport: "",
    theme: "",
    reducedMotion: false,
    touch: false,
    cdpCommands: [],
    cdpFile: "",
    screenshot: "",
    settle: 300,
    timeout: 60000,
    port: null,
    attachPort: null,
    headless: true,
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    const next = () => {
      index += 1;
      const value = argv[index];
      if (value === undefined) throw new Error(`missing value for ${arg}`);
      return value;
    };
    switch (arg) {
      case "--url":
        options.url = next();
        break;
      case "--selector":
        options.selectors.push(next());
        break;
      case "--props":
        options.props = next()
          .split(",")
          .map((prop) => prop.trim())
          .filter(Boolean);
        break;
      case "--pseudo":
        options.pseudo = next();
        break;
      case "--hover":
        options.hover = next();
        break;
      case "--force-pseudo":
        options.forcePseudos.push(parseForcePseudo(next()));
        break;
      case "--click":
        options.clicks.push(next());
        break;
      case "--eval":
        options.prelude = next();
        break;
      case "--eval-file":
        options.preludeFile = next();
        break;
      case "--eval-json":
        options.jsonExpression = next();
        break;
      case "--eval-json-file":
        options.jsonFile = next();
        break;
      case "--eval-after-load":
        options.afterLoad = next();
        break;
      case "--eval-after-load-file":
        options.afterLoadFile = next();
        break;
      case "--eval-when":
        options.evalWhen = next();
        break;
      case "--wait-for":
        // 与 --eval-when 同义：等待选择器出现再取证；SPA 冷启动应等应用挂载点，
        // 不要用固定 --settle 猜测（Vite 首次编译可能超过 6s）。
        options.evalWhen = next();
        break;
      case "--reduced-motion":
        options.reducedMotion = true;
        break;
      case "--touch":
        options.touch = true;
        break;
      case "--cdp-json":
        options.cdpCommands.push(next());
        break;
      case "--cdp-file":
        options.cdpFile = next();
        break;
      case "--screenshot":
        options.screenshot = next();
        break;
      case "--settle":
        options.settle = Number.parseInt(next(), 10);
        break;
      case "--timeout":
        options.timeout = Number.parseInt(next(), 10);
        break;
      case "--port":
        options.port = Number.parseInt(next(), 10);
        break;
      case "--attach":
        options.attachPort = Number.parseInt(next(), 10);
        break;
      case "--headed":
        options.headless = false;
        break;
      case "--theme":
        options.theme = next();
        break;
      case "--focus":
        options.focus = next();
        break;
      case "--viewport":
        options.viewport = next();
        break;
      default:
        throw new Error(`unknown argument: ${arg}`);
    }
  }
  if (!options.url && options.attachPort === null) {
    throw new Error("--url is required unless --attach is used");
  }
  if (
    options.selectors.length === 0 &&
    !options.jsonExpression &&
    !options.jsonFile &&
    !options.screenshot
  ) {
    throw new Error(
      "at least one --selector (or --eval-json / --eval-json-file / --screenshot) is required",
    );
  }
  if (options.attachPort !== null) {
    if (
      !Number.isInteger(options.attachPort) ||
      options.attachPort < 1 ||
      options.attachPort > 65535
    ) {
      throw new Error("--attach must be a TCP port between 1 and 65535");
    }
  }
  if (options.port !== null) {
    if (!Number.isInteger(options.port) || options.port < 1 || options.port > 65535) {
      throw new Error("--port must be a TCP port between 1 and 65535");
    }
  }
  if (options.theme && !["light", "dark"].includes(options.theme)) {
    throw new Error("--theme must be light or dark");
  }
  if (options.viewport && !/^\d+x\d+$/.test(options.viewport)) {
    throw new Error("--viewport must be WIDTHxHEIGHT, e.g. 720x900");
  }
  return options;
}

/**
 * `--click` 目标解析：普通 CSS 选择器，或 `text=<可见文本>`（精确匹配去空白后的
 * textContent，优先交互元素）。返回「是否存在」与「点击」两个表达式，分别用于
 * 等待与执行——`Runtime.evaluate` 的 returnByValue 不能回传 DOM 节点。
 */
export function buildClickExpressions(selector) {
  if (selector.startsWith("text=")) {
    const text = JSON.stringify(selector.slice("text=".length));
    const find = `Array.from(document.querySelectorAll('button,a,[role="button"],[role="tab"],[role="option"],.adl-settings-nav__item')).find((el) => (el.textContent || '').trim() === ${text})`;
    return {
      exists: `Boolean(${find})`,
      click: `(() => { const el = ${find}; if (!el) return false; el.click(); return true; })()`,
    };
  }
  const quoted = JSON.stringify(selector);
  return {
    exists: `Boolean(document.querySelector(${quoted}))`,
    click: `(() => { const el = document.querySelector(${quoted}); if (!el) return false; el.click(); return true; })()`,
  };
}

export function buildProbeExpression(selectors, props, pseudo) {
  const spec = JSON.stringify(selectors.map((selector) => ({ selector, props, pseudo })));
  return `(() => {
    const spec = ${spec};
    return spec.map((item) => {
      const el = document.querySelector(item.selector);
      if (!el) return { selector: item.selector, missing: true };
      const cs = getComputedStyle(el, item.pseudo || null);
      const values = {};
      for (const prop of item.props) values[prop] = cs.getPropertyValue(prop);
      return { selector: item.selector, values };
    });
  })()`;
}

export function resolveBrowserPath(env = process.env) {
  const explicit = env.ADL_PROBE_BROWSER || env.EDGE_PATH || env.CHROME_PATH;
  if (explicit && fs.existsSync(explicit)) return explicit;
  const candidates =
    process.platform === "win32"
      ? [
          "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
          "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
          "C:/Program Files/Google/Chrome/Application/chrome.exe",
          "C:/Program Files (x86)/Google/Chrome/Application/chrome.exe",
        ]
      : process.platform === "darwin"
        ? [
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
          ]
        : ["/usr/bin/microsoft-edge", "/usr/bin/google-chrome", "/usr/bin/chromium"];
  return candidates.find((candidate) => fs.existsSync(candidate)) ?? "";
}

function delay(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/** 检查 127.0.0.1 上指定端口当前是否可用（未被任何监听者占用）。 */
export function isPortAvailable(port) {
  return new Promise((resolve) => {
    const server = net.createServer();
    server.once("error", () => resolve(false));
    server.listen(port, "127.0.0.1", () => {
      server.close(() => resolve(true));
    });
  });
}

function findFreePort() {
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const address = server.address();
      if (!address || typeof address === "string") {
        server.close();
        reject(new Error("could not allocate a free CDP port"));
        return;
      }
      const { port } = address;
      server.close((error) => (error ? reject(error) : resolve(port)));
    });
  });
}

/**
 * 解析本次探测使用的 CDP 端口：
 * - `--attach` 直接使用已有端口（不检查占用，因为占用的正是目标浏览器）；
 * - spawn 模式显式 `--port` 在启动前检查空闲，避免连到另一个进程的窗口；
 * - 未显式指定时自动挑一个空闲端口，避免并行探针固定 9333 互相串台。
 */
export async function resolveProbePort({ attachPort, port }) {
  if (attachPort !== null) {
    return attachPort;
  }
  if (port !== null) {
    if (!(await isPortAvailable(port))) {
      throw new Error(
        `--port ${port} is already in use; use --attach ${port} for an existing browser or omit --port to auto-pick a free port`,
      );
    }
    return port;
  }
  return findFreePort();
}

/** 组装输出；请求了 --eval-json 时固定保留 `json` 键（undefined 记为 null）。 */
export function buildProbeResult({
  url,
  theme,
  reducedMotion,
  viewport,
  results,
  jsonRequested = false,
  json,
  screenshot = null,
  cdp = null,
}) {
  return {
    url,
    theme: theme || null,
    reducedMotion,
    viewport,
    results,
    ...(jsonRequested ? { json: json ?? null } : {}),
    ...(screenshot ? { screenshot } : {}),
    ...(cdp && cdp.length > 0 ? { cdp } : {}),
  };
}

/**
 * 解析 `--cdp-json` / `--cdp-file` 里的 `{method, params?}`。
 *
 * 用于 `ui-probe` 没封装的 CDP 能力（触屏媒体特性、截图之外的域命令等），
 * 避免为一次取证手写临时 CDP 客户端。错误在这里早爆，不带着坏参数去连页面。
 */
export function parseCdpCommand(text) {
  let parsed;
  try {
    parsed = JSON.parse(text);
  } catch (error) {
    throw new Error(`invalid CDP JSON: ${error instanceof Error ? error.message : String(error)}`);
  }
  if (
    !parsed ||
    typeof parsed !== "object" ||
    typeof parsed.method !== "string" ||
    !parsed.method
  ) {
    throw new Error('CDP command must be {"method":"...","params":{...}}');
  }
  if (
    parsed.params !== undefined &&
    (parsed.params === null || typeof parsed.params !== "object")
  ) {
    throw new Error("CDP params must be an object");
  }
  return { method: parsed.method, params: parsed.params ?? {} };
}

/** attach 模式恢复真实窗口主题的表达式；抽成纯构造器便于单测。 */
export function buildThemeRestoreExpression(originalTheme) {
  return `(() => {
    const root = document.documentElement;
    const theme = ${JSON.stringify(originalTheme.theme)};
    if (theme === null) root.removeAttribute("data-theme");
    else root.setAttribute("data-theme", theme);
    root.style.colorScheme = ${JSON.stringify(originalTheme.colorScheme)};
    root.classList.toggle("dark", ${Boolean(originalTheme.dark)});
    return true;
  })()`;
}

/** 从 `Runtime.evaluate` 的 exceptionDetails 中提取可读错误（`text` 常见只有 "Uncaught"）。 */
export function formatEvaluationError(exceptionDetails) {
  const exception = exceptionDetails?.exception;
  const description = exception?.description ?? exception?.value;
  if (typeof description === "string" && description.trim()) {
    return description.trim();
  }
  return String(exceptionDetails?.text ?? "evaluation failed").trim() || "evaluation failed";
}

/** Windows 上 Edge 会派生渲染进程；只 kill 父进程会留下占用 profile 的孤儿。 */
function killBrowser(child) {
  if (!child.pid) return;
  if (process.platform === "win32") {
    spawnSync("taskkill", ["/pid", String(child.pid), "/T", "/F"], { stdio: "ignore" });
    return;
  }
  child.kill("SIGTERM");
}

async function removeProfile(dir) {
  for (let attempt = 0; attempt < 10; attempt += 1) {
    try {
      fs.rmSync(dir, { recursive: true, force: true });
      return;
    } catch {
      await delay(200);
    }
  }
  // 清理失败不应把一次成功的探测变成失败；仅提示残留路径。
  console.error(`[ui-probe] could not remove temp profile: ${dir}`);
}

async function fetchJson(url) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`HTTP ${response.status} for ${url}`);
  return response.json();
}

/**
 * 从 `/json/list` 的 target 里挑主页面。
 *
 * `preferredUrl` 只按 origin+path 边界匹配（去尾斜杠 / hash），避免
 * `:5174` 前缀误中 `:51745`。返回 `matched` 让 attach 模式能拒绝静默回退。
 */
export function selectPageTarget(pages, preferredUrl = "") {
  const candidates = pages.filter(
    (target) => target.type === "page" && target.webSocketDebuggerUrl,
  );
  const normalize = (url) => {
    try {
      const parsed = new URL(url);
      parsed.hash = "";
      return parsed.href.replace(/\/$/, "");
    } catch {
      return String(url).replace(/\/$/, "");
    }
  };
  const match = (page) => {
    const pageUrl = normalize(page.url);
    const wanted = normalize(preferredUrl);
    return (
      pageUrl === wanted || pageUrl.startsWith(`${wanted}/`) || pageUrl.startsWith(`${wanted}?`)
    );
  };
  const preferred = preferredUrl ? candidates.find(match) : null;
  if (preferred) {
    return { page: preferred, matched: true };
  }
  const fallback = candidates.find((page) => !page.url.startsWith("devtools://")) ?? candidates[0];
  return { page: fallback ?? null, matched: false };
}

async function waitForPageTarget(port, timeout, preferredUrl = "", requireMatch = false) {
  const deadline = Date.now() + timeout;
  let available = [];
  while (Date.now() < deadline) {
    try {
      const targets = await fetchJson(`http://127.0.0.1:${port}/json/list`);
      const { page, matched } = selectPageTarget(targets, preferredUrl);
      available = targets
        .filter((target) => target.type === "page" && target.webSocketDebuggerUrl)
        .map((target) => target.url);
      if (page && (!requireMatch || matched)) {
        return page;
      }
    } catch {
      // browser 尚未监听
    }
    await delay(300);
  }
  const availableText =
    available.length > 0 ? `\navailable targets:\n- ${available.join("\n- ")}` : "";
  throw new Error(
    `CDP target not ready on port ${port} within ${timeout}ms` +
      (preferredUrl ? `\nno page matched --url ${preferredUrl}${availableText}` : ""),
  );
}

function connectCdp(wsUrl) {
  return new Promise((resolve, reject) => {
    const socket = new WebSocket(wsUrl);
    const pending = new Map();
    let messageId = 0;
    socket.addEventListener("open", () => {
      resolve({
        send(method, params = {}) {
          return new Promise((res, rej) => {
            const id = (messageId += 1);
            pending.set(id, { res, rej });
            socket.send(JSON.stringify({ id, method, params }));
          });
        },
        close() {
          socket.close();
        },
      });
    });
    socket.addEventListener("message", (event) => {
      const message = JSON.parse(String(event.data));
      const entry = pending.get(message.id);
      if (!entry) return;
      pending.delete(message.id);
      if (message.error) entry.rej(new Error(message.error.message));
      else entry.res(message.result);
    });
    socket.addEventListener("error", () => reject(new Error("CDP websocket error")));
  });
}

async function evaluate(client, expression) {
  const result = await client.send("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise: true,
  });
  if (result.exceptionDetails) {
    throw new Error(formatEvaluationError(result.exceptionDetails));
  }
  return result.result.value;
}

async function waitForExpression(client, expression, timeout, label) {
  const deadline = Date.now() + timeout;
  while (Date.now() < deadline) {
    if (await evaluate(client, expression)) return;
    await delay(300);
  }
  throw new Error(`${label} not found within ${timeout}ms`);
}

async function waitForSelector(client, selector, timeout) {
  await waitForExpression(
    client,
    `Boolean(document.querySelector(${JSON.stringify(selector)}))`,
    timeout,
    `selector ${selector}`,
  );
}

/** 把真实指针移到目标元素中心，使 `:hover` / `:focus-within` 等状态生效后再读计算样式。 */
async function hoverElement(client, selector) {
  await client.send("DOM.enable");
  await evaluate(
    client,
    `(() => { const el = document.querySelector(${JSON.stringify(selector)}); if (!el) return false; el.scrollIntoView({ block: "center", inline: "center" }); return true; })()`,
  );
  await delay(100);
  const { root } = await client.send("DOM.getDocument", { depth: 1 });
  const { nodeId } = await client.send("DOM.querySelector", { nodeId: root.nodeId, selector });
  if (!nodeId) throw new Error(`hover selector not found: ${selector}`);
  const { model } = await client.send("DOM.getBoxModel", { nodeId });
  const quad = model.border;
  const x = (quad[0] + quad[2] + quad[4] + quad[6]) / 4;
  const y = (quad[1] + quad[3] + quad[5] + quad[7]) / 4;
  await client.send("Input.dispatchMouseEvent", {
    type: "mouseMoved",
    x,
    y,
    button: "none",
    clickCount: 0,
  });
  await delay(150);
}

/**
 * 用 `CSS.forcePseudoState` 在真实元素上强制伪类（`:hover` / `:active` …）。
 *
 * 适合 `::before` / `::after` 这类没有真实指针状态的 CSS 证据：`--hover` 只能
 * 让指针停在元素中心，拖拽期的 `:active` 与 `:focus-visible` 无法用指针触发。
 * 返回 nodeId，退出前用于恢复（不强制的元素不会被修改）。
 */
async function forcePseudoElement(client, { selector, states }) {
  await client.send("DOM.enable");
  await client.send("CSS.enable");
  const { root } = await client.send("DOM.getDocument", { depth: 1 });
  const { nodeId } = await client.send("DOM.querySelector", {
    nodeId: root.nodeId,
    selector,
  });
  if (!nodeId) throw new Error(`force-pseudo selector not found: ${selector}`);
  await client.send("CSS.forcePseudoState", { nodeId, forcedPseudoClasses: states });
  await delay(150);
  return nodeId;
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  const attach = options.attachPort !== null;
  const browser = attach ? null : resolveBrowserPath();
  if (!attach && !browser) {
    console.error(
      "[ui-probe] no Edge/Chrome found. Set ADL_PROBE_BROWSER to the browser executable path.",
    );
    process.exit(2);
  }
  const prelude =
    options.preludeFile !== ""
      ? fs.readFileSync(path.resolve(options.preludeFile), "utf8")
      : options.prelude;
  const afterLoad =
    options.afterLoadFile !== ""
      ? fs.readFileSync(path.resolve(options.afterLoadFile), "utf8")
      : options.afterLoad;
  let port = options.attachPort;
  if (!attach) {
    port = await resolveProbePort(options);
    options.port = port;
    console.error(`[ui-probe] using CDP port ${port}`);
  }
  const cdpCommands = [];
  try {
    for (const text of options.cdpCommands) {
      cdpCommands.push(parseCdpCommand(text));
    }
    if (options.cdpFile) {
      const parsed = JSON.parse(fs.readFileSync(path.resolve(options.cdpFile), "utf8"));
      for (const item of Array.isArray(parsed) ? parsed : [parsed]) {
        cdpCommands.push(parseCdpCommand(JSON.stringify(item)));
      }
    }
  } catch (error) {
    console.error(`[ui-probe] ${error instanceof Error ? error.message : String(error)}`);
    process.exit(2);
  }

  let profileDir = null;
  let child = null;
  if (!attach) {
    profileDir = fs.mkdtempSync(path.join(os.tmpdir(), "adl-ui-probe-"));
    child = spawn(
      browser,
      [
        `--remote-debugging-port=${port}`,
        `--user-data-dir=${profileDir}`,
        ...(options.headless ? ["--headless=new"] : []),
        "--disable-gpu",
        "--no-first-run",
        "--no-default-browser-check",
        "--window-size=1440,900",
        options.url,
      ],
      { stdio: ["ignore", "ignore", "pipe"] },
    );
  }

  let client;
  let originalTheme = null;
  const forcedNodes = [];
  try {
    const page = await waitForPageTarget(
      attach ? options.attachPort : port,
      Math.min(options.timeout, 15000),
      options.url,
      attach && Boolean(options.url),
    );
    const probedUrl = page.url;
    client = await connectCdp(page.webSocketDebuggerUrl);
    await client.send("Runtime.enable");
    if (attach && options.theme) {
      originalTheme = await evaluate(
        client,
        `(() => {
          const root = document.documentElement;
          return {
            theme: root.getAttribute("data-theme"),
            colorScheme: root.style.colorScheme,
            dark: root.classList.contains("dark"),
          };
        })()`,
      );
    }

    if (options.viewport) {
      const [width, height] = options.viewport.split("x").map(Number);
      await client.send("Emulation.setDeviceMetricsOverride", {
        width,
        height,
        deviceScaleFactor: 1,
        mobile: false,
      });
      await delay(200);
    }
    if (options.theme) {
      await evaluate(
        client,
        `document.documentElement.dataset.theme = ${JSON.stringify(options.theme)}`,
      );
      await delay(300);
    }

    // 进入目标面板：先执行导航前前置脚本，再依次点击；每一步都等目标元素出现。
    if (prelude) {
      await evaluate(client, prelude);
    }
    for (const selector of options.clicks) {
      const target = buildClickExpressions(selector);
      await waitForExpression(client, target.exists, options.timeout, `click target ${selector}`);
      await evaluate(client, target.click);
      await delay(options.settle);
    }

    // 应用挂载后的注入：--eval-when 先等 DOM 就位，再等页面 complete 后执行。
    if (options.evalWhen) {
      await waitForSelector(client, options.evalWhen, options.timeout);
    }
    if (afterLoad) {
      await waitForExpression(
        client,
        "document.readyState === 'complete'",
        options.timeout,
        "page load",
      );
      await evaluate(client, afterLoad);
    }

    // 主题与动效偏好：在页面就绪后设置，供亮/暗与 reduced-motion 的样式取证复用。
    if (options.reducedMotion) {
      await client.send("Emulation.setEmulatedMedia", {
        features: [{ name: "prefers-reduced-motion", value: "reduce" }],
      });
    }
    if (options.theme) {
      await evaluate(
        client,
        `(() => {
          const root = document.documentElement;
          root.dataset.theme = ${JSON.stringify(options.theme)};
          root.style.colorScheme = ${JSON.stringify(options.theme)};
        })()`,
      );
      await delay(150);
    }

    // 触屏没有 hover：`setEmulatedMedia.features` 对 hover/pointer 不生效（实测），
    // 必须用触摸模拟才会翻转 `(hover: none) / (pointer: coarse)`。
    if (options.touch) {
      await client.send("Emulation.setTouchEmulationEnabled", {
        enabled: true,
        maxTouchPoints: 5,
      });
      await delay(150);
    }
    const cdpResults = [];
    for (const command of cdpCommands) {
      const value = await client.send(command.method, command.params);
      cdpResults.push({ method: command.method, result: value ?? null });
    }

    // 最后等探测 selector 出现再读样式；hover 目标也必须存在。
    for (const selector of new Set([
      ...options.selectors,
      options.hover,
      ...options.forcePseudos.map((spec) => spec.selector),
    ])) {
      if (selector) await waitForSelector(client, selector, options.timeout);
    }
    for (const spec of options.forcePseudos) {
      forcedNodes.push(await forcePseudoElement(client, spec));
    }
    if (options.hover) {
      await hoverElement(client, options.hover);
    }
    if (options.focus) {
      await waitForSelector(client, options.focus, options.timeout);
      await evaluate(
        client,
        `(() => { const el = document.querySelector(${JSON.stringify(options.focus)}); if (!el) return false; el.focus(); return true; })()`,
      );
      await delay(150);
    }

    const result = await evaluate(
      client,
      buildProbeExpression(options.selectors, options.props, options.pseudo),
    );
    const viewport = await evaluate(client, "({ width: innerWidth, height: innerHeight })");
    const jsonExpression = options.jsonFile
      ? fs.readFileSync(path.resolve(options.jsonFile), "utf8")
      : options.jsonExpression;
    const json = jsonExpression ? await evaluate(client, jsonExpression) : undefined;
    let screenshot = null;
    if (options.screenshot) {
      const shot = await client.send("Page.captureScreenshot", { format: "png" });
      screenshot = path.resolve(options.screenshot);
      fs.writeFileSync(screenshot, Buffer.from(shot.data, "base64"));
    }
    console.log(
      JSON.stringify(
        buildProbeResult({
          url: probedUrl,
          theme: options.theme,
          reducedMotion: options.reducedMotion,
          viewport,
          results: result,
          jsonRequested: Boolean(options.jsonExpression || options.jsonFile),
          json,
          screenshot,
          cdp: cdpResults,
        }),
        null,
        2,
      ),
    );
  } finally {
    if (client) {
      // 强制伪类只影响本次探测：attach 改的是真实窗口，必须先恢复再断开。
      try {
        for (const nodeId of forcedNodes) {
          await client.send("CSS.forcePseudoState", { nodeId, forcedPseudoClasses: [] });
        }
      } catch {
        // 恢复是 best-effort：不要覆盖已打印的结果或原始异常。
      }
    }
    if (attach && client) {
      // attach 改的是真实窗口：主题/仿真必须在断开前恢复（spawn 模式窗口会整体销毁）。
      try {
        if (options.viewport) {
          await client.send("Emulation.clearDeviceMetricsOverride");
        }
        if (options.reducedMotion) {
          await client.send("Emulation.setEmulatedMedia", { media: "", features: [] });
        }
        if (options.touch) {
          await client.send("Emulation.setTouchEmulationEnabled", { enabled: false });
        }
        if (originalTheme) {
          await evaluate(client, buildThemeRestoreExpression(originalTheme));
        }
      } catch {
        // 恢复是 best-effort：不要覆盖已打印的结果或原始异常。
      }
    }
    client?.close();
    if (child) {
      killBrowser(child);
      await delay(300);
    }
    if (profileDir) {
      await removeProfile(profileDir);
    }
  }
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main().catch((error) => {
    console.error(`[ui-probe] ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  });
}
