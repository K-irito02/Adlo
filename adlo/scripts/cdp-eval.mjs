/**
 * 连接已运行的 dev Tauri 窗口（CDP）执行一段表达式并打印结果。
 *
 * 为什么不用 `scripts/ui-probe.mjs`：那个脚本自己拉起一个新的 Edge 实例，
 * 只能验证静态页面；桌面壳的真实交互必须在**已运行的 WebView2** 里跑。
 *
 * 用法：
 *   node scripts/cdp-eval.mjs --file <js> [--port <n>] [--timeout 30000]
 *   node scripts/cdp-eval.mjs --expr "document.title"
 *   node scripts/cdp-eval.mjs --hover <.a> --eval-after-hover "<expr>"
 *   node scripts/cdp-eval.mjs --drag-from "x,y" --drag-to "x,y" --file <js>
 *
 * `--file` 里的脚本整段作为表达式求值，其返回值（可 await）会被打印成 JSON。
 *
 * **端口必须显式给**（或用 `--port` 指定）：CDP 端口按工作树派生（主工作树 9333、
 * slot-N → 9333+N），写死默认值会连到别的工作树的窗口，表现为「插件清单为空」
 * 这类假象。未给端口时先跑 `pnpm run dev:status` 看当前工作树的端口与 owner。
 */
import fs from "node:fs";
import { rankCdpPageTargets, selectCdpPageTarget } from "./cdp-target.mjs";

function parseArgs(argv) {
  const options = {
    // 不猜默认端口：误连其它工作树会得到看似成功、实则错窗口的结果。
    port: 0,
    file: "",
    expr: "",
    timeout: 30000,
    waitFor: "",
    hover: "",
    evalAfterHover: "",
    dragFrom: "",
    dragTo: "",
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    const next = () => {
      i += 1;
      const value = argv[i];
      if (value === undefined) throw new Error(`missing value for ${arg}`);
      return value;
    };
    switch (arg) {
      case "--port":
        options.port = Number.parseInt(next(), 10);
        break;
      case "--file":
        options.file = next();
        break;
      case "--expr":
        options.expr = next();
        break;
      case "--timeout": {
        const raw = next();
        const parsed = Number(raw);
        if (!Number.isInteger(parsed) || parsed <= 0) {
          throw new Error(`--timeout must be a positive integer (ms), got "${raw}"`);
        }
        options.timeout = parsed;
        break;
      }
      case "--wait-for":
        options.waitFor = next();
        break;
      case "--hover":
        options.hover = next();
        break;
      case "--eval-after-hover":
        options.evalAfterHover = next();
        break;
      case "--drag-from":
        options.dragFrom = next();
        break;
      case "--drag-to":
        options.dragTo = next();
        break;
      default:
        throw new Error(`unknown argument: ${arg}`);
    }
  }
  if (!options.file && !options.expr) {
    throw new Error("one of --file / --expr is required");
  }
  if (!options.port) {
    throw new Error(
      "--port is required (run `pnpm run dev:status` to find this worktree's CDP port)",
    );
  }
  return options;
}

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * 解析 `x,y` 形式的坐标。
 *
 * 两个分量都必须是显式的有限数字——`Number('')` 是 0、`Number('abc')` 是 NaN，
 * 静默带着 0 或 NaN 去派发鼠标事件会得到「看起来执行了但点错地方」的结果。
 * 这里先判空再转数：`"800,"` / `"  ,12"` 这类空分量必须报错，不能当 0。
 */
function parsePoint(raw) {
  const parts = String(raw).split(",");
  if (parts.length !== 2) {
    throw new Error(`point must be "x,y", got "${raw}"`);
  }
  const coords = parts.map((part) => {
    const trimmed = part.trim();
    if (trimmed === "") {
      throw new Error(`point component must not be empty, got "${raw}"`);
    }
    return Number(trimmed);
  });
  const [x, y] = coords;
  if (!Number.isFinite(x) || !Number.isFinite(y)) {
    throw new Error(`point must be two finite numbers, got "${raw}"`);
  }
  return [x, y];
}

