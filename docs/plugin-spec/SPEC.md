# Adlo Plugin Spec (APS) 0.1

> 状态：0.x（未冻结）。宿主实现：`adlo/crates/plugin`（`adl-plugin`）。本规范与实现解耦：
> 第三方宿主按此文档即可解析清单、执行信任与授权、实现消息总线与生命周期语义，无需阅读 Adlo 源码。
>
> 0.x 期间字段与能力 `只增不改`：已发布的字段名、能力 ID 与错误码不重命名、不改语义；
> 破坏性变化只能发生在 0.x 内的小版本并显式标注，1.0 之后才冻结。

## 1. 术语

| 术语 | 含义 |
| --- | --- |
| 宿主 (Host) | 加载并运行插件的应用；Adlo 是参考宿主 |
| 插件 (Plugin) | 一份 `adlo-plugin.json` 清单加其所在目录的文件 |
| 插件标识 (Plugin ID) | 反向域名形式、稳定不变的字符串，安装、授权与存储都以它为准 |
| 能力 (Capability) | 插件向宿主申请的能力，稳定字符串 ID |
| 授权记录 (Permission Grant) | 按插件标识记录「用户已同意哪些能力」 |
| 生命周期状态 | 持久化三态 `enabled / stopped / disabled`；运行态 `running / error` 是派生值，不入库 |

## 2. 目录约定

插件是一个本地目录，清单文件固定名为 `adlo-plugin.json`，与清单同目录存放入口页、脚本、样式与图标。
清单声明的每个文件路径都是**相对插件根目录**的路径。

## 3. 清单字段集

字段集固定，未知字段一律拒绝整份清单（不允许前向兼容的“忽略未知字段”）。

```json
{
  "spec": "adlo-plugin/0.1",
  "id": "dev.example.page-highlight",
  "name": "页面高亮助手",
  "version": "0.3.1",
  "domain": "browser",
  "entry": { "panel": "panel/index.html" },
  "capabilities": [
    { "id": "panel.ui" },
    { "id": "plugin.storage", "quotaKb": 5120 },
    {
      "id": "browser.contentScript",
      "matches": ["http://localhost:5173/*"],
      "js": "content.js",
      "css": "content.css"
    }
  ],
  "icon": "assets/icon.png",
  "minHost": "0.1.0"
}
```

| 字段 | 必填 | 规则 |
| --- | --- | --- |
| `spec` | 是 | 规范标识，当前只接受 `adlo-plugin/0.1` |
| `id` | 是 | 反向域名，见 §3.1 |
| `name` | 是 | 非空、去首尾空白后不超过 64 字符、不含控制字符 |
| `version` | 是 | 严格 semver（`MAJOR.MINOR.PATCH[-pre][+build]`） |
| `domain` | 是 | 插件作用的宿主域，见 §4；必须是宿主已注册的域 |
| `entry` | 否 | `{ "panel": "<相对路径>" }`；与 `panel.ui` 成对出现，见 §5.1 |
| `capabilities` | 否 | 能力对象数组，见 §5；缺省或空数组表示不申请任何能力；同一能力不得重复声明 |
| `icon` | 否 | 相对路径，只接受 `.png` / `.svg`，文件必须存在且 ≤ 64 KB |
| `minHost` | 否 | 宿主最低版本；安装时与宿主版本比较，低于它拒绝安装 |

### 3.1 插件标识 `id`

- 反向域名形式，至少包含一个点；长度 3–96。
- 只允许小写字母、数字、点、短横线（`[a-z0-9.-]`）。
- 不能以点开头或结尾，不能出现连续点（`..`）。

### 3.2 相对路径

`entry` / `icon` / `js` / `css` 都必须是相对插件根目录的路径：

- 用正斜杠 `/` 分隔；不得含反斜杠、空路径段、`.` 或 `..` 路径段。
- 不得是绝对路径，不得含 `:`（盘符或协议前缀）。
- 长度 ≤ 256 字节；解析后不得越出插件目录（安装时另拒绝符号链接与 junction）。

