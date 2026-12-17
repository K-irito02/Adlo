/**
 * Adlo Plugin Spec (APS) 0.1 —— 插件侧的公开表面。
 *
 * 本文件只依赖标准 Web 平台类型，不引用 Adlo 应用代码。
 * 宿主侧对照实现见 `adlo/frontend/src/shared/ipc/plugin.ts` 与 `plugin-bus.ts`
 * （规范真源是 `docs/plugin-spec/SPEC.md`；本文件与它冲突时以规范为准）。
 */

/** 总线协议版本；宿主与插件据此判断兼容。 */
export const PLUGIN_BUS_VERSION = 1;

/** 当前规范标识；`adlo-plugin.json` 的 `spec` 字段只接受它。 */
export const SUPPORTED_SPEC = "adlo-plugin/0.1";

/** 稳定能力 ID 集（0.x 期间只增不改）。 */
export const CAPABILITY_IDS = {
  panelUi: "panel.ui",
  storage: "plugin.storage",
  contentScript: "browser.contentScript",
} as const;

export type CapabilityId = (typeof CAPABILITY_IDS)[keyof typeof CAPABILITY_IDS];

/** 持久化生命周期状态；运行态（running / error）由宿主派生，不落库。 */
export type PluginStatus = "enabled" | "stopped" | "disabled";

/** 宿主对一次能力调用的统一结果。 */
export interface BusResult<T> {
  ok: boolean;
  data?: T;
  error?: { code: string; message: string };
}

/** 总线信封：插件发送的请求。 */
export interface BusRequest {
  kind: "request";
  id: string;
  method: string;
  params?: unknown;
}

/** 总线信封：宿主返回的应答。 */
export interface BusResponse {
  kind: "response";
  id: string;
  ok: boolean;
  data?: unknown;
  error?: { code: string; message: string };
}

/**
 * 内置翻译插件 id（与宿主 `adl-server::builtin_plugins::TRANSLATE_PLUGIN_ID`
 * 及 `frontend/src/shared/ipc/plugin-bus.ts` 一致）。
 */
export const BUILTIN_TRANSLATE_PLUGIN_ID = "adlo.builtin.translate";

/**
 * 总线方法 → 必需能力的映射表（插件侧 SDK 视图）。
 *
 * 宿主侧对应表是 `adlo/frontend/src/shared/ipc/plugin-bus.ts` 的
 * `PLUGIN_BUS_METHOD_POLICIES`；两边的能力映射由 parity 测试锁定。
 * `null` 表示无需授权。`translate.*` 另有插件身份限制，见
 * `PLUGIN_BUS_PLUGIN_ID_RESTRICTIONS`。
 */
export const PLUGIN_BUS_CAPABILITIES: Readonly<
  Record<string, CapabilityId | null>
> = {
  "host.info": null,
  "plugin.storage.get": CAPABILITY_IDS.storage,
  "plugin.storage.set": CAPABILITY_IDS.storage,
  "plugin.storage.delete": CAPABILITY_IDS.storage,
  "browser.inject": CAPABILITY_IDS.contentScript,
  "translate.status": CAPABILITY_IDS.panelUi,
  "translate.install": CAPABILITY_IDS.panelUi,
  "translate.uninstall": CAPABILITY_IDS.panelUi,
};

/**
 * 总线方法 → 仅限该插件身份调用的映射（插件侧 SDK 视图）。
 *
 * 宿主侧 `PLUGIN_BUS_METHOD_POLICIES` 的 `pluginId` 字段与这里由 parity 测试
 * 逐项锁定。`translate.*` 管理共享翻译模型，除声明 `panel.ui` 外还只允许内置
 * 翻译插件调用；其它插件即使持有 `panel.ui` 也会被宿主以
 * `PLUGIN_CAPABILITY_DENIED` 拒绝。
 */
export const PLUGIN_BUS_PLUGIN_ID_RESTRICTIONS: Readonly<
  Record<string, string>
> = {
  "translate.status": BUILTIN_TRANSLATE_PLUGIN_ID,
  "translate.install": BUILTIN_TRANSLATE_PLUGIN_ID,
  "translate.uninstall": BUILTIN_TRANSLATE_PLUGIN_ID,
};

/** 总线方法到必需能力的映射；`null` 表示无需授权或未知方法。 */
export function requiredCapability(method: string): string | null {
  if (!Object.hasOwn(PLUGIN_BUS_CAPABILITIES, method)) {
    return null;
  }
  return PLUGIN_BUS_CAPABILITIES[method] ?? null;
}

/** `host.info` 的应答形状。 */
export interface HostInfo {
  busVersion: number;
  pluginId: string;
  version: string;
  grants: string[];
}