/**
 * 选中要执行表达式的主窗口。
 *
 * 插件面板 / PDF 预览 / 辅助控制页 / 面板里打开的本机站点同样是 `type: "page"`
 * 的 webview，按「第一个 dev-server URL」选会落到子页面；候选先按根路径优先排序，
 * 多个候选时再用主文档的 `#app .adl-shell` 探针确认（localhost 站点也可能是根路径），
 * 找不到再按 `selectCdpPageTarget` 回退（见 `cdp-target.mjs`）。
 */
function pageHasAppShell(wsUrl) {
  return connect(wsUrl, 1500)
    .then(async (client) => {
      try {
        await client.send("Runtime.enable");
        return (
          (await evaluate(client, "Boolean(document.querySelector('#app .adl-shell'))")) === true
        );
      } catch {
        return false;
      } finally {
        try {
          client.close();
        } catch {
          // 探针连接关闭失败不影响目标选择
        }
      }
    })
    .catch(() => false);
}

async function findPage(port) {
  const targets = await fetch(`http://127.0.0.1:${port}/json/list`).then((response) =>
    response.json(),
  );
  const ranked = rankCdpPageTargets(targets);
  if (ranked.length > 1) {
    for (const candidate of ranked) {
      if (await pageHasAppShell(candidate.webSocketDebuggerUrl)) {
        return { page: candidate, warning: null };
      }
    }
  }
  return selectCdpPageTarget(targets);
}

