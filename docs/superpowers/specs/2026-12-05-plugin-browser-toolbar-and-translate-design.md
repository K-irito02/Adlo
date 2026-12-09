# 插件浏览器工具栏入口与「翻译」插件 — 设计

- 日期：2026-12-05（2026-12-05 第二次修订：状态模型改为三层）
- 状态：待批准
- 关联：APS 0.1（`docs/plugin-spec/SPEC.md`）、ADR 0044 / 0045 / 0046 / 0047
- 进度文件：`docs/root-cause-to-close/2026-12/progress-2026-12-05-105759.md`

## 1. 意图与为什么

右侧「插件」面板已经能导入、授权、启停、卸载插件，但插件**只能活在面板里**：用户打开网页时它什么也做不了。本轮要做两件事：

1. **给插件一个真实的浏览器入口**：插件可在「中间区浏览器标签」和「右侧浏览器面板标签」的工具栏各出现一个 logo 图标按钮（位置固定在网址输入框与搜索引擎按钮之间）。点它切换**当前这个网页**要不要跑该插件，激活时显示灰色底。
2. **交付第一个真正有用的插件：翻译**——把当前网页内容翻译成面板里设定的语言，**无需联网、文本不出本机**（走 WebView2 内置的端侧 Translator 模型）。

附带三条小需求：兜底 logo 图标必须同域可区分；插件配置要能下发到页面脚本；「翻译」作为 Adlo 内置插件默认可用、可卸载、可恢复。

### 为什么现在

- 端侧 Translator API 才刚在 WebView2 落地（Microsoft 文档：Runtime 148+）。本机注册表读到的 WebView2 Runtime 是 `158.0.4370.45`——**版本达标只是文档级判断，`Translator` 是否真的在 WebView2 里暴露仍必须实测**（`caniwebview` 对该项标注为空白）。这是本轮第一个要跑的实验，不是可以写进 UI 文案的事实。
- 插件系统缺的不是能力，是**出口**：内容脚本能注入，但没有工具栏入口、没有配置通道，插件对用户等于不存在。这一轮把这两个洞一起补上，后面所有浏览器域插件都受益。

## 2. 目标 / 非目标 / 反目标

### 目标

- 插件在中心 / 面板两个浏览器宿主的工具栏各有一个可点的 logo 按钮；**是否显示**由插件面板按宿主分别设定。
- **生命周期三态（启用 / 停止 / 禁用）是全局的**，只从插件面板控制（主内容区 + 左侧边栏右键菜单），对两个宿主同时生效。
- **激活（是否注入）是按标签页的运行时状态**，只由工具栏 logo 按钮切换；对新标签页、后台标签页、其它宿主的标签页天然不生效。
- 插件私有配置能随注入下发到页面脚本（通用机制，不只为翻译）。
- 内置「翻译」插件：出厂已同意授权、可卸载、可恢复；选目标语言后，点图标即翻译当前页，再点即还原原文。
- 兜底 logo 同域不同插件视觉可区分，且同一插件每次渲染一致。
- 双端行为一致：桌面壳走 WebView 注入，浏览器模式明确 `NOT_SUPPORTED`（沿用 ADR 0047 的例外清单）。

### 非目标

- 不做 WebView2 原生右键菜单入口（写入 `docs/roadmap/FUTURE-ROADMAP.md`）。
- 不做云翻译 API 回退（同上，写入 roadmap）。
- 不做插件商店 / 在线分发 / 自动更新。
- 不做「选中文本翻译」「划词翻译」。
- **不做每宿主的启用/停止**——生命周期是全局的，这是本轮明确定下的语义。
- 不改插件的信任模型：仍一律不可信、按身份记账、授权显式同意（唯一例外是内置插件出厂即视为已同意，见 §6.4）。

### 反目标（做到了也算失败）

- 插件面板出现「激活 / 未激活」这类只对单个页面有意义的控制（面板没有可操作对象，属于无意义状态）。
- 新标签页自动继承上一个标签页的激活状态。
- 关闭标签页后其激活记录残留，导致同 id 复用或内存泄漏。
- 翻译把网页文本发到任何外部服务器。
- 端侧模型不可用时静默失败。

## 3. 约束

