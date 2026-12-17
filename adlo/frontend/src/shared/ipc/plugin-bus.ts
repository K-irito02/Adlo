/**
 * 插件面板的类型化消息总线（宿主侧协议）。
 *
 * 方向：插件 iframe → `window.postMessage` → 宿主校验来源/授权 → 回复。
 * 约束：插件文档运行在 `sandbox="allow-scripts"` 的 opaque origin 里，拿不到宿主
 * 全局对象；当前实现对每条请求按 `method → 必需能力` 做一次判定，未授权时返回
 * `PLUGIN_CAPABILITY_DENIED`。
 *
 * 能力落地：`plugin.storage.*` 交给宿主桥接（`/plugin/storage/*`），由内核按
 * 插件身份过滤命名空间；`browser.inject` 在桌面走 WebView 注入，浏览器模式回
 * `NOT_SUPPORTED`。
 *
 * 响应消息是给插件开发者看的诊断文本（宿主界面按 `error.code` 决定展示），
 * 与httpBridge / mock 同用英文，不进 i18n 字典。
 */

import type { IpcResult } from '@adlo/kernel';
import type { InjectionReport } from './plugin';

export const PLUGIN_BUS_VERSION = 1;

/** 内置翻译插件 id，与 `adl_server::builtin_plugins::TRANSLATE_PLUGIN_ID` 一致。 */
const BUILTIN_TRANSLATE_PLUGIN_ID = 'adlo.builtin.translate';

/** 存储键上限，与内核 `storage::KEY_MAX_BYTES` 一致（超限由内核再拒一次）。 */
const KEY_MAX_BYTES = 256;

/** 键不合规时的统一响应文案（`plugin.storage.*` 三个方法共用）。 */
const INVALID_KEY_MESSAGE = 'storage key must be a non-empty string of at most 256 bytes';

/** 翻译语言对参数不合规时的响应文案（install / uninstall 共用）。 */
const INVALID_PACK_PARAMS_MESSAGE =
  'translation pack requires explicit non-empty source and target strings';

export interface PluginBusContext {
  pluginId: string;
  version: string;
  /** 当前已授权能力 ID。 */
  grants: string[];
}