### 3.3 安装（copy-in）

安装即**把源目录复制进宿主数据目录**：

- 复制到 `<宿主数据根>/plugins/<id>/`；清单声明的文件（入口页、内容脚本/样式、图标）必须在副本里齐全，否则拒绝导入且不留脏数据。
- **源目录只读、永不被修改**；卸载只删插件副本，不碰源目录。
- 同一 `id` 同版本重复导入被拒绝；不同版本视为版本变更（见 §9）。
- 清单原文随登记项落库；运行期读副本、不读源目录。
- 刷新列表只从登记表重读（含状态、授权、版本），不重新扫描或重读插件副本目录。

## 4. 插件域 `domain`

域标识是开放字符串：1–32 位小写字母、数字或短横线。宿主可注册新域。

v1 参考宿主只注册并启用 **`browser`**；`terminal` 与 `app` 已登记但不可启用（仅允许声明 `panel.ui`）。
清单的 `domain` 必须在宿主当前注册的域集合内，且能力必须属于该域允许的集合。

## 5. 能力

能力 ID 是稳定字符串，**只增不改**。每条能力是对象，`id` 必填，其余字段随能力不同。
**未知能力 ID 即拒绝整份清单**（不允许宿主忽略不认识的能力）。

| 能力 ID | 作用 | 作用域字段 | 约束 |
| --- | --- | --- | --- |
| `panel.ui` | 在插件面板内以沙箱 iframe 渲染插件界面 | 无 | 不接受任何额外字段；必须同时提供 `entry.panel` |
| `plugin.storage` | 按插件身份命名空间隔离的键值存储 | `quotaKb`（可选，1–1048576） | 缺省表示由宿主按能力策略决定（参考宿主默认 5120 KB）；不接受其它字段 |
| `browser.contentScript` | 按 origin 限定注入 JS/CSS | `matches`（必填，≥1 条）、`js`（必填）、`css`（可选） | 不接受 `quotaKb`；`matches` 见 §5.2 |

### 5.1 `panel.ui` 与 `entry.panel` 成对

声明 `panel.ui` 必须提供 `entry.panel`；提供 `entry.panel` 必须声明 `panel.ui`。二者缺一即拒绝整份清单。

### 5.2 `matches` 匹配模式

形如 `scheme://host[:port]/path`：

- **scheme**：`*`（仅 http/https）、`http`、`https`（大小写不敏感）。
- **host**：`*`（任意主机）或 `*.` 前缀（任意子域，不含裸域本身）。
- **port**：声明了端口要求精确相等；不声明表示不限端口。
- **path**：glob 匹配，`*` 匹配任意长度（含 `/`），`?` 匹配单个字符。
- 安装时校验：非空、≤ 256、无空白、无 `<` `>`、必须是 `scheme://...` 且 scheme 受支持。

插件声明的内容脚本只会被注入到**声明的 origin 范围内**的 http(s) 页面；`file:` / `data:` / `about:` 一律不注入。

### 5.3 内容脚本注入时机

- 宿主在页面文档创建后**按页注入一次**；页面内以 `window.__adlPluginInjected[pluginId]` 去重，同一文档不重复执行同一插件的脚本。
- 判定顺序固定为「已启用 → 已授权 `browser.contentScript` → origin 命中」；任一不满足都不执行任何代码，并给出可读原因（`NOT_ENABLED` / `NOT_GRANTED` / `ORIGIN_MISMATCH` / `SCRIPT_UNREADABLE`）。
- 注入内容来自清单声明，插件不能在运行时传代码；脚本在页面主世界执行（与页面脚本同权），跨到宿主只能走消息总线。

### 5.4 资源与脚本大小上限