| 约束 | 事实 | 影响 |
| --- | --- | --- |
| 端侧 Translator 只在安全上下文生效 | `https:` / `localhost`；`http://` 普通域名不可用 | 翻译插件必须对不可用给出明确提示 |
| 首次下载需要用户手势 | `Translator.create()` 在语言包未下载时要求 transient activation | 点工具栏图标、点面板按钮都可作为手势；不能放在自动 effect 里 |
| 硬件门槛 | ≥16 GB 内存、4 核、profile 盘 ≥22 GB 空闲 | 不达标时明确提示，不静默 |
| 内容脚本拿不到宿主对象 | 页面主世界执行，跨到宿主只能走总线（内容脚本没有总线） | 配置由**宿主在注入时**写进按插件 id 分槽的 `window.__adlPluginHooks[pluginId].config`；`window.__adlPluginConfig` 只是共享便利通道 |
| 同一文档每插件只注入一次 | `window.__adlPluginInjected[pluginId]` 去重 | 取消激活必须显式清标记，否则无法再次激活 |
| 插件不可信 | 清单纯数据、能力显式声明、运行时不能传代码 | 配置注入是宿主行为，不扩大插件权限 |
| 双端一致 | `check-bridge-parity` 强制四端同形 | 新增桥接方法必须四处实现 |
| 未发布阶段 | 不保留旧数据格式与迁移分支 | 登记表可清表重建，不需要历史迁移 |
| 中心与面板工具栏是两套实现 | `BrowserToolbar.tsx` 与 `CenterBrowserView.tsx` 内联工具栏 | 新按钮必须抽成共享组件，避免第三处漂移 |

## 4. 方案与取舍（已在对话中选定）

| 决策点 | 选定 | 放弃的方案与原因 |
| --- | --- | --- |
| 生命周期粒度 | **全局三态**（保持 APS 现状） | 每宿主一份状态：用户明确否掉，且与「一身份 = 一授权 = 一存储」冲突 |
| 注入开关粒度 | **按标签页的运行时激活** | 按宿主启用：会让「所有网页都跑插件」，与用户「不可能对每个网页都需要」的判断相反 |
| 激活的存续 | **跟标签页走**，直到关标签或手动取消 | 每次导航即失效：用户读一篇文章点几个链接就要反复点图标 |
| 工具栏可见性 | **每宿主独立**，只在面板主内容区控制 | 全局一个开关：用户明确要求中心与面板分开 |
| 翻译引擎 | 端侧 Translator 优先，不可用明确提示 | 云 API：文本出设备、需密钥；作为 roadmap 保留 |
| 翻译形态 | 真 APS 插件 + 补齐通用配置下发 | 宿主内置：插件系统本身没变强 |
| 配置下发 | 注入时写按 id 分槽的 `window.__adlPluginHooks[pluginId].config`（`window.__adlPluginConfig` 仅作共享便利通道） | 总线实时取：内容脚本没有总线，需另建 Rust 请求/响应协议 |
| 可见性存储 | 前端持久化（`adl:plugins.toolbarVisible`） | 存 DB：Rust 用不到可见性（它只影响 UI），属于无谓的跨层耦合 |
| 右键菜单 | 本轮不做 | COM 回调 + 线程边界，成本高于收益；roadmap 保留 |

## 5. 状态模型

### 5.1 三层状态

```
① 生命周期（全局唯一，落库 plugins.status）
   enabled  | stopped | disabled
   控制者：插件面板主内容区 + 左侧边栏插件右键菜单
   作用域：该插件在两个宿主的全部标签页

② 工具栏可见（每宿主一份，前端持久化）
   visible(surface) ∈ {true, false}   surface = 'center' | 'panel'
   控制者：插件面板主内容区
   作用域：仅决定该宿主的工具栏是否渲染这个 logo 按钮

③ 标签页激活（运行时，内存，不落库）
   activated(plugin, tabId) ∈ {true, false}
   控制者：该宿主工具栏的 logo 按钮
   作用域：仅这一个标签页；随标签页存在，随标签页关闭消失
```

### 5.2 判定式

```
工具栏图标显示 = status === 'enabled' && visible(surface)
                （enabled 以外的状态一律隐藏图标，不留死按钮）

图标灰底(激活) = status === 'enabled' && activated(plugin, 当前标签页)

页面注入(plugin, tab, url) =
     status === 'enabled'
  && grants 含 browser.contentScript
  && activated(plugin, tab)
  && origin 命中 url
```

三层互不代偿：`visible=false` 只是没有按钮，不影响其它标签页已在跑的激活；`activated=true` 不会把插件从 `stopped` 变成可运行。

### 5.3 规则表

| 操作 | 插件面板主内容区 | 左侧边栏右键菜单 | 中心工具栏图标 | 面板工具栏图标 |
| --- | --- | --- | --- | --- |
| 启用 / 停止 / 禁用 | ✅（全局） | ✅（全局） | — | — |
| 显示在中心工具栏 | ✅ | — | — | — |
| 显示在面板工具栏 | ✅ | — | — | — |
| 激活 / 取消激活（本页） | — | — | ✅ | ✅ |

