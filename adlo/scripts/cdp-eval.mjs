/**
 * 连接已运行的 dev Tauri 窗口（CDP）执行一段表达式并打印结果。
 *
 * 为什么不用 `scripts/ui-probe.mjs`：那个脚本自己拉起一个新的 Edge 实例，
 * 只能验证静态页面；桌面壳的真实交互必须在**已运行的 WebView2** 里跑。
 *
 * 用法：
 *   node scripts/cdp-eval.mjs --port 9334 --file <js> [--timeout 30000]
 *   node scripts/cdp-eval.mjs --port 9334 --expr "document.title"
 *
 * `--file` 里的脚本整段作为表达式求值，其返回值（可 await）会被打印成 JSON。
 */
import fs from "node:fs";

function parseArgs(argv) {
  const options = {
    port: 9334,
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
      case "--timeout":
        options.timeout = Number.parseInt(next(), 10);
        break;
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
  return options;
}

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function findPage(port) {
  const response = await fetch(`http://127.0.0.1:${port}/json/list`);
  const targets = await response.json();
  // 主窗口是 type=page 且 URL 指向 dev server 的那个（其余是插件/PDF 的 webview）。
  return (
    targets.find(
      (target) => target.type === "page" && !target.url.startsWith("chrome-extension:"),
    ) ?? null
  );
}

function connect(wsUrl) {
  return new Promise((resolve, reject) => {
    const socket = new WebSocket(wsUrl);
    const pending = new Map();
    let seq = 0;
    socket.addEventListener("open", () => {
      resolve({
        send(method, params = {}) {
          seq += 1;
          const id = seq;
          return new Promise((res, rej) => {
            pending.set(id, { res, rej });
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
    throw new Error(
      result.exceptionDetails.exception?.description ??
        result.exceptionDetails.text ??
        "evaluation failed",
    );
  }
  return result.result.value;
}

/**
 * 把光标真实移到某个元素中心。
 *
 * 必须走 `Input.dispatchMouseEvent`：`:hover` / `:has(:focus-visible)` 这类
 * 伪类只认真实指针事件，`element.dispatchEvent(new MouseEvent(...))` 不会
 * 触发它们（实测两者都不生效）。
 */
/**
 * 真实指针拖拽：按下 → 分步移动（跨过 4px 阈值）→ 在终点停下，**不抬起**。
 *
 * 停在这一步是为了让 `elementFromPoint` 落到终点、落点指示已渲染；调用方随后
 * 用 `--expr` 读指示类型，再用 `--drag-drop end` 收尾。
 */
async function dragTo(client, from, to) {
  const [sx, sy] = from;
  const [tx, ty] = to;
  const mouse = (type, x, y, extra = {}) =>
    client.send("Input.dispatchMouseEvent", {
      type,
      x,
      y,
      button: "left",
      buttons: type === "mouseReleased" ? 0 : 1,
      clickCount: 1,
      ...extra,
    });

  await mouse("mousePressed", sx, sy);
  const steps = 6;
  for (let i = 1; i <= steps; i += 1) {
    await mouse("mouseMoved", sx + ((tx - sx) * i) / steps, sy + ((ty - sy) * i) / steps);
    await delay(30);
  }
  await delay(200);
}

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
  const expression = options.file ? fs.readFileSync(options.file, "utf8") : options.expr;

  const page = await findPage(options.port);
  if (!page) {
    console.error(`[cdp-eval] no page target on port ${options.port}`);
    process.exit(2);
  }

  const client = await connect(page.webSocketDebuggerUrl);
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
    if (options.dragFrom && options.dragTo) {
      const parse = (raw) => raw.split(",").map(Number);
      await dragTo(client, parse(options.dragFrom), parse(options.dragTo));
    }
    const value = await evaluate(client, expression);
    console.log(JSON.stringify(value, null, 2));
  } finally {
    // 拖拽走到一半时补一次抬起，避免把窗口留在按下状态。
    if (options.dragFrom && options.dragTo) {
      try {
        const [, tx] = options.dragTo.split(",").map(Number);
        const [, ty] = options.dragTo.split(",").map(Number);
        await client.send("Input.dispatchMouseEvent", {
          type: "mouseReleased",
          x: tx,
          y: ty,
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
