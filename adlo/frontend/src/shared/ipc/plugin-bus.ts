/**
 * 插件面板的类型化消息总线（宿主侧协议）。
 *
 * 方向：插件 iframe → `window.postMessage` → 宿主校验来源/授权 → 回复。
 * 约束：插件文档运行在 `sandbox="allow-scripts"` 的 opaque origin 里，拿不到宿主
 * 全局对象；当前实现对每条请求按 `method → 必需能力` 做一次判定，未授权时返回
 * `PLUGIN_CAPABILITY_DENIED`。
 */

export const PLUGIN_BUS_VERSION = 1;

export interface PluginBusContext {
  pluginId: string;
  version: string;
  /** 当前已授权能力 ID。 */
  grants: string[];
}

export interface PluginBusRequest {
  kind: 'request';
  id: string;
  method: string;
  params?: unknown;
}

export interface PluginBusResponse {
  kind: 'response';
  id: string;
  ok: boolean;
  data?: unknown;
  error?: { code: string; message: string };
}

/** 方法到必需能力的映射；`null` 表示无需授权（只读宿主信息）。 */
export function requiredCapability(method: string): string | null {
  switch (method) {
    case 'plugin.storage.get':
    case 'plugin.storage.set':
      return 'plugin.storage';
    case 'browser.inject':
      return 'browser.contentScript';
    default:
      return null;
  }
}

function isRequest(payload: unknown): payload is PluginBusRequest {
  if (typeof payload !== 'object' || payload === null) {
    return false;
  }
  const candidate = payload as Partial<PluginBusRequest>;
  return (
    candidate.kind === 'request' &&
    typeof candidate.id === 'string' &&
    candidate.id.length > 0 &&
    typeof candidate.method === 'string' &&
    candidate.method.length > 0
  );
}

function success(id: string, data: unknown): PluginBusResponse {
  return { kind: 'response', id, ok: true, data };
}

function failure(id: string, code: string, message: string): PluginBusResponse {
  return { kind: 'response', id, ok: false, error: { code, message } };
}

/**
 * 处理一条来自插件 iframe 的请求。
 *
 * 返回 `null` 表示这条消息不是本协议请求，调用方应直接忽略（例如别的 iframe 或
 * 宿主的内部消息）。
 */
export function handlePluginBusRequest(
  context: PluginBusContext,
  payload: unknown,
): PluginBusResponse | null {
  if (!isRequest(payload)) {
    return null;
  }
  const { id, method } = payload;

  const required = requiredCapability(method);
  if (required !== null && !context.grants.includes(required)) {
    return failure(
      id,
      'PLUGIN_CAPABILITY_DENIED',
      `插件 ${context.pluginId} 未授权能力 ${required}`,
    );
  }

  switch (method) {
    case 'host.info':
      return success(id, {
        busVersion: PLUGIN_BUS_VERSION,
        pluginId: context.pluginId,
        version: context.version,
        grants: context.grants,
      });
    case 'plugin.storage.get':
    case 'plugin.storage.set':
    case 'browser.inject':
      // 授权已通过，但对应能力尚未在本阶段落地：明确回 NOT_SUPPORTED，不伪造结果。
      return failure(id, 'NOT_SUPPORTED', '该能力尚未在当前宿主版本提供');
    default:
      return failure(id, 'PLUGIN_METHOD_UNKNOWN', `未知的插件方法 ${method}`);
  }
}