- 生命周期不是 `enabled` 时，两个宿主的图标都**隐藏**（用户观点：点了不会有效果的按钮不该在）。
- 把某个标签页点成未激活，**图标保留**（只是去掉灰底），可以再点回来。
- 切换标签页：每个标签页的激活记录各自独立，切回去仍保持原状。
- 新建标签页、后台标签页：从未被点过，天然不激活。
- 关闭标签页：该标签页的全部激活记录随之删除。
- 生命周期改为 `stopped` / `disabled` 时，**保留**各标签页的激活记录（只是不注入、图标隐藏）；改回 `enabled` 后恢复原状。这样用户不会因为临时停止而丢掉所有标签页的激活。

### 5.4 与既有字段的关系

- `PluginSummary.status` 语义**完全不变**（`enabled|stopped|disabled`），不引入派生值。
- 不新增 `plugin_surfaces` 表；不删 `status` 列。这是本轮相对上一版设计的**简化**，也是采纳你澄清后的直接结果。
- 前端新增一个内存态 `pluginTabActivation: Record<tabId, pluginId[]>`（不持久化，关标签即删）。

## 6. 数据与契约改动

### 6.1 `plugins.db`（`adlo/crates/plugin`）

`plugins` 表只加一列：

```sql
builtin INTEGER NOT NULL        -- 0/1，是否内置插件
```

新增墓碑表（记录用户卸载过哪些内置插件）：

```sql
CREATE TABLE IF NOT EXISTS builtin_plugins (
    plugin_id  TEXT PRIMARY KEY,
    dismissed  INTEGER NOT NULL     -- 1 = 用户卸载过，启动时不自动登记
);
```

`EXPECTED_COLUMNS` 更新后按既有策略**清表重建**（未发布阶段，`registry.rs` 的 `ensure_schema` 已有重建分支）。DROP 清单要**一起扩到三张表**：

```sql
DROP TABLE plugins;
DROP TABLE IF EXISTS plugin_storage;
DROP TABLE IF EXISTS builtin_plugins;   -- 新增
```

`builtin_plugins` 必须一起删：否则重建后内置插件仍带着「已卸载」墓碑，用户看不到本该出厂的翻译插件，且无法从界面理解原因。

`status` 列**保留并继续持久化**（与 APS §9 一致），不做派生。

### 6.2 内核 API（`adl-plugin`）

| 方法 | 说明 |
| --- | --- |
| `set_status` | **不变**（全局三态，语义与现状相同） |
| `config_of(id) -> Option<String>` | 读该插件私有存储的保留键 `__adl.config`。**未授权 `plugin.storage` 或键不存在都返回 `None`**（不报错）——插件可以只声明 `browser.contentScript` |
| `ensure_builtin(source_dir, installed_at)` | 内置插件登记：已登记同版本 → no-op；未登记且未 dismissed → 安装并置 `builtin=1, consented=1, grants=清单全部能力, status=enabled`；被 dismissed → 跳过 |
| `restore_builtin(id, source_dir, installed_at)` | 清 dismissed 并重新登记（走 ensure 的安装分支） |
| `uninstall(id)` | 内置插件卸载时写 `dismissed=1` |
| `builtin_catalog()` | 返回编译期内嵌的内置插件清单（id / name / version），与墓碑表合并出 `installed` / `dismissed` |

**注入判定完全不需要改**：`content_scripts_for(id, page_url)` 签名不变。内核只回答「这个插件对这个 URL 该不该注入、注入什么」，**不知道标签页**。激活判定在 Tauri 适配层完成（§9）——这是让内核保持纯事实的关键分界。

`wrap_for_eval(script, config_json: Option<&str>)`：配置先进 IIFE 局部变量并写入按插件 id 分槽的 `window.__adlPluginHooks[pluginId].config`；`window.__adlPluginConfig` 只在 `run()` 内、插件代码之前一刻写（共享便利通道，不保证属于当前插件）；未设置时为 `null`（显式，避免读到上一个页面的残留）。

新增 `restore_script(plugin_id) -> String`，交给宿主在取消激活时 eval（见 §6.5）。

### 6.3 HTTP / 桥接（`adl-server` + 四端）

新增路由：

| 路由 | 体 | 返回 |
| --- | --- | --- |
| `GET /plugin/builtin` | — | `BuiltinPluginEntry[]` = `{ id, name, version, installed, dismissed }` |
| `POST /plugin/restore` | `{ id }` | `PluginSummary` |

`PluginSummary` 只加一个字段：

```ts
builtin: boolean;
```

四端同步：`shared/ipc/plugin.ts`、`httpBridge.ts`、`tauri-bridge/index.ts`（继承 http）、`mock/mock-plugin.ts`。`plugin-parity.test.ts` 与 `check-bridge-parity` 必须通过。