function connect(wsUrl, requestTimeout = 30000) {
  return new Promise((resolve, reject) => {
    const socket = new WebSocket(wsUrl);
    const pending = new Map();
    let seq = 0;
    const failAll = (error) => {
      for (const entry of pending.values()) {
        entry.rej(error);
      }
      pending.clear();
    };
    socket.addEventListener("open", () => {
      resolve({
        send(method, params = {}) {
          seq += 1;
          const id = seq;
          return new Promise((res, rej) => {
            // 每个请求都要有超时：渲染进程卡死时对端不会回包，没有超时的话
            // `await` 永挂 → `finally` 不执行 → 进程不退出、鼠标按下状态也不释放。
            const timer = setTimeout(() => {
              pending.delete(id);
              rej(new Error(`CDP request timed out after ${requestTimeout}ms: ${method}`));
            }, requestTimeout);
            const settle = (fn) => (value) => {
              clearTimeout(timer);
              fn(value);
            };
            pending.set(id, { res: settle(res), rej: settle(rej) });
            socket.send(JSON.stringify({ id, method, params }));
          });
        },
        close: () => socket.close(),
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
    socket.addEventListener("error", () => {
      const error = new Error("CDP websocket error");
      failAll(error);
      reject(error);
    });
    // 对端关闭时把未完成的请求全部拒绝：否则 `await client.send(...)` 没有结果可等，
    // `finally` 不执行、进程不退出。
    socket.addEventListener("close", () => {
      failAll(new Error("CDP websocket closed before the request completed"));
    });
  });
}

async function evaluate(client, expression) {
  const result = await client.send("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise: true,
  });
  if (result.exceptionDetails) {
    throw new Error(
      result.exceptionDetails.exception?.description ??
        result.exceptionDetails.text ??
        "evaluation failed",
    );
  }
  return result.result.value;
}

/**
 * 真实指针拖拽：按下 → 分步移动 → 在终点停下，**不抬起**。
 *
 * 停在这一步是为了让 `elementFromPoint` 落到终点、落点指示已渲染；调用方随后
 * 用 `--expr` 读指示类型。抬起由 `main` 的 `finally` 兜底执行（正常与抛错路径都走它）；
 * 对端卡死这类挂起路径靠 `send` 的请求超时兜底，超时后 `finally` 同样会跑。
 */
async function dragTo(client, from, to) {
  const [sx, sy] = from;
  const [tx, ty] = to;
  // `button` 只在按下/抬起时给 "left"；移动阶段按 CDP 惯例用 "none"，
  // 按键状态由 `buttons` 位掩码表达（移动时传 "left" 在部分 WebView2 版本上
  // 会让合成出的 pointermove 丢掉 pressed 状态，拖拽会话起不来）。
  const mouse = (type, x, y, buttons) =>
    client.send("Input.dispatchMouseEvent", {
      type,
      x,
      y,
      button: type === "mouseMoved" ? "none" : "left",
      buttons,
      clickCount: type === "mouseMoved" ? 0 : 1,
    });

  await mouse("mousePressed", sx, sy, 1);
  const steps = 6;
  for (let i = 1; i <= steps; i += 1) {
    await mouse("mouseMoved", sx + ((tx - sx) * i) / steps, sy + ((ty - sy) * i) / steps, 1);
    await delay(30);
  }
  await delay(200);
}

/**
 * 把光标真实移到某个元素中心。
 *
 * 必须走 `Input.dispatchMouseEvent`：`:hover` / `:has(:focus-visible)` 这类
 * 伪类只认真实指针事件，`element.dispatchEvent(new MouseEvent(...))` 不会
 * 触发它们（实测两者都不生效）。
 */
async function hoverElement(client, selector) {
  await client.send("DOM.enable");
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
  await delay(250);
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  // 成对参数必须同时给：只给一个时静默跳过会让「以为拖了，其实没拖」。
  if (Boolean(options.dragFrom) !== Boolean(options.dragTo)) {
    throw new Error("--drag-from and --drag-to must be given together");
  }
  if (options.evalAfterHover && !options.hover) {
    throw new Error("--eval-after-hover requires --hover");
  }
  // `--file` 与 `--expr` 同时给会导致后者被静默丢弃（以为测了 A 实际测了 B）。
  if (options.file && options.expr) {
    throw new Error("give either --file or --expr, not both");
  }
  // 坐标在进主流程前就解析：写错时立刻失败，而不是带着 NaN 去派发事件。
  const dragStart = options.dragFrom ? parsePoint(options.dragFrom) : null;
  const dragEnd = options.dragTo ? parsePoint(options.dragTo) : null;

  const expression = options.file ? fs.readFileSync(options.file, "utf8") : options.expr;

  const { page, warning } = await findPage(options.port);
  if (!page) {
    console.error(`[cdp-eval] no page target on port ${options.port}`);
    process.exit(2);
  }
  if (warning) {
    console.error(`[cdp-eval] warning: ${warning}`);
  }
  console.error(`[cdp-eval] ${page.title || "(untitled)"} — ${page.url}`);

  const client = await connect(page.webSocketDebuggerUrl, options.timeout);
  try {
    await client.send("Runtime.enable");
    if (options.waitFor) {
      const deadline = Date.now() + options.timeout;
      while (Date.now() < deadline) {
        const ok = await evaluate(
          client,
          `Boolean(document.querySelector(${JSON.stringify(options.waitFor)}))`,
        );
        if (ok) break;
        await delay(200);
      }
    }
    if (options.hover) {
      await hoverElement(client, options.hover);
      if (options.evalAfterHover) {
        console.log(JSON.stringify(await evaluate(client, options.evalAfterHover), null, 2));
      }
    }
    if (dragStart && dragEnd) {
      await dragTo(client, dragStart, dragEnd);
    }
    const value = await evaluate(client, expression);
    console.log(JSON.stringify(value, null, 2));
  } finally {
    // 拖拽走到一半时补一次抬起，避免把窗口留在按下状态。
    if (dragEnd) {
      try {
        await client.send("Input.dispatchMouseEvent", {
          type: "mouseReleased",
          x: dragEnd[0],
          y: dragEnd[1],
          button: "left",
          buttons: 0,
          clickCount: 1,
        });
      } catch {
        // 收尾失败不影响已打印的结果。
      }
    }
    client.close();
  }
}

main().catch((error) => {
  console.error(`[cdp-eval] ${error.message}`);
  process.exit(1);
});