/**
 * 清单的运行时形状（已校验）。
 *
 * 与规范 §3 的字段集一一对应；`capabilities` 保留原始声明以便插件自查作用域。
 */
export interface PluginManifest {
  spec: string;
  id: string;
  name: string;
  version: string;
  entry?: { panel: string };
  capabilities: ManifestCapability[];
  icon?: string;
  minHost?: string;
}

export type ManifestCapability =
  | { id: "panel.ui" }
  | { id: "plugin.storage"; quotaKb?: number }
  | {
      id: "browser.contentScript";
      matches: string[];
      js: string;
      css?: string;
    };

/** 清单校验失败时的稳定错误码（与规范 §10 一致）。 */
export type ManifestErrorCode = "INVALID_INPUT";

export interface ManifestValidation {
  ok: boolean;
  manifest?: PluginManifest;
  error?: { code: ManifestErrorCode; message: string };
}

const ID_PATTERN = /^[a-z0-9.-]+$/;
const SAFE_REL_PATTERN = /^[A-Za-z0-9._-]+(?:\/[A-Za-z0-9._-]+)*$/;
const SEMVER_PATTERN =
  /^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/;

const KNOWN_FIELDS = new Set([
  "spec",
  "id",
  "name",
  "version",
  "entry",
  "capabilities",
  "icon",
  "minHost",
]);

const KNOWN_CAPABILITY_FIELDS: Record<CapabilityId, Set<string>> = {
  "panel.ui": new Set(["id"]),
  "plugin.storage": new Set(["id", "quotaKb"]),
  "browser.contentScript": new Set(["id", "matches", "js", "css"]),
};

function invalid(message: string): ManifestValidation {
  return { ok: false, error: { code: "INVALID_INPUT", message } };
}

/** 相对路径校验（规范 §3.2）：正斜杠、无 `..`/`.` 段、非绝对、长度 ≤ 256。 */
export function isSafeRelativePath(value: string): boolean {
  if (value.length === 0 || value.length > 256) {
    return false;
  }
  if (value.includes("\\") || value.includes(":")) {
    return false;
  }
  if (!SAFE_REL_PATTERN.test(value)) {
    return false;
  }
  return value
    .split("/")
    .every((segment) => segment !== "" && segment !== "." && segment !== "..");
}

/**
 * 校验一份 `adlo-plugin.json`（纯函数，无 IO）。
 *
 * 与参考内核同口径：未知字段整份拒绝、能力 ID 未知即拒绝、同一能力不得重复、
 * `panel.ui` 与 `entry.panel` 必须成对、`browser.contentScript` 必须有 `matches` 与 `js`。
 * 文件是否存在、图标体积等需要读盘的条件由宿主在安装时另行校验。
 */
export function validateManifest(raw: unknown): ManifestValidation {
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) {
    return invalid("清单必须是 JSON 对象");
  }
  const record = raw as Record<string, unknown>;

  for (const key of Object.keys(record)) {
    if (!KNOWN_FIELDS.has(key)) {
      return invalid(`未知清单字段 ${key}`);
    }
  }

  if (record.spec !== SUPPORTED_SPEC) {
    return invalid(`规范标识必须是 ${SUPPORTED_SPEC}`);
  }
  if (typeof record.id !== "string" || !isValidPluginId(record.id)) {
    return invalid(
      "插件标识必须是反向域名形式（[a-z0-9.-]，3–96，含至少一个点）",
    );
  }
  if (typeof record.name !== "string" || record.name.trim().length === 0) {
    return invalid("插件名称不能为空");
  }
  if (
    record.name.trim().length > 64 ||
    /[\u0000-\u001f\u007f]/.test(record.name)
  ) {
    return invalid("插件名称不得超过 64 字符且不含控制字符");
  }
  if (
    typeof record.version !== "string" ||
    !SEMVER_PATTERN.test(record.version)
  ) {
    return invalid("版本必须是严格 semver");
  }

  let entry: { panel: string } | undefined;
  if (record.entry !== undefined) {
    const rawEntry = record.entry;
    if (typeof rawEntry !== "object" || rawEntry === null) {
      return invalid("entry 必须是对象");
    }
    for (const key of Object.keys(rawEntry)) {
      if (key !== "panel") {
        return invalid(`entry 含未知字段 ${key}`);
      }
    }
    const panel = (rawEntry as { panel?: unknown }).panel;
    if (typeof panel !== "string" || !isSafeRelativePath(panel)) {
      return invalid("entry.panel 必须是合法的相对路径");
    }
    entry = { panel };
  }

  let icon: string | undefined;
  if (record.icon !== undefined) {
    if (typeof record.icon !== "string" || !isSafeRelativePath(record.icon)) {
      return invalid("icon 必须是合法的相对路径");
    }
    if (!/\.(png|svg)$/i.test(record.icon)) {
      return invalid("icon 只支持 .png 或 .svg");
    }
    icon = record.icon;
  }

  let minHost: string | undefined;
  if (record.minHost !== undefined) {
    if (
      typeof record.minHost !== "string" ||
      !SEMVER_PATTERN.test(record.minHost)
    ) {
      return invalid("minHost 必须是严格 semver");
    }
    minHost = record.minHost;
  }

  const parsed = parseCapabilities(record.capabilities);
  if (!parsed.ok) {
    return invalid(parsed.message);
  }
  const declaresPanel = parsed.capabilities.some(
    (capability) => capability.id === "panel.ui",
  );
  if (declaresPanel !== (entry !== undefined)) {
    return invalid("panel.ui 与 entry.panel 必须成对出现");
  }

  return {
    ok: true,
    manifest: {
      spec: SUPPORTED_SPEC,
      id: record.id,
      name: record.name,
      version: record.version,
      entry,
      capabilities: parsed.capabilities,
      icon,
      minHost,
    },
  };
}