**不新增** `/plugin/disabled`、`/plugin/surface`、`/plugin/activation` 路由：
- 生命周期走既有 `/plugin/status`；
- 可见性是纯前端偏好；
- 激活是桌面独有的运行时能力，只经 Tauri command 暴露（浏览器模式无注入通道，与 `injectContent` 同源返回 `NOT_SUPPORTED`）。

### 6.4 内置插件

内置插件**源目录**在编译期嵌入 ad-server（`include_str!` + 静态表），启动时：

1. 若 `builtin_plugins.dismissed = 1` → 跳过。
2. 把内嵌文件写到 `<数据根>/builtin-plugins/<id>/`（每次启动覆盖写，保证版本跟随应用）。
3. 调 `install_from_dir(<该目录>)` 走完整清单校验与副本复制。
4. 置 `builtin=1`、`consented=1`、`grants=清单声明的全部能力`、`status=enabled`。

- 用户可在面板卸载；卸载写 `dismissed=1`，之后启动不再自动登记。
- 面板对已卸载的内置插件显示「恢复」（`POST /plugin/restore`），恢复 = 清 dismiss + 重新登记 + 回到上述默认状态。
- **非内置插件没有「恢复」**：卸载即消失。
- 「默认同意」不改变信任模型：清单仍是纯数据、能力仍按身份记账；只是出厂即视为用户已同意。面板必须显式标注「内置插件 · 出厂授权」，不能让用户误以为所有插件都这样。
- 可见性**不**在出厂时设为 true：用户仍需在面板里决定显示在哪个宿主。但「翻译」插件的面板文案要提示「打开显示后才能在工具栏看到它」。

### 6.5 激活与配置的运行时协议

**新增桌面命令**（不进 HTTP，浏览器模式 `NOT_SUPPORTED`）：

```rust
plugin_toggle_activation(plugin_id: String, tab_id: String, active: bool)
    -> IpcResult<ActivationReport>
plugin_push_config(plugin_id: String, tab_id: String) -> IpcResult<()>
```

`plugin_toggle_activation(.., true)`：

1. 校验：插件 `status=enabled`、已同意、已授权 `browser.contentScript`、当前 URL 可注入。任一不满足返回带稳定 code 的错误（界面据此提示，不静默）。
2. 登记 `activated(plugin, tab) = true`。
3. **立刻对当前页面注入一次**：取 `content_scripts_for(id, url)` 的 evals（带 config），逐个 `webview.eval`。页面内 `__adlPluginInjected` 保证不会重复执行。

`plugin_toggle_activation(.., false)`：

1. 注销 `activated(plugin, tab)`。
2. eval `restore_script(plugin_id)`：调用页面暴露的钩子 `window.__adlPluginHooks[pluginId].restore`（若存在），清 `__adlPluginInjected[pluginId]`、移除该插件注入的样式，并派发 `adl:plugin-deactivate` 事件兜底。清标记是必须的——否则用户再次激活时会被去重逻辑挡掉。

`plugin_push_config(plugin_id, tab_id)`：只 eval 配置推送脚本（写 `__adlPluginConfig` + 派发 `adl:plugin-config`），不重复注入。用于「页面已在翻译中，用户在面板改了目标语言」的即时生效。

**页面加载时的自动注入**（`main.rs on_page_load` → `inject_for_page`）新增一层前置判定：

```rust
if !plugin_activation::is_activated(plugin_id, tab_id) { skip }
```

即：激活状态**跟标签页走**——同一标签页里跳转到新页面，仍会注入（符合你的选择）；新标签页从未登记，因此不注入。

**标签页通关时清理**：`browser_destroy_tab`（`commands/browser.rs:1368`）、池淘汰（1268）、孤儿清理（1278）三处都调 `plugin_activation::clear_tab(tab_id)`。

> 这一版**不需要** tab→surface 映射：激活按标签页存放，可见性只在前端。上一版里风险最高的「跨层传 surface」整块消失。

### 6.6 `__adl.config` 保留键

- 该插件私有存储里的键 `__adl.config`（字符串，JSON）由宿主在注入时读出，写进**按插件 id 分槽的通道**
  `window.__adlPluginHooks[pluginId].config`；插件应只读这个槽位。
- `window.__adlPluginConfig` 仍然保留，但语义变了：它只是**共享便利通道**，由注入包装在
  **插件代码执行前一刻**写入（`run()` 内）。它不保证属于当前插件——同页多个插件会依次覆盖它，
  因此插件不得把它当作自己的配置来源。
