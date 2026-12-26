import type { IpcResult } from '@adlo/kernel';

export type { IpcResult };

/** 插件生命周期状态；运行态（running / error）由宿主派生，不入库。 */
type PluginStatus = 'enabled' | 'stopped' | 'disabled';

/** 插件界面承载面：中栏（翻译等主视图）或右侧面板。 */
export type PluginSurface = 'center' | 'panel';

/**
 * 插件面板需要的摘要。字段须与 `adl-server` 的 `PluginSummary` 保持一致
 * （形状由代码审查核对；`plugin-parity.test.ts` 只锁四端 bridge 的方法集，
 * 不做字段形状断言）。
 */
export interface PluginSummary {
  id: string;
  name: string;
  version: string;
  status: PluginStatus;
  /**
   * 是否已了解该插件声明的能力集合。
   *
   * 导入与内置登记即视为已知情（内核写入 `consented = 1`），不再有单独的确认流程；
   * 能力是否可用由 `grants` 决定。
   */
  consented: boolean;
  /**
   * 出厂内置插件标记。
   *
   * 首次以普通导入方式装入**新** id 时为 `false`；已内置的插件走普通重导入
   * （版本升级 / 同 id 重装）会保留该标记——`upsert` 的冲突分支不更新此列。
   *
   * 前端面板在卸载后用它决定选中项的归宿（内置插件留墓碑、第三方回落空态），
   * 恢复入口本身走 `pluginBuiltins` 目录。它也是内核区分「出厂内置 / 用户导入」的
   * 真实状态，属于契约的一部分。
   */
  builtin: boolean;
  /** 已授权能力 ID。 */
  grants: string[];
  /** 清单声明的全部能力 ID。 */
  capabilities: string[];
  /** 清单声明的网页注入 origin 范围。 */
  origins: string[];
  /** 面板入口页（相对副本目录）；无面板 UI 时为 `null`。 */
  panelEntry: string | null;
  /**
   * 声明式图标（相对副本目录，`.png` / `.svg`，≤64KB）；缺省为 `null`，
   * 界面回落按插件 id 派生的兜底图标。
   *
   * 取 URL 用 `panelUrl(plugin.id, icon)`：两端的资源协议相同，不必新增方法。
   */
  icon: string | null;
  /**
   * 宿主副本目录（绝对路径）。
   *
   * 只给界面「打开插件目录」用：用户源目录只读，卸载也只删副本；运行期不读这个字段。
   */
  installDir: string;
  /**
   * 最近一次导入登记的时间戳（ISO 8601）。
   *
   * 版本升级或同 id 重导入会把 `upsert` 的冲突分支刷新为当次时间，
   * 因此它不表达「首次安装时间」。
   *
   * 前端当前无读取点；它作为登记行的契约字段随响应返回，保留是为了让 TS 类型
   * 与后端 serde 形状一致（删掉会让契约失真）。
   */
  installedAt: string;
}

/**
 * 内置插件目录的一行：宿主内嵌的出厂插件 + 当前登记 / 墓碑状态。
 *
 * `installed` 表示登记表里仍存在该插件；`dismissed` 表示用户卸载过它（墓碑），
 * 宿主启动时不再自动补登记，需用户显式「恢复」。
 */
export interface BuiltinPluginEntry {
  id: string;
  name: string;
  version: string;
  installed: boolean;
  dismissed: boolean;
}

/**
 * 一次标签页激活切换的结果。
 *
 * `plugins` 是该标签页此时处于激活状态的插件 id 全量列表，前端据此整表覆盖，
 * 避免逐个增量更新导致的漂移。其余字段由后端随响应返回，前端当前不读取
 * （保留以让 TS 类型与 serde 形状一致）。
 */
export interface ActivationReport {
  tabId: string;
  pluginId: string;
  active: boolean;
  /** 该标签页当前处于激活状态的插件 id 全量列表（前端据此整表覆盖）。 */
  plugins: string[];
}

/**
 * 内容脚本的一次注入结果。
 *
 * `dispatched` 是已把脚本派发给 WebView 的插件标识（`eval` 没有执行回执）；
 * `skipped` 给出未注入的插件与原因（`NOT_ENABLED` / `NOT_GRANTED` /
 * `ORIGIN_MISMATCH` / `SCRIPT_UNREADABLE` / `NOT_ACTIVATED` /
 * `PLUGIN_UNAVAILABLE`）。
 * `tabId` 由后端随响应返回，前端当前不读取。
 */
export interface InjectionReport {
  tabId: string;
  url: string;
  dispatched: string[];
  skipped: { id: string; reason: string }[];
}

/**
 * 插件能力在某个运行环境下的可用性。
 *
 * `available` 表示当前环境能真正提供该能力；不可用时 `reason` 是稳定字符串，
 * 由界面翻译成中英文案后展示，不静默失败。
 */