- 单个内容脚本或样式文件 ≤ 1 MB；单个面板资源文件 ≤ 8 MB。超限按不可用/不可读处理，不截断。
- 图标 ≤ 64 KB（见 §3 字段表）。

## 6. 信任模型

**所有插件一律不可信，包括用户自己写的插件**，开发者无豁免。

- 清单按纯数据解析：只做校验，不执行任何字段。
- 能力必须显式声明，且须经用户显式同意后才可调用；授权按插件标识记账。
- 授权默认最小权限、可逐项撤销；新增授权必须重新走同意流程（不能借「改授权」接口扩权）。
- 撤销授权只影响后续行为：已注入的页面脚本需重载页面才停止。

## 7. 消息总线契约

插件面板运行在 `sandbox="allow-scripts"` 的 opaque origin iframe 中，**拿不到宿主全局对象**；
所有能力调用都经受控的 `postMessage` 总线。

请求 / 响应形状：

```ts
// 插件 → 宿主
{ kind: 'request', id: string, method: string, params?: unknown }
// 宿主 → 插件
{ kind: 'response', id: string, ok: boolean, data?: unknown, error?: { code: string, message: string } }
```

- 宿主先校验消息来源（`event.source === iframe.contentWindow` 且 `event.origin === 'null'`），再校验方法所需能力是否已授权。
- 未授权时返回 `PLUGIN_CAPABILITY_DENIED`；参数不合法返回 `PLUGIN_BAD_PARAMS`；未知方法返回 `PLUGIN_METHOD_UNKNOWN`；宿主桥接抛错返回 `PLUGIN_HOST_ERROR`。
- 响应必须带回原请求的 `id`，插件据此匹配。

| 方法 | 参数 | 返回 | 必需能力 |
| --- | --- | --- | --- |
| `host.info` | — | `{ busVersion, pluginId, version, grants }` | 无 |
| `plugin.storage.get` | `{ key }` | `{ value: string \| null }` | `plugin.storage` |
| `plugin.storage.set` | `{ key, value }` | `{}` | `plugin.storage` |
| `plugin.storage.delete` | `{ key }` | `{ deleted: boolean }` | `plugin.storage` |
| `browser.inject` | — | `{ dispatched, skipped, url }` | `browser.contentScript` |

- `plugin.storage.*`：`plugin_id` 由宿主从沙箱上下文填入，插件无法指定别人的命名空间；键必须非空、无控制字符、≤ 256 字节；值必须是字符串。
- `browser.inject`：注入内容来自清单声明，插件不能在运行时传代码；`dispatched` 只表示宿主已把脚本派发给页面，不代表已执行完成。
- `host.info` 的 `busVersion` 是总线契约版本（参考宿主当前为 `1`）；宿主与插件据此判断协议兼容。

## 8. 插件私有存储

- 键值按插件身份命名空间隔离，复合主键 `(plugin_id, key)`，跨插件读取在任何一层都不成立。
- 配额取自 `plugin.storage.quotaKb`，缺省用宿主默认值（参考宿主 5120 KB）。
- 写入前按「同插件其它键字节和 + 本次值」判定，超限直接失败且**不覆盖原值**；覆写同一键不重复占额。
- 读取不改变数据，因此不吃生命周期状态门；写入在 `disabled` 时被拒绝（`stopped` 仍可写）。
- 卸载时连同存储行一起删除，重新导入同一标识不继承上个身份的数据。
- 宿主可提供「清空本插件数据」操作：只删除该插件的全部私有存储键，登记项、授权与副本保留；
  与生命周期状态无关（用户显式意图），下次启用从空存储开始。

## 9. 生命周期

持久化三态 `enabled / stopped / disabled`；运行态 `running / error` 由宿主派生、不落库。

| 状态 | 运行 | 挂载面板沙箱 | 保留授权/副本/存储 |
| --- | --- | --- | --- |
| `enabled` | 是 | 是 | 是 |
| `stopped` | 否（不注入内容脚本） | 是 | 是 |
| `disabled` | 否 | 否 | 是（未同意折叠态） |