- 插件可自由使用这个键；SPEC §8 增加一行说明它是宿主保留键。
- 未设置时注入 `null`。

## 7. 界面

### 7.1 工具栏按钮（新增共享组件）

`adlo/frontend/src/app/features/browser/BrowserPluginBar.tsx`

```
props: { surface: 'center' | 'panel'; activeTabId?: string }
```

- 从 store 取 `plugins`，过滤 `p.status === 'enabled' && toolbarVisible[p.id]?.[surface]`。
- 每个插件一个按钮：`<button class="adl-tool-context__iconbtn adl-browser-plugin-btn" aria-pressed={activated}>`，内含 `PluginLogo`（14px）+ `TooltipSimple`（插件名 + 已激活/未激活）。
- 激活态：`is-active` → 灰底（`var(--bg-elevated)` 系，与既有 `is-active` 工具栏按钮同一套变量）。
- 点击：调 store 的 `togglePluginTabActivation(pluginId, activeTabId)`。
- 无可见插件时不渲染任何 DOM（不留空 group / 分隔线）。

插入位置：

| 宿主 | 文件 | 位置 |
| --- | --- | --- |
| 右侧面板 | `features/browser/BrowserToolbar.tsx` | `<label class="adl-tool-search…">` 之后、`group--files-actions`（搜索引擎按钮所在）之前 |
| 中心 | `features/center/CenterBrowserView.tsx` | 同结构同一位置 |

两处都只传 `surface` 与 `activeTabId`，逻辑全在共享组件内。`BrowserToolbar.tsx` 顶部「中心视图是另一套实现」的注释同步更新，指向共享组件。

### 7.2 插件面板详情区

`PluginsPanel.tsx` 的 `PluginDetail`：

**保持不变**：四项动作条（启用 / 停止 / 禁用 / 卸载）、摘要卡片。（「重新确认权限」已于 2026-12-08 移除。）
**新增**一节「浏览器工具栏」，放在动作条之下、摘要卡片之上：

```
浏览器工具栏
  显示在中间区浏览器工具栏      [开关]
  显示在右侧浏览器面板工具栏    [开关]
  （提示）启用后，点浏览器标签页工具栏上的图标即可对当前网页启用
```

- 两个开关写 `toolbarVisible`（前端持久化）。
- **不显示任何激活状态**：按你的要求，那层只属于单个页面，面板里没有操作对象。
- 生命周期仍只有这里和左侧边栏右键菜单能改。

### 7.3 已卸载的内置插件

面板列表底部新增「可恢复的内置插件」区（数据来自 `GET /plugin/builtin`，只列 `dismissed=true` 的项）：

```
已卸载的内置插件
  翻译                     [恢复]
```

点「恢复」→ 二次确认 → `restore` → 刷新列表。非内置插件不出现这个区。

### 7.4 兜底 logo

`features/plugins/pluginLogo.tsx`：

- 保留域基形（browser→Globe、terminal→Terminal、app→Plug）。
- 叠加**由插件 id 哈希稳定派生**的两处变化：字形族（每域 4 个近义变体）+ 描边/填充色相偏移（HSL 色相 8 档）。
- 同一 id 恒定、不同 id 极大概率不同；无随机数、无新增资源文件。
- 单测：同域 20 个不同 id 的派生结果唯一数 ≥ 18；同 id 两次调用结果相同。

### 7.5 i18n

`i18n/zh-CN/plugins.ts` / `en-US/plugins.ts` 新增（中英各一份）：

`pluginToolbarSection`、`pluginToolbarShowInCenter`、`pluginToolbarShowInPanel`、`pluginToolbarHint`、`pluginToolbarActivated`、`pluginToolbarDeactivated`、`pluginToolbarNeedConsent`、`pluginToolbarUnavailable`、`pluginBuiltinBadge`、`pluginBuiltinRestore`、`pluginBuiltinUninstalled`、`pluginRestoreConfirmTitle/Message`。

## 8. 「翻译」插件

### 8.1 目录

`adlo/packages/builtin-plugins/translate/`

```
adlo-plugin.json
panel/index.html     # 自包含单文件：内联 <style> 与 <script>
content.js
assets/icon.svg
```

> 面板必须是**自包含单文件**：桌面端 `plugin://` 与浏览器端 `/plugin-asset?id=…&path=…` 的
> URL 形态不同，任何相对引用（`panel.css` / `panel.js`）在浏览器模式都会解析到站点根而 404。
> 内联后两端都只加载一个文档，从根上消除这类跨端路径问题。

清单：

