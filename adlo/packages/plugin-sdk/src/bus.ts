/**
 * 插件侧消息总线客户端。
 *
 * 插件面板文档运行在不带 `allow-same-origin` 的沙箱 iframe 里，拿不到宿主全局对象；
 * 本客户端按规范约定的通道 `postMessage` 收发。职责：
 * 1. 生成请求 id 并登记 Promise；
 * 2. 只接受 `event.source === window.parent` 且 `event.origin === 'null'`（opaque origin）
 *    的应答；
 * 3. 宿主侧抛错时以稳定错误码拒绝，不静默挂起。
 */

import {
  PLUGIN_BUS_VERSION,
  type BusRequest,
  type BusResponse,
  type HostInfo,
} from "./manifest.ts";

/** 总线错误：`code` 是宿主给出的稳定错误码。 */
export class PluginBusError extends Error {
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.name = "PluginBusError";
    this.code = code;
  }
}

interface Pending {
  resolve: (data: unknown) => void;
  reject: (error: PluginBusError) => void;
}

export interface PluginBusClientOptions {
  /** 回复超时（毫秒）；超时按 `PLUGIN_BUS_TIMEOUT` 拒绝，避免永久挂起。 */
  timeoutMs?: number;
  /** 自定义 id 生成（测试用）。 */
  createId?: () => string;
}

export interface PluginBusClient {
  /** 总线协议版本。 */
  readonly busVersion: number;
  /** 调一个总线方法；未授权/参数错误/方法未知都以 `PluginBusError` 拒绝。 */
  call<T = unknown>(method: string, params?: unknown): Promise<T>;
  /** 读宿主信息（无需授权）。 */
  hostInfo(): Promise<HostInfo>;
  /** 停止监听并拒绝所有未完成的请求。 */
  dispose(): void;
}

let sequence = 0;

function defaultCreateId(): string {
  sequence += 1;
  return `adl-${Date.now().toString(36)}-${sequence}`;
}

/** 创建一个总线客户端；同一文档只需一个。 */
export function createPluginBusClient(
  options: PluginBusClientOptions = {},
): PluginBusClient {
  const timeoutMs = options.timeoutMs ?? 15_000;
  const createId = options.createId ?? defaultCreateId;
  const pending = new Map<string, Pending>();
  const timers = new Map<string, ReturnType<typeof setTimeout>>();
  let disposed = false;

  const settle = (id: string, action: (entry: Pending) => void): void => {
    const entry = pending.get(id);
    const timer = timers.get(id);
    if (timer !== undefined) {
      clearTimeout(timer);
      timers.delete(id);
    }
    if (!entry) {
      return;
    }
    pending.delete(id);
    action(entry);
  };

  const handleMessage = (event: MessageEvent): void => {
    // 沙箱 iframe 的 origin 序列化为 "null"；其余来源在此被拒。
    if (event.origin !== "null" || event.source !== window.parent) {
      return;
    }
    const payload = event.data as Partial<BusResponse> | null;
    if (
      !payload ||
      payload.kind !== "response" ||
      typeof payload.id !== "string"
    ) {
      return;
    }
    settle(payload.id, (entry) => {
      if (payload.ok) {
        entry.resolve(payload.data);
        return;
      }
      entry.reject(
        new PluginBusError(
          payload.error?.code ?? "PLUGIN_HOST_ERROR",
          payload.error?.message ?? "宿主返回失败",
        ),
      );
    });
  };

  if (typeof window !== "undefined") {
    window.addEventListener("message", handleMessage);
  }

  const call = <T = unknown>(method: string, params?: unknown): Promise<T> => {
    if (disposed) {
      return Promise.reject(
        new PluginBusError("PLUGIN_BUS_DISPOSED", "总线已释放"),
      );
    }
    const id = createId();
    const request: BusRequest = { kind: "request", id, method, params };
    return new Promise<T>((resolve, reject) => {
      pending.set(id, { resolve: resolve as (data: unknown) => void, reject });
      if (timeoutMs > 0) {
        timers.set(
          id,
          setTimeout(() => {
            settle(id, (entry) =>
              entry.reject(
                new PluginBusError(
                  "PLUGIN_BUS_TIMEOUT",
                  `总线方法 ${method} 超时`,
                ),
              ),
            );
          }, timeoutMs),
        );
      }
      try {
        window.parent.postMessage(request, "*");
      } catch (error) {
        settle(id, (entry) =>
          entry.reject(
            new PluginBusError(
              "PLUGIN_BUS_POST_FAILED",
              error instanceof Error ? error.message : "postMessage 失败",
            ),
          ),
        );
      }
    });
  };

  return {
    busVersion: PLUGIN_BUS_VERSION,
    call,
    hostInfo: () => call<HostInfo>("host.info"),
    dispose: () => {
      disposed = true;
      if (typeof window !== "undefined") {
        window.removeEventListener("message", handleMessage);
      }
      for (const id of [...pending.keys()]) {
        settle(id, (entry) =>
          entry.reject(new PluginBusError("PLUGIN_BUS_DISPOSED", "总线已释放")),
        );
      }
      for (const timer of timers.values()) {
        clearTimeout(timer);
      }
      timers.clear();
    },
  };
}