export type CapabilityUnavailableReason = 'NOT_SUPPORTED_IN_BROWSER';

/**
 * 能力的「一句话作用」：面板「权限」表里的一列，帮助用户判断是否该授权。
 *
 * 故意放在前端而不是清单里：清单由插件作者编写，让插件自己写界面文案等于把 UI
 * 质量交给第三方。这里是宿主对已知能力的解释——表里只放「能力 → i18n 键」的
 * 对应关系，具体文案留在两种语言的字典里，未知能力由调用方用兜底键。
 */
type CapabilityPurposeKey =
  | 'pluginCapabilityPurposePanelUi'
  | 'pluginCapabilityPurposeStorage'
  | 'pluginCapabilityPurposeContentScript';

const CAPABILITY_PURPOSE_KEYS: Record<string, CapabilityPurposeKey> = {
  'panel.ui': 'pluginCapabilityPurposePanelUi',
  'plugin.storage': 'pluginCapabilityPurposeStorage',
  'browser.contentScript': 'pluginCapabilityPurposeContentScript',
};

/**
 * 取能力的说明文案键；未知能力返回 `null`，由调用方改用兜底文案。
 *
 * 必须走 `Object.hasOwn`：能力 id 是外部字符串，`constructor` / `__proto__` /
 * `toString` 这类原型链键会取到函数或对象，既不满足返回类型，也会让调用方
 * `t[key]` 拿到 `undefined` 而渲染空白（兜底文案失效）。
 */
export function capabilityPurposeKey(id: string): CapabilityPurposeKey | null {
  return Object.hasOwn(CAPABILITY_PURPOSE_KEYS, id) ? CAPABILITY_PURPOSE_KEYS[id] : null;
}

export interface CapabilityAvailability {
  id: string;
  available: boolean;
  /** 不可用原因；可用时为 `null`。 */
  reason: CapabilityUnavailableReason | null;
}

/**
 * 把「能力 → 不可用原因」的判定投影成可用性列表。
 *
 * 判定来源是桥接层的同步方法 `capabilityUnsupportedReason`（各端按自身环境实现），
 * 消费端据此展示，不靠 `isTauriShell()` 自行推断——环境差异由四端实现表达。
 */
export function capabilityAvailability(
  capabilities: string[],
  unsupportedReason: (id: string) => CapabilityUnavailableReason | null,
): CapabilityAvailability[] {
  return capabilities.map((id) => {
    const reason = unsupportedReason(id);
    return { id, available: reason === null, reason };
  });
}

/**
 * 插件域桥接。
 *
 * 业务逻辑在 `adl-plugin` 内核里，桌面与浏览器模式都经 ad-server 的 `/plugin/*`
 * 路由访问（见 `adding-an-ipc-domain.md`）；目录选择仍由桌面壳的
 * `workspace.pickDirectory` 提供，浏览器模式没有等价入口。
 */
export interface PluginBridge {
  /**
   * 列出全部已登记插件。
   * @command GET /plugin/list
   * @see httpBridge.ts → plugin.list
   */
  list(): Promise<IpcResult<PluginSummary[]>>;

  /**
   * 从本地目录导入插件：复制副本、校验清单、登记。
   *
   * `sourcePath` 来自 `workspace.pickDirectory()`（桌面）；浏览器模式调用会得到
   * `NOT_SUPPORTED`，界面需据此禁用入口而不是伪装成功。
   * @command POST /plugin/import
   * @see httpBridge.ts → plugin.importFolder
   */
  importFolder(sourcePath: string): Promise<IpcResult<PluginSummary>>;

  /**
   * 变更生命周期状态；启用前内核会校验宿主副本存在。
   * @command POST /plugin/status
   * @see httpBridge.ts → plugin.setStatus
   */
  setStatus(id: string, status: PluginStatus): Promise<IpcResult<PluginSummary>>;

  /**
   * 写入授权集合（勾选即授权、取消即撤销，无二次确认）。
   * @command POST /plugin/grants
   * @see httpBridge.ts → plugin.setGrants
   */
  setGrants(id: string, grants: string[]): Promise<IpcResult<PluginSummary>>;

  /**
   * 卸载插件：删除登记项、授权、宿主副本与存储命名空间。
   *
   * 只删宿主副本，**不触碰用户源目录**；属于不可恢复操作，调用方应先让用户确认。
   * @command POST /plugin/uninstall
   * @see httpBridge.ts → plugin.uninstall
   */
  uninstall(id: string): Promise<IpcResult<void>>;