```json
{
  "spec": "adlo-plugin/0.1",
  "id": "adlo.builtin.translate",
  "name": "翻译",
  "version": "0.1.0",
  "domain": "browser",
  "entry": { "panel": "panel/index.html" },
  "capabilities": [
    { "id": "panel.ui" },
    { "id": "plugin.storage", "quotaKb": 64 },
    { "id": "browser.contentScript", "matches": ["*://*/*"], "js": "content.js" }
  ],
  "icon": "assets/icon.svg",
  "minHost": "0.1.0"
}
```

### 8.2 面板（`panel/`）

- 目标语言下拉（BCP 47：`zh-Hans`、`zh-Hant`、`en`、`ja`、`ko`、`fr`、`de`、`es`、`ru`、`pt`、`it`、`ar`、`hi`、`th`、`vi`）。默认跟随界面语言，取不到用 `en`。
- 保存：写 `plugin.storage` 键 `__adl.config` = `{ targetLang }`，再调 `plugin_push_config` 让已打开的翻译页面立即生效。
- 状态行：说明「面板只做设置；实际翻译由浏览器标签页工具栏的图标触发」。
- 沙箱是 opaque origin，`Translator` 在其中不可用——这一点必须写在状态行，否则用户会以为在面板里点了没反应是 bug。

### 8.3 内容脚本（`content.js`）

```
1. 读 `window.__adlPluginHooks[pluginId].config` → { targetLang }；无配置则提示先设置。
   （不要读 `window.__adlPluginConfig`：那是页面上多个插件共用的便利通道，可能已被别的插件覆盖。）
2. 若 location.protocol 不是 https: 且 hostname 不是 localhost/127.0.0.1
   → 提示「当前页面不支持端侧翻译」，退出。
3. 探测：'Translator' in self，否则提示「当前浏览器内核不支持端侧翻译（需 WebView2 148+）」。
4. 收集文本节点：TreeWalker(SHOW_TEXT)，跳过
   script/style/noscript/code/pre/textarea/input/svg/canvas
   [contenteditable] [translate=no] [data-adl-no-translate] [data-adl-translated]。
5. 分批（每批 ≤ 20 节点 / ≤ 4000 字符）：
   - LanguageDetector.detect(批文本) 得源语言；源 == 目标 → 跳过该批。
   - Translator.availability({sourceLanguage, targetLanguage})
     available          → create 并 translate
     downloadable/downloading → 本次点击就是用户手势，直接 create（带下载进度角标）
     unavailable        → 提示不可用，停止
6. 每个被替换的节点：保存原文到 `node.__adlOriginal`，打 data-adl-translated="1"。
7. 暴露 `window.__adlPluginHooks[pluginId].restore = () => { 全部还原原文并清除标记 }`
8. 监听 window 'adl:plugin-config'：读新配置 → restore 后重新 apply
```

「跟标签页走」意味着同一标签页导航后脚本会重新执行（激活仍为 true），这是预期行为。

### 8.4 提示角标

页面右下角固定角标（`data-adl-translate-status`），只在以下情形出现：不支持 / 需下载（带进度）/ 不可用 / 翻译中 / 已完成（3 秒后消失）。内联样式、`z-index: 2147483647`、除「点击下载」按钮外 `pointer-events:none`。

## 9. 运行时激活登记（Tauri 适配层）

新增 `src-tauri/src/commands/plugin_activation.rs`：

```rust
static ACTIVATED: Mutex<HashMap<(String /*plugin*/, String /*tab*/), ()>>

pub fn is_activated(plugin_id: &str, tab_id: &str) -> bool
pub fn activate(plugin_id: &str, tab_id: &str)
pub fn deactivate(plugin_id: &str, tab_id: &str)
pub fn clear_tab(tab_id: &str)          // 标签页关闭
pub fn active_plugins_for_tab(tab_id: &str) -> Vec<String>  // 供前端恢复 UI 状态
```

- 纯内存，进程退出即清空（激活本来就是一次性会话状态）。
- 清理点三处：`browser_destroy_tab`(1368)、池淘汰(1268)、孤儿清理(1278)。
- 前端 store 维护同一个视图（`pluginTabActivation`），来源是激活命令的返回值与 `active_plugins_for_tab`；不做双向同步协议，以命令返回值为准。

## 10. 双端一致性

| 能力 | 桌面 | 浏览器模式 |
| --- | --- | --- |
| 插件列表 / 授权 / 生命周期 / 可见性开关 | ✅ | ✅（同 ad-server，可见性纯前端） |
| 工具栏图标显示与灰底 | ✅ | ✅（显示可点，但注入无效） |
| 激活 / 取消激活 | ✅（WebView eval） | ❌ `NOT_SUPPORTED` |
| 配置推送 | ✅ | ❌ `NOT_SUPPORTED` |
| 内置插件登记与恢复 | ✅ | ✅（ad-server 侧） |
| 端侧翻译实际效果 | ✅（WebView2 148+，待实测） | ❌ |

