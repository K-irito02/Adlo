/**
 * Shared CDP WebSocket client and evaluation helpers for `ui-probe.mjs` and `cdp-eval.mjs`.
 *
 * Uses the runtime's built-in `WebSocket` (Node 22+); tests inject a fake constructor via
 * `WebSocketImpl`.
 *
 * - `connectCdp(wsUrl, { requestTimeout, WebSocketImpl })` opens the socket, resolves a client
 *   with `send(method, params)` / `close()`, and enforces a per-request timeout. Pending
 *   requests are rejected when the socket closes or errors, so an unresponsive or crashed page
 *   cannot leave `await client.send(...)` hanging forever.
 * - `evaluate(client, expression)` runs `Runtime.evaluate` with `returnByValue` + `awaitPromise`
 *   and turns `exceptionDetails` into a readable error.
 * - `hoverElement(client, selector, options)` moves the real pointer to the element center so
 *   CSS `:hover` / `:focus-within` states become observable.
 */

const DEFAULT_REQUEST_TIMEOUT = 30000;
const CLOSED_ERROR_MESSAGE = "CDP websocket closed before the request completed";

function delay(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

/** Extract a readable error from `Runtime.evaluate` exceptionDetails (`text` is often "Uncaught"). */
export function formatEvaluationError(exceptionDetails) {
  const exception = exceptionDetails?.exception;
  const description = exception?.description ?? exception?.value;
  if (typeof description === "string" && description.trim()) {
    return description.trim();
  }
  return String(exceptionDetails?.text ?? "evaluation failed").trim() || "evaluation failed";
}

export function connectCdp(
  wsUrl,
  { requestTimeout = DEFAULT_REQUEST_TIMEOUT, WebSocketImpl = globalThis.WebSocket } = {},
) {
  return new Promise((resolve, reject) => {
    if (typeof WebSocketImpl !== "function") {
      reject(new Error("WebSocket is not available in this runtime"));
      return;
    }
    const socket = new WebSocketImpl(wsUrl);
    const pending = new Map();
    let seq = 0;
    let opened = false;
    let closed = false;
    const failAll = (error) => {
      for (const entry of pending.values()) {
        clearTimeout(entry.timer);
        entry.rej(error);
      }
      pending.clear();
    };
    socket.addEventListener("open", () => {
      opened = true;
      resolve({
        send(method, params = {}) {
          return new Promise((res, rej) => {
            if (closed) {
              rej(new Error(CLOSED_ERROR_MESSAGE));
              return;
            }
            seq += 1;
            const id = seq;
            // 每个请求都有超时：渲染进程卡死时对端可能不回包；超时让
            // `await` 失败退出，`finally` 得以执行并清理进程与鼠标按下状态。
            const timer = setTimeout(() => {
              pending.delete(id);
              rej(new Error(`CDP request timed out after ${requestTimeout}ms: ${method}`));
            }, requestTimeout);
            const settle = (fn) => (value) => {
              clearTimeout(timer);
              fn(value);
            };
            pending.set(id, { res: settle(res), rej: settle(rej), timer });
            try {
              socket.send(JSON.stringify({ id, method, params }));
            } catch (error) {
              pending.delete(id);
              clearTimeout(timer);
              rej(error instanceof Error ? error : new Error(String(error)));
            }
          });
        },
        close() {
          if (closed) return;
          try {
            socket.close();
          } catch {
            // 关闭失败不影响调用方收尾。
          }
        },
      });
    });
    socket.addEventListener("message", (event) => {
      let message;
      try {
        message = JSON.parse(String(event.data));
      } catch {
        return;
      }
      const entry = pending.get(message.id);
      if (!entry) return;
      pending.delete(message.id);
      if (message.error) entry.rej(new Error(message.error.message));
      else entry.res(message.result);
    });
    socket.addEventListener("error", () => {
      const error = new Error("CDP websocket error");
      failAll(error);
      if (!opened) reject(error);
    });
    // 对端关闭时把未完成的请求全部拒绝：否则 `await client.send(...)` 没有结果可等，
    // `finally` 不执行、进程不退出。
    socket.addEventListener("close", () => {
      closed = true;
      const error = new Error(CLOSED_ERROR_MESSAGE);
      failAll(error);
      if (!opened) reject(error);
    });
  });
}

export async function evaluate(client, expression) {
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

/**
 * 把真实指针移到目标元素中心，使 `:hover` / `:focus-within` 等状态生效后再读计算样式。
 *
 * 使用 `Input.dispatchMouseEvent` 发送真实指针事件以触发 `:hover` /
 * `:has(:focus-visible)` 伪类；`element.dispatchEvent(new MouseEvent(...))`
 * 不属于真实指针事件。
 * `scrollIntoView` 默认关闭，供需要先把元素滚入视口的调用方按需开启。
 */
export async function hoverElement(
  client,
  selector,
  { scrollIntoView = false, beforeMoveDelay = 0, afterMoveDelay = 250 } = {},
) {
  await client.send("DOM.enable");
  if (scrollIntoView) {
    await evaluate(
      client,
      `(() => { const el = document.querySelector(${JSON.stringify(selector)}); if (!el) return false; el.scrollIntoView({ block: "center", inline: "center" }); return true; })()`,
    );
    if (beforeMoveDelay > 0) await delay(beforeMoveDelay);
  }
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
  if (afterMoveDelay > 0) await delay(afterMoveDelay);
}