function isValidPluginId(id: string): boolean {
  if (id.length < 3 || id.length > 96) {
    return false;
  }
  if (id.startsWith(".") || id.endsWith(".") || id.includes("..")) {
    return false;
  }
  if (!id.includes(".")) {
    return false;
  }
  return ID_PATTERN.test(id);
}

function parseCapabilities(
  raw: unknown,
):
  | { ok: true; capabilities: ManifestCapability[] }
  | { ok: false; message: string } {
  if (raw === undefined) {
    return { ok: true, capabilities: [] };
  }
  if (!Array.isArray(raw)) {
    return { ok: false, message: "capabilities 必须是数组" };
  }
  const capabilities: ManifestCapability[] = [];
  const seen = new Set<string>();
  for (const item of raw) {
    if (typeof item !== "object" || item === null || Array.isArray(item)) {
      return { ok: false, message: "能力声明必须是对象" };
    }
    const record = item as Record<string, unknown>;
    const id = record.id;
    // 必须走自有属性判定：`id in KNOWN_CAPABILITY_FIELDS` 会把原型链上的
    // `constructor` / `toString` 当成已知能力，随后按其取值的 `.has()` 直接抛
    // TypeError（而不是返回可读的校验错误）。
    if (typeof id !== "string" || !Object.hasOwn(KNOWN_CAPABILITY_FIELDS, id)) {
      return { ok: false, message: `未知能力 ${String(id)}` };
    }
    if (seen.has(id)) {
      return { ok: false, message: `能力 ${id} 重复声明` };
    }
    seen.add(id);
    const allowed = KNOWN_CAPABILITY_FIELDS[id as CapabilityId];
    for (const key of Object.keys(record)) {
      if (!allowed.has(key)) {
        return { ok: false, message: `能力 ${id} 不接受字段 ${key}` };
      }
    }
    if (id === "panel.ui") {
      capabilities.push({ id: "panel.ui" });
      continue;
    }
    if (id === "plugin.storage") {
      const quota = record.quotaKb;
      if (quota === undefined) {
        capabilities.push({ id: "plugin.storage" });
        continue;
      }
      if (
        typeof quota !== "number" ||
        !Number.isInteger(quota) ||
        quota < 1 ||
        quota > 1_048_576
      ) {
        return {
          ok: false,
          message: "plugin.storage 的 quotaKb 只接受 1–1048576",
        };
      }
      capabilities.push({ id: "plugin.storage", quotaKb: quota });
      continue;
    }
    // browser.contentScript
    const matches = record.matches;
    const js = record.js;
    const css = record.css;
    if (!Array.isArray(matches) || matches.length === 0) {
      return {
        ok: false,
        message: "browser.contentScript 至少需要一条 matches",
      };
    }
    if (
      !matches.every(
        (pattern) => typeof pattern === "string" && pattern.length > 0,
      )
    ) {
      return { ok: false, message: "matches 必须是非空字符串数组" };
    }
    if (typeof js !== "string" || !isSafeRelativePath(js)) {
      return {
        ok: false,
        message: "browser.contentScript 的 js 必须是合法的相对路径",
      };
    }
    if (
      css !== undefined &&
      (typeof css !== "string" || !isSafeRelativePath(css))
    ) {
      return {
        ok: false,
        message: "browser.contentScript 的 css 必须是合法的相对路径",
      };
    }
    capabilities.push({
      id: "browser.contentScript",
      matches: matches as string[],
      js,
      css: css as string | undefined,
    });
  }
  return { ok: true, capabilities };
}