规则：

- 首次安装为 `disabled + consented=false`；未同意前不能离开 `disabled`（启用、停止都要求已同意）。
- 启用前须已同意授权、所属域在当前宿主可用、插件副本存在；任一不满足拒绝并给出可读原因。
- **禁用**保留授权、副本与存储；重新启用后原样恢复。
- **停止**保留授权、副本与存储，面板沙箱仍可挂载，但不注入内容脚本。
- **重新确认权限**清空授权与同意标记并把插件置为禁用，副本与存储保留；再次启用前须重新同意。
- **卸载**删除登记项、授权记录、插件副本与存储命名空间，在登记表侧同一事务；**不触碰用户源目录**。
- **版本变更**不静默升级：以不同版本重新导入时替换副本并回到 `disabled + consented=false`，用户须重新确认权限后插件才可运行。同一标识同版本重复导入被拒绝。

## 10. 双端可用性语义

同一契约在桌面壳与浏览器模式下**多数一致**，受环境硬限制的两项（导入、内容脚本注入）为**显式一致性例外**；能力可用性按环境声明：

- 能力可用性由宿主**声明式**给出：不可用时返回明确的不支持结果（如 `NOT_SUPPORTED`）并在界面说明原因，不伪造等价行为、不静默失败。
- 参考宿主：ad-server 可达时，`panel.ui` 与 `plugin.storage` 两端可用；`browser.contentScript` 仅桌面壳可用（浏览器模式无 WebView 注入通道，明确不可用）。
- 插件的面板沙箱在两端都可渲染并使用已支持的能力（ad-server 可达时）。
- **导入只在桌面壳**：浏览器模式禁用导入入口并说明原因（目录选择与副本复制都依赖桌面壳）；直接调用返回 `NOT_SUPPORTED`。
- 预览/纯前端无后端时返回空登记表，导入/卸载等一律 `NOT_SUPPORTED`，不伪造已安装插件。

## 11. 错误码

`IpcResult` 失败时的 `error.code`（与宿主 `AppError` 对应）：

| 码 | 含义 |
| --- | --- |
| `INVALID_INPUT` | 清单/参数不合法 |
| `NOT_FOUND` | 插件不存在 |
| `APPROVAL_REQUIRED` | 未同意或未授权该能力 |
| `SECURITY_ERROR` | 安全拒绝（如越权路径/未声明能力） |
| `STORAGE_ERROR` / `IO_ERROR` / `INTERNAL_ERROR` | 存储、文件与内部错误 |

总线侧另有 `PLUGIN_CAPABILITY_DENIED` / `PLUGIN_BAD_PARAMS` / `PLUGIN_METHOD_UNKNOWN` / `PLUGIN_HOST_ERROR`。

## 12. 0.x → 1.0 稳定化边界

- 0.x：字段与能力只增不改；已发布 ID 不改名、不改语义；破坏性变化须显式标注。
- 1.0：冻结 §3 字段集、§5 能力 ID、§7 总线方法与错误码、§9 生命周期语义；此后的变更走弃用期。
- 当前参考宿主版本：`adlo/crates/plugin`（`adl-plugin`），清单 `spec` 固定 `adlo-plugin/0.1`。

## 13. 最小可用插件示例

目录：

```
my-plugin/
├── adlo-plugin.json
└── panel/
    └── index.html
```

`adlo-plugin.json`：

```json
{
  "spec": "adlo-plugin/0.1",
  "id": "dev.example.hello",
  "name": "Hello 面板",
  "version": "0.1.0",
  "domain": "browser",
  "entry": { "panel": "panel/index.html" },
  "capabilities": [{ "id": "panel.ui" }]
}
```

`panel/index.html` 通过 `postMessage` 调用 `host.info`（无需授权）验证总线可用；要读写存储需声明并获批 `plugin.storage`。