  /**
   * 读插件私有存储里的一个键；不存在时 `data` 为 `null`。
   *
   * `id` 由宿主从沙箱上下文填入，插件无法指定别人的命名空间。
   * @command POST /plugin/storage/get
   * @see httpBridge.ts → plugin.readStorage
   */
  readStorage(id: string, key: string): Promise<IpcResult<string | null>>;

  /**
   * 写入插件私有存储；超配额或未授权时不写入并返回明确错误。
   * @command POST /plugin/storage/set
   * @see httpBridge.ts → plugin.writeStorage
   */
  writeStorage(id: string, key: string, value: string): Promise<IpcResult<void>>;

  /**
   * 删除插件私有存储里的一个键；`data` 表示是否确有数据被删除。
   * @command POST /plugin/storage/delete
   * @see httpBridge.ts → plugin.deleteStorage
   */
  deleteStorage(id: string, key: string): Promise<IpcResult<boolean>>;

  /**
   * 清空该插件的全部私有存储键（「清空本插件数据」）。
   *
   * 保留登记项、授权与宿主副本，只把私有存储清空；`data` 是删除的行数。
   * 与逐键 `deleteStorage` 不同，这是显式用户意图，不看生命周期状态与存储授权。
   * @command POST /plugin/storage/clear
   * @see httpBridge.ts → plugin.clearStorage
   */
  clearStorage(id: string): Promise<IpcResult<number>>;

  /** 内置插件目录 + 当前登记 / 墓碑状态。 */
  listBuiltin(): Promise<IpcResult<BuiltinPluginEntry[]>>;

  /** 恢复被卸载的内置插件；非内置插件返回 NOT_FOUND。 */
  restore(id: string): Promise<IpcResult<PluginSummary>>;

  /** 切换某标签页对该插件的激活状态；浏览器模式返回 NOT_SUPPORTED。 */
  toggleActivation(
    pluginId: string,
    tabId: string,
    active: boolean,
  ): Promise<IpcResult<ActivationReport>>;

  /** 把该插件的最新配置推给指定标签页；浏览器模式返回 NOT_SUPPORTED。 */
  pushConfig(pluginId: string, tabId: string): Promise<IpcResult<void>>;

  /** 读某标签页当前激活的插件列表（渲染灰底用）；浏览器模式返回空数组。 */
  activePluginsForTab(tabId: string): Promise<IpcResult<string[]>>;

  /**
   * 把该插件声明的内容脚本注入指定浏览器标签页，返回可观测结果。
   *
   * 判定（启用 / 授权 / origin）在 ad-server 内核里完成；浏览器模式没有等价的
   * DOM 注入能力，直接返回 `NOT_SUPPORTED`，不伪造注入。
   * @see tauri-bridge/index.ts → plugin.injectContent（Tauri invoke）
   */
  injectContent(pluginId: string, tabId: string): Promise<IpcResult<InjectionReport>>;

  /**
   * 同步返回某能力在当前运行环境不可用的稳定原因；可用时为 `null`。
   *
   * 环境差异由四端实现表达（桌面全可用；浏览器模式 `browser.contentScript`
   * 不可用），消费端据此展示可用性，不靠 `isTauriShell()` 自行推断。
   * @see httpBridge.ts → plugin.capabilityUnsupportedReason
   * @see tauri-bridge/index.ts → plugin.capabilityUnsupportedReason（桌面覆盖为全可用）
   */
  capabilityUnsupportedReason(capabilityId: string): CapabilityUnavailableReason | null;

  /**
   * 面板入口的绝对 URL（同步返回，不发起请求）。
   *
   * 桌面端由 `plugin://` 协议提供，浏览器模式由 ad-server `/plugin-asset` 提供；
   * 该文档只允许加载在 `sandbox="allow-scripts"` 的 iframe 中（opaque origin）。
   * @see tauri-bridge/index.ts → plugin.panelUrl（`http://plugin.localhost`）
   * @see preview-bridge/index.ts → plugin.panelUrl（委托 http）
   */
  panelUrl(pluginId: string, entry: string): string;

  /**
   * 宿主本地插件规范的绝对路径（桌面壳能力；不存在则落盘后返回）。
   *
   * 规范正文在桌面端编译期嵌入二进制，写成 `<数据根>/docs/plugin-spec/SPEC.md`，
   * 用户可在资源管理器直接查看；界面用 `openFileOutsideWorkspaces` 在右侧文件面板打开。
   * 浏览器模式没有宿主文件系统，返回 `NOT_SUPPORTED`。
   * @command plugin_local_spec_doc
   * @see tauri-bridge/index.ts → plugin.localSpecDoc
   * @see mock/mock-plugin.ts → plugin.localSpecDoc
   * @see preview-bridge/index.ts → plugin.localSpecDoc
   */
  localSpecDoc(): Promise<IpcResult<string>>;
}