浏览器模式下，工具栏图标应可点但点击返回 `NOT_SUPPORTED`，界面提示「浏览器模式不支持网页注入」；沿用既有 `capabilityUnsupportedReason` 机制，不新增判断分支。

## 11. 受影响面清单

| 层 | 文件 | 改动 |
| --- | --- | --- |
| 内核 | `crates/plugin/src/registry.rs` | `builtin` 列、`builtin_plugins` 表、`ensure_builtin`、`restore_builtin`、`builtin_catalog`、`uninstall` 墓碑、DROP 清单 |
| 内核 | `crates/plugin/src/content.rs` | `wrap_for_eval` 加 config 参数、`config_eval`、`restore_script` |
| 内核 | `crates/plugin/src/storage.rs` | `config_of`（未授权/缺失返回 `None`） |
| 服务 | `crates/server/src/handlers/plugin.rs` | `GET /plugin/builtin`、`POST /plugin/restore`、`PluginSummary.builtin` |
| 服务 | `crates/server/src/router.rs` | 两条路由注册 |
| 服务 | `crates/server/src/state.rs` | 启动期 `ensure_builtin` |
| 服务 | 新增 `crates/server/src/builtin_plugins.rs` | 内嵌资源表 + 落盘 |
| 桌面 | 新增 `src-tauri/src/commands/plugin_activation.rs` | 运行时激活表 + 三处清理 |
| 桌面 | `src-tauri/src/commands/plugin_content.rs` | `plugin_toggle_activation`、`plugin_push_config`、`inject_for_page` 加激活前置判定 |
| 桌面 | `src-tauri/src/commands/browser.rs` | 三处 `clear_tab` |
| 桌面 | `src-tauri/permissions/digital-life.toml` | 登记新命令 |
| 共享 | `frontend/src/shared/ipc/plugin.ts` | `builtin` 字段、`listBuiltin`、`restorePlugin`、`toggleActivation`、`pushConfig` |
| 桥接 | `httpBridge.ts` / `tauri-bridge/index.ts` / `mock/mock-plugin.ts` | 四端同步；激活与配置桌面实现、其余 `NOT_SUPPORTED` |
| 前端 | 新增 `features/browser/BrowserPluginBar.tsx` + 测试 | 工具栏按钮组 |
| 前端 | `features/browser/BrowserToolbar.tsx` | 插入按钮组 |
| 前端 | `features/center/CenterBrowserView.tsx` | 插入按钮组 |
| 前端 | `features/plugins/PluginsPanel.tsx` | 「浏览器工具栏」节、可恢复内置插件区 |
| 前端 | `features/plugins/pluginLogo.tsx` | 兜底去重 |
| 前端 | `stores/actions/pluginActions.ts` | `setPluginToolbarVisible`、`togglePluginTabActivation`、`restorePlugin` |
| 前端 | `stores/slices/pluginSlice.ts` | `pluginToolbarVisible`（持久化）、`pluginTabActivation`（内存） |
| 前端 | `stores/persisted/registry.ts` | 登记 `adl:plugins.toolbarVisible` |
| i18n | `i18n/zh-CN/plugins.ts`、`en-US/plugins.ts` | 新键 |
| 样式 | `styles/regions/rightpanel/*.css` | `.adl-browser-plugin-btn` / `.is-active` |
| 资源 | 新增 `packages/builtin-plugins/translate/**` | 翻译插件 |
| 规范 | `docs/plugin-spec/SPEC.md` | §8 保留键、§9 注明生命周期仍是全局、新增 §5.5「运行时激活」说明（由宿主实现，非清单字段） |
| 领域 | `GLOSSARY.md`、`docs/adr/` | 新术语「插件工具栏可见性」「标签页激活」；ADR 0048 |
| 手册 | `docs/operations/ui-manual/rightpanel/tools/plugins.md` | 新节与选择器 |

## 12. 验证策略