/** 总线需要的宿主能力；由调用方注入，测试可替换为内存实现。 */
export interface PluginBusHost {
  readStorage(pluginId: string, key: string): Promise<IpcResult<string | null>>;
  writeStorage(pluginId: string, key: string, value: string): Promise<IpcResult<void>>;
  deleteStorage(pluginId: string, key: string): Promise<IpcResult<boolean>>;
  /** 把插件的声明式脚本注入当前活动标签页；浏览器模式回 `NOT_SUPPORTED`。 */
  injectContent(pluginId: string): Promise<IpcResult<InjectionReport>>;
  /**
   * 翻译能力代理。仅限内置翻译插件（见 `BUILTIN_TRANSLATE_PLUGIN_ID`）调用。
   *
   * 为什么走总线而不是让面板直接调 `window.digitalLife`：插件面板运行在
   * `sandbox="allow-scripts"` 的 opaque origin 里，拿不到宿主全局对象。
   */
  translate?: {
    status(): Promise<IpcResult<unknown>>;
    install(source: string, target: string): Promise<IpcResult<unknown>>;
    uninstall(source: string, target: string): Promise<IpcResult<unknown>>;
  };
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

/** 一条总线方法的授权策略：必需能力 + 可选的插件身份限制。 */
interface PluginBusMethodPolicy {
  /** 必需能力 ID；`null` 表示无需授权。 */
  readonly capability: string | null;
  /** 仅该插件身份可调用；缺省表示任何已获能力的插件均可。 */
  readonly pluginId?: string;
}

/**
 * 总线方法 → 必需能力 / 身份限制的映射表（宿主侧）。
 *
 * 插件侧 SDK 的 `requiredCapability` 与这里的 `capability` 保持一致
 * （由 `packages/plugin-sdk/test/capability-parity.test.mjs` 锁定）。
 * `translate.*` 管理共享翻译模型，除 `panel.ui` 外还限定内置翻译插件身份，
 * 避免任意面板插件触发模型下载/删除。
 */
export const PLUGIN_BUS_METHOD_POLICIES: Readonly<Record<string, PluginBusMethodPolicy>> = {
  'host.info': { capability: null },
  'plugin.storage.get': { capability: 'plugin.storage' },
  'plugin.storage.set': { capability: 'plugin.storage' },
  'plugin.storage.delete': { capability: 'plugin.storage' },
  'browser.inject': { capability: 'browser.contentScript' },
  'translate.status': { capability: 'panel.ui', pluginId: BUILTIN_TRANSLATE_PLUGIN_ID },
  'translate.install': { capability: 'panel.ui', pluginId: BUILTIN_TRANSLATE_PLUGIN_ID },
  'translate.uninstall': { capability: 'panel.ui', pluginId: BUILTIN_TRANSLATE_PLUGIN_ID },
};

function policyFor(method: string): PluginBusMethodPolicy | null {
  // 方法名来自消息载荷，这里用自有属性判定，避免 `constructor` / `__proto__`
  // 命中原型链上的对象。
  return Object.hasOwn(PLUGIN_BUS_METHOD_POLICIES, method)
    ? PLUGIN_BUS_METHOD_POLICIES[method]
    : null;
}

/** 方法到必需能力的映射；`null` 表示无需授权或未知方法。 */
export function requiredCapability(method: string): string | null {
  return policyFor(method)?.capability ?? null;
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

/** 读参数里的键；类型不对或超长时返回 `null`（调用方回 `PLUGIN_BAD_PARAMS`）。 */
function readKey(params: unknown): string | null {
  if (typeof params !== 'object' || params === null) {
    return null;
  }
  const key = (params as { key?: unknown }).key;
  if (typeof key !== 'string' || key.trim().length === 0) {
    return null;
  }
  if (new TextEncoder().encode(key).length > KEY_MAX_BYTES) {
    return null;
  }
  // 与内核 `validate_key` 保持一致：控制字符（C0 与 C1，含 DEL）都不进入存储层。
  const hasControl = [...key].some((char) => {
    const code = char.codePointAt(0) ?? 0;
    return code < 0x20 || (code >= 0x7f && code <= 0x9f);
  });
  if (hasControl) {
    return null;
  }
  return key;
}

/** 逐项转成插件可见的响应；把宿主侧的授权错误收敛成总线自己的错误码。 */
function fromResult<T>(id: string, result: IpcResult<T>, pick: (data: T) => unknown) {
  if (!result.ok) {
    const code =
      result.error.code === 'APPROVAL_REQUIRED' ? 'PLUGIN_CAPABILITY_DENIED' : result.error.code;
    return failure(id, code, result.error.message);
  }
  return success(id, pick(result.data));
}

/**
 * 调宿主并转成响应；宿主桥接本身抛错时回 `PLUGIN_HOST_ERROR`。
 *
 * 总线上不允许出现未处理的拒绝：请求方拿不到响应就会永久等待，且宿主会留下
 * 一条无人处理的 Promise 拒绝。
 */
async function forward<T>(
  id: string,
  call: () => Promise<IpcResult<T>>,
  pick: (data: T) => unknown,
): Promise<PluginBusResponse> {
  let result: IpcResult<T>;
  try {
    result = await call();
  } catch (error) {
    return failure(
      id,
      'PLUGIN_HOST_ERROR',
      error instanceof Error ? error.message : 'host call failed',
    );
  }
  return fromResult(id, result, pick);
}

/**
 * 处理一条来自插件 iframe 的请求。
 *
 * 返回 `null` 表示这条消息不是本协议请求，调用方应直接忽略（例如别的 iframe 或
 * 宿主的内部消息）。
 */
export async function handlePluginBusRequest(
  context: PluginBusContext,
  payload: unknown,
  host: PluginBusHost,
): Promise<PluginBusResponse | null> {
  if (!isRequest(payload)) {
    return null;
  }
  const { id, method, params } = payload;

  const policy = policyFor(method);
  const required = policy?.capability ?? null;
  if (required !== null && !context.grants.includes(required)) {
    return failure(
      id,
      'PLUGIN_CAPABILITY_DENIED',
      `plugin ${context.pluginId} has not been granted capability ${required}`,
    );
  }
  if (policy?.pluginId !== undefined && context.pluginId !== policy.pluginId) {
    return failure(
      id,
      'PLUGIN_CAPABILITY_DENIED',
      `method ${method} is reserved for plugin ${policy.pluginId}`,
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
    case 'plugin.storage.get': {
      const key = readKey(params);
      if (key === null) {
        return failure(id, 'PLUGIN_BAD_PARAMS', INVALID_KEY_MESSAGE);
      }
      return forward(
        id,
        () => host.readStorage(context.pluginId, key),
        (value) => ({ value }),
      );
    }
    case 'plugin.storage.set': {
      const key = readKey(params);
      const value = (params as { value?: unknown } | null)?.value;
      if (key === null || typeof value !== 'string') {
        return failure(
          id,
          'PLUGIN_BAD_PARAMS',
          'writing requires a non-empty key and a string value',
        );
      }
      return forward(
        id,
        () => host.writeStorage(context.pluginId, key, value),
        () => ({}),
      );
    }
    case 'plugin.storage.delete': {
      const key = readKey(params);
      if (key === null) {
        return failure(id, 'PLUGIN_BAD_PARAMS', INVALID_KEY_MESSAGE);
      }
      return forward(
        id,
        () => host.deleteStorage(context.pluginId, key),
        (deleted) => ({
          deleted,
        }),
      );
    }
    case 'browser.inject':
      // 注入内容来自清单声明，插件不能在运行时传代码；返回注入结果或明确原因。
      return forward(
        id,
        () => host.injectContent(context.pluginId),
        (report) => ({
          dispatched: report.dispatched,
          skipped: report.skipped,
          url: report.url,
        }),
      );
    // ── 翻译能力（仅翻译类插件使用）─────────────────────────────────
    //
    // 模型不随安装包分发，必须由用户显式触发下载；下载入口就在翻译插件的
    // 主内容区（面板）。面板拿不到宿主全局对象，所以这些方法经总线转发。
    case 'translate.status': {
      const proxy = host.translate;
      if (!proxy) {
        return failure(id, 'PLUGIN_CAPABILITY_DENIED', 'host does not expose translation');
      }
      return forward(
        id,
        () => proxy.status(),
        (data) => data,
      );
    }
    case 'translate.install': {
      const proxy = host.translate;
      if (!proxy) {
        return failure(id, 'PLUGIN_CAPABILITY_DENIED', 'host does not expose translation');
      }
      const target = readPackParams(params);
      if (target === null) {
        return failure(id, 'PLUGIN_BAD_PARAMS', INVALID_PACK_PARAMS_MESSAGE);
      }
      return forward(
        id,
        () => proxy.install(target.source, target.target),
        (data) => data,
      );
    }
    case 'translate.uninstall': {
      const proxy = host.translate;
      if (!proxy) {
        return failure(id, 'PLUGIN_CAPABILITY_DENIED', 'host does not expose translation');
      }
      const target = readPackParams(params);
      if (target === null) {
        return failure(id, 'PLUGIN_BAD_PARAMS', INVALID_PACK_PARAMS_MESSAGE);
      }
      return forward(
        id,
        () => proxy.uninstall(target.source, target.target),
        (data) => data,
      );
    }
    default:
      return failure(id, 'PLUGIN_METHOD_UNKNOWN', `unknown plugin bus method ${method}`);
  }
}

/**
 * 校验显式 `{ source, target }` 语言对参数。
 *
 * 缺失、非对象、非字符串、空白/控制字符或非精确值都按 `null` 处理，
 * 由调用方回 `PLUGIN_BAD_PARAMS`；不再回落到任何默认语言对。
 */
function readPackParams(raw: unknown): { source: string; target: string } | null {
  if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) {
    return null;
  }
  const record = raw as Record<string, unknown>;
  if (!Object.hasOwn(record, 'source') || !Object.hasOwn(record, 'target')) {
    return null;
  }
  const source = readPackCode(record.source);
  const target = readPackCode(record.target);
  if (source === null || target === null) {
    return null;
  }
  return { source, target };
}

/** 语言对代码：非空、≤ 64 字符、无空白与控制字符。 */
function readPackCode(value: unknown): string | null {
  if (typeof value !== 'string' || value.length === 0 || value.length > 64) {
    return null;
  }
  if (/\s/.test(value)) {
    return null;
  }
  const hasControl = [...value].some((char) => {
    const code = char.codePointAt(0) ?? 0;
    return code < 0x20 || (code >= 0x7f && code <= 0x9f);
  });
  if (hasControl) {
    return null;
  }
  return value;
}