| 层 | 方式 |
| --- | --- |
| 内核 | `cargo test -p adl-plugin`：内置 ensure / restore / 墓碑、DROP 清单三表、`config_of` 未授权返回 None、配置注入包装、restore 脚本清标记 |
| 服务 | `cargo test -p adl-server`：`/plugin/builtin`、`/plugin/restore`、`PluginSummary` 形状 |
| 契约 | `plugin-parity.test.ts` + `check-bridge-parity` |
| 前端单测 | `BrowserPluginBar`：只渲染 `enabled && visible`；点击回调参数；无可见插件不渲染；激活态类名。`PluginsPanel`：两个开关写对 surface；生命周期仍是三项全局操作；可恢复内置插件区只在 `dismissed` 时出现 |
| 派生 | `pluginLogo` 唯一性 + 稳定性 |
| 端到端（桌面，P3） | ① 面板开「显示在中间区」→ 中心工具栏出现图标；② 打开网页 → 点图标 → 页面立刻变中文（**不刷新**）；③ 再点 → 立刻还原原文；④ 同标签页点链接跳转 → 新页仍自动翻译（跟标签页走）；⑤ 新开标签页 → 不翻译；⑥ 右侧面板标签独立验证，与中心互不影响；⑦ 面板点「停止」→ 两处图标消失；⑧ 卸载后出现「恢复」，恢复后重新可用 |
| 浏览器模式 | 图标可点但提示不支持注入；可见性开关生效 |
| 端侧 API 实测 | 真实 WebView2 里 `'Translator' in window` + `availability({sourceLanguage:'en', targetLanguage:'zh-Hans'})` + 一次真实翻译，结果写进进度文件 |
| 内存清理 | 关闭标签页后 `active_plugins_for_tab` 返回空；连续开关 20 次不增长 |

## 13. 风险与缓解

| 风险 | 缓解 |
| --- | --- |
| 端侧 Translator 在 WebView2 实际不可用（`caniwebview` 标注为空） | **P0 第一个实验**就是实测；不可用则翻译插件降级为「明确提示不可用」，云回退升级为下一轮优先项（roadmap 已记） |
| 清表重建丢失手动导入的插件 | 未发布阶段策略允许，但验收时显式确认（重启前后对比插件数）；内置插件靠 `ensure_builtin` 重新登记 |
| 取消激活时清了标记但插件没还原 | `restore_script` 同时做三件事：调分槽钩子 `__adlPluginHooks[pluginId].restore`、清 `__adlPluginInjected`、派发事件；插件不实现还原钩子时至少能再次激活 |
| 激活表泄漏 | 三处清理点 + 单测覆盖「连续开关 20 次不增长」；激活表纯内存，进程退出兜底清空 |
| 两套工具栏再次漂移 | 共享 `BrowserPluginBar`，两处只传 props；单测锁契约 |
| 翻译改写 DOM 破坏页面脚本 | 只替换文本节点、保留元素与事件；`restore()` 幂等；跳过 `contenteditable` 与表单控件 |
| 大页面翻译卡顿 | 分批 + 逐批写回；每批之间 `await` 让出主线程 |
| `Translator.create()` 需要手势，自动触发会抛 `NotAllowedError` | 首次翻译一定由「点图标」触发（是手势）；语言包下载中也由点击驱动；不在 effect 里 create |

## 14. 实施顺序（按风险从高到低）

1. **P0 实验（半天内可判定）**：真实 WebView2 里断言 `'Translator' in window`、跑 `availability`、跑一次真实翻译。不成立就回来改设计（降级为提示 + roadmap）。
2. **内核**：`builtin` 列 + 墓碑表 + DROP 三表 + `config_of` + `wrap_for_eval(config)` + `config_eval` + `restore_script` + `ensure_builtin` / `restore_builtin` / `builtin_catalog`。单测先行。
3. **服务 + 契约**：两条新路由 + `PluginSummary.builtin` + 四端桥接 + parity。
4. **桌面激活链路**：`plugin_activation` 模块 + 两个命令 + `inject_for_page` 前置判定 + 三处清理。
5. **前端**：`BrowserPluginBar` → 两套工具栏接入 → 面板「浏览器工具栏」节与可恢复区 → 兜底 logo → i18n → store/persist。
6. **翻译插件**：面板配置 + `content.js` + 角标 + 内置资源嵌入。
7. **文档**：SPEC、GLOSSARY、ADR 0048、ui-manual。

第 2 步与第 5 步可并行（不同目录）；第 4 步依赖第 2、3 步的签名定稿。

## 15. 留给实现者的判断

- 工具栏按钮超过 6 个时是否折叠成「更多」菜单——本轮不做，超出由现有 flex 收缩处理。
- 翻译角标的视觉细节沿用页面内联样式，不进宿主设计系统（它属于插件自己的 UI）。
- `ensure_builtin` 每次启动覆盖写资源再比版本：同版本 no-op（不重装、不清授权），版本变化按既有「版本变更回到未同意」处理。必须有测试锁住，否则用户配置会在每次启动被刷掉。
- 激活记录是否需要在应用重启后恢复——**不恢复**（一次性会话状态，用户重新点一次即可）。
- `active_plugins_for_tab` 的调用频率：只在标签页切换时读一次用于渲染灰底，不做轮询。
