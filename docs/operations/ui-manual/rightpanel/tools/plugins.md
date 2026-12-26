# 插件工具面板

> 右侧第五个工具面板（terminal 之后、settings 之前），展示 Adlo 插件（APS）登记表中的插件。
> 工具栏第一行只有导航折叠，最右侧固定「更多操作」；导航区为双行（展开折叠 + 标题 + 计数 + 刷新 / 目录·列表·搜索三模式 + 按模式条件出现的按钮）。
> 选中插件后在其下方挂载面板 UI 沙箱；三态生命周期的四项操作见「生命周期与操作入口」。

## 架构说明

| 端 | 后端实现 | 说明 |
| --- | --- | --- |
| Tauri 桌面 | ad-server `GET /plugin/list`、`POST /plugin/import` | 业务域与浏览器模式共用同一组路由；目录选择走 `workspace.pickDirectory`（Tauri invoke） |
| 浏览器模式（ad-server 可达） | `GET /plugin/list` + `GET /plugin-asset` | 查看登记表与面板资源；插件存储读写由宿主代发（插件自身仍不能直连）；导入入口禁用（目录选择与副本复制都依赖桌面壳） |
| 浏览器预览（ad-server 不可达） | `mock/mock-plugin.ts` | 列表为空，导入返回 `NOT_SUPPORTED`，不伪造已安装插件 |

插件文件落在宿主数据根：登记表 `<root>/plugins.db`，副本 `<root>/plugins/<插件标识>/`。
用户源目录只读，卸载不会删除它。

## 容器选择器

| 选择器 | 说明 |
| --- | --- |
| `.adl-tool-panel` | 插件面板外壳（与其它工具面板共用） |
| `.adl-tool-context--plugins` | 工具栏第一行（仅导航折叠 + 更多操作） |
| `.adl-tool-context__iconbtn` | 工具栏/导航区图标按钮 |
| `.adl-tool-surface--plugins` | 面板主体（flex 行：导航区 `width: var(--adl-files-nav-width)` + 主区 flex:1）。折叠时导航列整段不渲染，无折叠态类名 |
| `.adl-tool-navigator` | 导航区容器（折叠时不渲染） |
| `.adl-tool-navigator__context` | 导航区第一行：全部展开折叠 + 标题 + 计数 + 刷新 |
| `.adl-tool-navigator__context--secondary` | 导航区第二行：三模式 + 按模式条件出现的按钮 |
| `.adl-tool-navigator__context-title` | 导航区标题（「插件」） |
| `.adl-tool-navigator__context-count` | 插件总数（随增删实时更新） |
| `.adl-tool-navigator__context-btn.is-active` | 模式按钮当前态（同时带 `aria-pressed`） |
| `.adl-tool-navigator__content` | 列表区域容器（目录模式挂载分类树） |
| `.adl-plugin-tree` | 目录模式树容器（`role="tree"`：段头 + 段内树） |
| `.adl-multitree-entry__header` | **顶层分类的段头**：与文件面板「工作区标题」同一套 DOM/样式（吸顶、悬停让位计数、`aria-expanded`） |
| `.adl-multitree-entry.is-current` | **选中分类指示**：与文件面板「当前工作区」同款（灰色底 + 左侧 3px 竖线） |
| `.adl-multitree-entry__expand-btn` | 段头的文件夹展开/折叠按钮（不是 chevron） |
| `.adl-multitree-entry__namezone:hover .adl-plugin-tree__actions` | 悬停段头时显示「分类操作」（不再有「添加插件到此分类」按钮） |
| `.adl-filetree__node--directory` | **嵌套子分类**：文件树目录行（`FileTree` / `TreeNodeRow`），与文件面板子目录同款 |
| `.adl-plugin-tree__node--plugin` | **插件行**：文件树文件行（`adl-filetree__node--file`）上的附加类；行首是插件 Logo |
| `.adl-plugin-tree__node--plugin > … > .adl-tree-node__label` | 插件名比分类名小一号（11.5px / 常规字重） |
| `.adl-plugin-tree__logo` | 插件行行首 Logo 槽（16px，与文件类型图标槽一致） |
| `.adl-plugin-tree__slot` | 插件行行末 18px 槽：状态点与「更多操作」叠放，右边缘与目录计数对齐 |
| `.adl-plugin-tree__status` | 插件行状态点（`.is-ok`/`.is-warn`/`.is-off`），**悬停 / 键盘聚焦时淡出** |
| `.adl-plugin-tree__slot > .adl-plugin-tree__actions` | 插件行的「更多操作」（绝对定位铺满槽；效果等同右键该插件） |
| `[data-plugin-dnd="category:<id>"]` | 拖拽落点锚：段头与段内目录行 |
| `[data-plugin-dnd="plugin:<id>"]` | 拖拽落点锚：插件行 |
| `.adl-plugin-flat` | 列表模式的扁平列表容器（通用 `FlatEntryList`） |
| `.adl-plugin-flat__row` | 列表行（与书签列表行同高 28px、左内距 `--space-0-5` 一致） |
| `.adl-plugin-flat .adl-plugin-list__logo` | 行首 Logo 槽（20px 图标槽 + 14px 图片；比书签 favicon 的 16px 略小，因插件 logo 多为满版图形） |
| `.adl-plugin-flat-separator` | 列表模式的分类分组分隔行（与书签列表「子目录」分隔同款） |
| `.adl-plugin-list__slot` | 行末 18px 槽：状态点与「更多操作」同一位置互换，右侧不留空档 |
| `.adl-plugin-list__status` | 行末状态点（`.is-ok`/`.is-warn`/`.is-off`），悬停时淡出 |
| `.adl-plugin-list__hover` | 「更多操作」按钮（绝对定位铺满槽；默认 `opacity:0` + `pointer-events:none`） |
| `.adl-plugin-primary` | 主内容区（档案式布局：整页纵向档案，主区不滚动） |
| `.adl-plugin-placeholder` | 无插件界面时的占位（图标 + 「为什么没有界面」） |
| `.adl-plugin-archive` | **档案页**（主区唯一滚动容器）：纵向排列的插件档案（`role="region"`，名称「插件详情」） |
| `.adl-plugin-archive__hero` | 档案头部：大标题 + 一行事实（版本 / 分类）+ 状态行 |
| `.adl-plugin-archive__name` | 档案主标题（插件名，比行内名称大一号） |
| `.adl-plugin-archive__status` | 运行状态（点 + 文案；主区内只此一处，导航列插件行末另有状态点作速览；`.is-ok`/`.is-warn`/`.is-off`） |
| `.adl-plugin-archive__segmented` | 启用 / 停止 / 禁用三段切换（当前态 `is-active` + `aria-pressed`；圆角取 `--btn-radius`） |
| `.adl-plugin-archive__section` | 档案分组（插件界面 / 浏览器工具栏 / 权限 / 摘要），全部常驻不折叠 |
| `.adl-plugin-archive__section-title` | 分组标题：14px / 常规大小写，介于块内正文与档案大标题之间 |
| `.adl-plugin-archive__surface` | 插件自己的界面区块（高度由面板 `adl-panel-resize` 上报，不设最小高度；无界面时显示占位） |
| `.adl-plugin-archive__row` | 分组内一行（左标签 / 右开关，布尔项复用 `.adl-settings-toggle`） |
| `.adl-plugin-archive__table--caps` / `__table-cell--purpose` | 权限表四列（能力 / 作用说明 / 可用性 / 开关）；说明列单行**省略号**（省略落在内层 `span`，单元格本身是 flex）+ 原生 `title` |
| `.adl-plugin-archive__table-warning` / `.adl-capability-warning` | 可用性异常时的**圆形**警告图标（`IconAlertCircle`）与其 `HintCard` 说明卡（标题 / 原因；`__idrow` 内能力标识居中省略、复制按钮固定在该行最右端） |
| `.adl-plugin-archive__hint` | 分组说明文字（位于卡片**外侧**） |
| `.adl-plugin-archive__dl` | 摘要的键值表（分类、安全说明、版本、网页注入范围） |
| `.adl-plugin-archive__plain-list` / `__plain-item` | origin 纯文本列表（无边框、无底色） |
| `.adl-plugin-archive__footer` | 页脚：左侧版本 / 分类事实，右侧危险操作 |
| `.adl-plugin-removed` | 已卸载内置插件的主区：只放一个居中的轻量「恢复」按钮，档案其余部分不渲染 |
| `.adl-plugin-removed__restore` | 该「恢复」按钮（透明底、1px 边框、`--btn-radius` 偏直角；小号尺度，实测高 25px） |
| `.adl-plugin-tree__status.is-removed` / `.adl-plugin-list__status.is-removed` | 已卸载内置插件的墓碑状态点（中性灰，仍留在原分类；悬停不淡出） |
| `.adl-plugin-search` | 搜索模式容器（筛选区 + 搜索框 + 结果） |
| `.adl-tool-navigator__context--search` | 搜索模式的筛选区 + 搜索框容器（共享规则，底部分隔线横贯导航列） |
| `.adl-tool-search--navigator` | 搜索框本体（共享规则，与浏览器面板同款） |
| `.adl-multitree__empty` | 空态容器 |
| `.adl-empty-hint` | 空态/错误提示文本 |
| `.adl-confirm-overlay` | 授权确认弹窗遮罩（复用通用确认弹窗） |
| `.adl-confirm-dialog` | 授权确认弹窗主体，`role="dialog"` |
| `.adl-menu-item__hint` | 分类菜单「删除分类」尾部的 `!` 说明入口（悬停展示级联影响说明卡） |
| `iframe[title=插件名]` | 插件面板沙箱：`sandbox="allow-scripts"`，opaque origin |

## 导航区（票 09）

| 区域 | 内容 |
| --- | --- |
| 工具栏第一行 | 左：导航折叠（`aria-label="右侧面板-切换左侧边栏"`，`aria-pressed` 表示导航区当前可见）+ 视觉分隔线（与文件/变更/浏览器/终端同构，右侧即便暂无按钮也保留）。右：「更多操作」（`aria-label="更多操作"`）：打开选中插件目录 / 打开插件开发文档。**不含**导入/刷新/搜索/启停禁/卸载/排序 |
| 导航区第一行 | 左：全部展开/折叠（目录模式对全部分类含嵌套生效）+ 标题「插件」；右：插件总数（含 0）+ 刷新 |
| 导航区第二行 | 左：插件目录 / 插件列表 / 搜索插件（`aria-pressed` 标当前态）；右：目录模式「导入插件 + 新建分类」，列表模式「新建分类」（建为顶层，避免隐藏选中态误建嵌套），搜索模式无按钮 |
| 下方区域 | 随模式即时替换：目录模式为吸顶分类树（见下节）；列表模式为扁平列表（见「列表模式」）；搜索模式为筛选区 + 搜索框 + 结果（见「搜索模式」）。切换模式不丢失当前选中插件与详情 |

折叠导航区只收起左侧导航列，主区（插件详情与沙箱）保持可用，不会变成空白面板。折叠时整段导航列不渲染（不是靠 CSS 收窄），因此也没有对应的折叠态类名。模式选择持久化到 `adl:plugins.navigatorMode`（localStorage，全局一份）。

**导航列宽度可拖拽**：右边缘拖拽线范围 180–300px（与浏览器/终端/变更导航列一致），松手后宽度持久化到 `adl:plugins.navigatorWidth`。拖拽线挂在 `.adl-tool-navigator` 内部——`useNavigatorResize` 靠 `event.currentTarget.closest('.adl-tool-navigator')` 定位被拖拽容器。

## 「更多操作」菜单

| 菜单项 | 语义 |
| --- | --- |
| 打开选中插件目录 | 在系统文件管理器中打开当前**选中**插件的宿主只读副本目录（`PluginSummary.installDir`）。无选中插件时该项禁用——不会静默退回列表第一个。用户源目录只读，永不被修改 |
| 打开插件开发文档 | 把编译期内嵌的 APS 规范写到 `<数据根>/docs/plugin-spec/SPEC.md`，再在右侧**文件面板**打开该本地文件（内容不同即刷新；用户也可在资源管理器直接查看）。浏览器模式没有宿主文件系统，提示改用桌面端 |

「关于插件系统」已删除：它指向的仓库首页与「关于」组完全重复，零增量。

## 目录模式（票 10）

| 项 | 约定 |
| --- | --- |
| 树结构 | 默认分类（始终存在，承接未归属插件）+ 用户顶部分类 + 嵌套子目录 + 各分类下的插件；树行高 28px（`min-height`），段头 34px，缩进按层级（`data-depth` 每级 +14px） |
| 段头 | 顶层分类渲染为段头（`SectionHeader` + `.adl-multitree-entry__header`）；**不吸顶**（插件目录树不启用 `--sticky-headers`），段头随内容滚出视口 |
| 全部展开/折叠 | 导航区第一行按钮对全部分类（含嵌套）生效，写入 `adl:plugins.categoryExpanded` |
| 悬停 | 分类悬停隐藏计数、显示尾部「添加插件」「分类操作」图标按钮（「添加插件」归入该分类；「分类操作」见「分类菜单与级联删除」） |
| 右键 | 分类头右键与尾部「分类操作」打开同一份菜单（删除/重命名见「分类菜单与级联删除」） |
| 持久化 | 分类 `adl:plugins.categories`、归属 `adl:plugins.categoryByPlugin`、展开态 `adl:plugins.categoryExpanded`（均 localStorage） |

> 树渲染见票 10（段头 + 段内层级行）；「添加插件 / 新建分类」归属规则见票 14；拖拽重排见票 11；列表/搜索模式特化见 12/13；分类菜单与级联删除见「分类菜单与级联删除」。

## 拖拽重排（票 11）

内部拖拽走 **Pointer Events**（4px 阈值），不用 HTML5 DnD（与 Tauri 原生文件拖入互斥，见 ADR 0025）。

| 操作 | 语义 |
| --- | --- |
| 插件拖到分类头上（中段） | 改归属到该分类，排在分类已列顺序末尾（未单列的插件仍按登记表顺序排在其后） |
| 插件拖到另一插件上/下缘 | 在目标插件所在分类的同级序列里按前后插入 |
| 分类拖到另一分类头上（中段） | 成为该分类的嵌套子目录 |
| 分类拖到行上下缘 | 在同一层级按前后插入；**锚点可以是插件行**（目录落到插件行上下缘 = 插到该插件所在的同级位置） |
| 分类拖到树外空白 | 恢复为顶层分类（追加到顶层末尾） |

落点判定按行内三区：**上下缘各 25% 为插入带**（插到该行的同级兄弟位置），**中间 50% 为放入带**（分类行才有效；插件行中部无「放进插件」语义，判为无效）。

非法落点（父目录拖进自己或自己的后代——含「放入」与「插入」两条路径、分类拖到自身、分类落到插件行中部、光标落在自身行旁的缝隙）显示禁用指示并拒绝，**不改数据**；落点指示复用 `.adl-dnd-insert-line` / `.adl-dnd-into`（中性色，portal 到 body）。拖拽后分类顺序、归属、同级混合顺序分别持久化到 `adl:plugins.categories|categoryByPlugin|categoryOrder`。`categoryOrder` 的值是 `category:<id>` / `plugin:<id>` 的混合序列，子目录与插件共用一条顺序。

选择器：`[data-plugin-dnd="category:<id>"]` / `[data-plugin-dnd="plugin:<id>"]` 为落点判定锚，挂在**段头与行**上——不得挂在段包装上，否则段内空白会整块命中该分类。落点指示类见 `.adl-dnd-overlay` / `.adl-dnd-insert-line` / `.adl-dnd-into`。

## 列表模式（票 12）

| 项 | 约定 |
| --- | --- |
| 行结构 | 行首兜底图标 + 插件名称 + 所属分类路径（`A / B`，未归属显示默认分类名）；不显示类型文字标注。行是原生 button，指针与 Enter/Space 均可选中；可访问名含名称、分类路径、状态与是否已同意 |
| 状态点 | 只在行末（`is-ok` 启用 / `is-warn` 停止 / `is-off` 禁用，`role="img"` + `aria-label`）；鼠标悬停或键盘聚焦该行时透明隐藏，让位「更多操作」图标按钮 |
| 选中 | 点击行选中，详情与沙箱在主区展示；`.is-selected` 高亮（与目录树同用 `--accent-soft`） |
| 更多操作 | 行末悬停/聚焦出现的图标按钮（`opacity` 切换，仍在 tab 序内；右键行同样打开生命周期菜单） |
| 空态 | 无插件时提示独占列表滚动区，水平与垂直居中；换行逐行居中（`adl-plugin-tree__empty-hint--fill`）。目录模式的空分类提示只做水平居中 |

> 列表 logo 优先渲染插件清单声明的 `icon`（`.adl-plugin-logo__img`，经 `panelUrl(id, icon)` 取资源）；未声明或加载失败时回落**兜底图标**（`.adl-plugin-list__logo`）。列表模式不参与拖拽（拖拽仅目录树，票 11）。

## 搜索模式（票 13）

| 项 | 约定 |
| --- | --- |
| 入口 | **空登记表下也能进入**：渲染分支里搜索模式先于空态判定，筛选区与搜索框常驻（与浏览器面板一致）；加载期仍显示加载行 |
| 布局 | 筛选区 + 搜索框装在 `.adl-tool-navigator__context--search` 容器内（与「右侧浏览器面板 → 搜索标签」同一套 padding / 渐变底 / 底部分隔线，声明在共享 `files-navigator.css`）；结果列表在其下，只有列表滚动 |
| 搜索框 | 与浏览器面板搜索框同款：平底无边框、28px 高、focus 不描环。下方那条分隔线就是容器的 `border-bottom`，横贯整个导航列宽度 |
| 三档筛选 | 启用 / 停止 / 禁用各一个按钮，显示该档当前数量；可任意组合多选，再次点击已选项取消；取消全部即显示全部。三个按钮严格等长等宽（`repeat(3, minmax(0,1fr))`） |
| 筛选按钮尺寸 | 与浏览器 / 变更面板**完全一致**：40px 高、平底 `--bg-elevated`、悬停只换底色、激活态透明融底 + 标签加粗。本体声明只有一份（`files-navigator.css` 的 `.adl-tool-navigator__summary-stat`），面板不得各自覆盖 |
| 结果计数提示 | **不显示**「筛选结果 N 项」一类提示行——结果列表本身就是反馈，空结果由空态文案承担 |
| 筛选持久化 | `adl:plugins.statusFilter`（localStorage，数组）；非法成员读侧逐个过滤 |
| 查询 | 按插件**名称或标识**实时过滤，大小写不敏感；查询为瞬态（不入库）。**空查询不列任何插件**，只显示搜索提示（`pluginSearchHint`） |
| 叠加 | 查询与三档筛选同时生效 |
| 空态 | 空查询提示（`pluginSearchHint`）与无结果提示（`pluginSearchNoResults`）在结果区剩余高度内水平、垂直居中；换行逐行居中 |
| 结果行 | 与列表模式同款（兜底图标 + 名称 + 路径 + 状态点 + 悬停更多操作） |

选择器：`.adl-plugin-search`（容器）、`.adl-tool-navigator__context--search`（筛选区 + 搜索框容器）、`.adl-tool-search--navigator`（搜索框，共享）；筛选按钮复用 `.adl-tool-navigator__summary-stat`（`aria-pressed` 标当前态）。

> **跨面板契约**：`src/styles/status-filter-consistency.test.ts` 锁住「三面板筛选按钮单一真源」「悬停只换底色」「激活态标签加粗」以及「搜索区/搜索框只在共享样式表定义一份（全量扫描 rightpanel 样式表，防止无作用域规则被其它文件按 import 顺序覆盖）」。

## 添加插件与新建分类（票 14）

| 项 | 约定 |
| --- | --- |
| 归属规则 | **未选中分类**：导入进默认分类、新建分类为顶层目录，点空白处可取消选中；**选中某分类**：导入进该分类、新建分类为其嵌套子目录（默认分类也可作父级建子目录）。两个入口（导航按钮、分类悬停「添加插件」）行为一致 |
| 选中分类 | 单击分类头即选中（高亮 `is-selected`、`aria-selected`）；单击行本体同时切换展开（与文件面板目录行一致）；`chevron` 只负责展开/折叠，不改变选中 |
| 新建后 | 自动展开（含父分类）并选中新分类，树同步可见（空分类因「选中」而渲染） |
| 默认分类 | 始终存在、承接未归属插件；不可被普通删除流程移除 |
| 命名 | 「新建分类」弹出命名对话框（复用 `adl-prompt-modal`，Enter 提交 / Escape 取消），空名回落默认名 |

> 归属落盘：导入选中分类时写入 `pluginCategoryByPlugin`；未选中时不写入（取值缺省即默认分类）。分类列表持久化 `adl:plugins.categories`，展开态 `adl:plugins.categoryExpanded`。

## 面板沙箱与消息总线

| 项 | 约定 |
| --- | --- |
| 桌面资源 | `plugin://` 协议；当前仅 Windows 桌面（`http://plugin.localhost/<id>/<path>`），CSP `frame-src http:` 已覆盖 |
| 浏览器资源 | `GET /plugin-asset?id=<插件标识>&path=<相对路径>` |
| iframe | `sandbox="allow-scripts"`（不带 `allow-same-origin`）→ opaque origin，读不到宿主 Cookie/localStorage/全局对象；资源响应另带 `Content-Security-Policy: sandbox allow-scripts; connect-src 'none'`（禁止插件自行 fetch 本地服务，能力只能走总线），防止被顶层打开后以 ad-server 源执行 |
| 挂载时机 | 只在插件 tab 激活 + 选中 `enabled/stopped` 插件时挂载；切走即卸载销毁 |
| 消息总线 | 插件 `postMessage` → 宿主校验 `event.source` 与 `event.origin === "null"` → 按方法所需能力查授权 → 调用宿主桥接（异步）→ 回复 |

当前总线方法：

| 方法 | 参数 | 返回 | 必需能力 |
| --- | --- | --- | --- |
| `host.info` | — | `{ busVersion, pluginId, version, grants }` | 无 |
| `plugin.storage.get` | `{ key }` | `{ value: string \| null }` | `plugin.storage` |
| `plugin.storage.set` | `{ key, value }` | `{}` | `plugin.storage` |
| `plugin.storage.delete` | `{ key }` | `{ deleted: boolean }` | `plugin.storage` |
| `browser.inject` | — | `{ dispatched, skipped, url }`（桌面）；浏览器模式 `NOT_SUPPORTED` | `browser.contentScript` |

`browser.inject` 桌面端把插件的声明式脚本注入当前活动标签页并返回上述结果；浏览器模式没有 DOM 注入通道，返回 `NOT_SUPPORTED`。**授权判定先于执行**：未授权时一律
`PLUGIN_CAPABILITY_DENIED`；参数不合法时返回 `PLUGIN_BAD_PARAMS`，都不会触达宿主存储。
完整的清单字段、总线契约与生命周期语义见 [APS 规范](../../../../plugin-spec/SPEC.md)。

## 插件私有存储

- 键值表在 `plugins.db` 的 `plugin_storage(plugin_id, key, value, updated_at)`，主键是
  `(plugin_id, key)`：两个插件用同一个键名互不干扰，跨插件读取在 SQL 层就不成立。
- 插件只能经总线读写自己的命名空间：`plugin_id` 由宿主从沙箱上下文填入，请求参数里
  没有「别人的 id」这个字段；沙箱是 opaque origin 且资源响应禁止 `connect`，摸不到宿主数据库。
- 配额取自清单 `plugin.storage.quotaKb`，缺省 5120 KB。写入前按「同插件其它键的字节和 +
  本次值」判定，超限直接失败且**不覆盖原值**；覆写同一个键不重复占额。
- 卸载插件时连同其存储行一起删除（同一事务），重新导入不继承上个身份的数据。
- 键要求非空、无控制字符、不超过 256 字节；值必须是字符串。

隔离的边界：跨插件不可读靠「沙箱是 opaque origin + 资源响应禁止 connect + 宿主按身份代发」，
而不是 HTTP 层鉴权——ad-server 的本地路由对同机调用方不设防（见「已知限制」）。因此同机的
其它进程可以冒用任意插件标识读写存储；这一点随本地服务鉴权一并收口。

## 网页内容脚本（`browser.contentScript`）

插件在清单里声明内容脚本后，其脚本只会被注入到**声明的 origin 范围内**的页面。

| 项 | 约定 |
| --- | --- |
| 声明形态 | 能力条目带 `matches`（origin 范围）、`js`（必填）、`css`（可选）；`matches` 形如 `scheme://host[:port]/path` |
| scheme | 只接受 `*`（仅 http/https）、`http`、`https`；其它写法在导入时被拒 |
| host | 支持 `*`（任意主机）与 `*.` 前缀（任意子域，不含裸域本身） |
| 端口 | 声明里写了端口就要求精确相等；不写表示不限端口 |
| path | 按 glob 比对：`*` 匹配任意长度（含 `/`），`?` 匹配单个字符 |
| 注入时机 | 桌面端在浏览器标签页加载完成时自动注入；判定每次都重新走登记表 |
| 判定顺序 | 已启用 → 已授权 `browser.contentScript` → origin 命中；任一不满足都不执行任何代码 |
| 非 http(s) 页面 | `file:` / `data:` / `about:` 一律不注入 |
| 注入位置 | 页面主世界（与页面脚本同权）；宿主在页面加载完成后注入，此时通常直接执行，若页面仍在解析则等 `DOMContentLoaded` |

未注入时的原因（总线与宿主日志共用同一组字符串）：

| 原因 | 含义 |
| --- | --- |
| `NOT_ENABLED` | 插件未启用（`disabled` / `stopped` 都算） |
| `NOT_GRANTED` | 未授权 `browser.contentScript`（撤销授权后立即生效） |
| `ORIGIN_MISMATCH` | 页面 URL 不在声明范围内 |
| `SCRIPT_UNREADABLE` | 脚本文件缺失、超限或不是 UTF-8 |
| `PLUGIN_UNAVAILABLE` | 批量判定中该插件未安装/已卸载（陈旧激活 id）；不影响同批其它插件 |

总线方法 `browser.inject`（需 `browser.contentScript` 授权）请求把该插件声明的脚本
注入**当前活动浏览器标签页**，返回 `{ dispatched, skipped, url }`；`dispatched` 只表示
WebView 已接收 `eval`，脚本是否实际执行以页面内表现为准。注入内容来自清单声明，
插件不能在运行时传代码。浏览器模式没有 DOM 注入通道，该方法返回 `NOT_SUPPORTED`。

## 交互

- **导入插件**：`aria-label="导入插件"` 的工具栏按钮 → 原生目录选择器 → 导入并刷新列表。
  清单不合法时错误文案显示在列表区域顶部，不写入登记表。
- **刷新**：`aria-label="刷新插件列表"` 的工具栏按钮，仅重新读取登记表，不扫描插件目录。
- **徽标**：工具切换器上的插件 tab 徽标为「待处置数」（未完成授权确认的插件数），为 0 时不显示。
- **首次启用**：导入即视为已知情（`consented=true`），启用不弹授权向导；第三方插件的能力默认全关，
  由用户在详情页「权限」表里逐项开启。内置插件出厂与「恢复」都是全授权。
- **逐项授权**：详情页勾选 / 取消勾选即生效（无二次确认）；只接受清单里声明过的能力，不能借接口扩权。
- **浏览器模式**：导入按钮禁用并提示「浏览器模式不支持导入插件，请在桌面端导入后再回到这里查看」；若绕过按钮直接调用，返回 `NOT_SUPPORTED` 而不是静默失败。
- **能力可用性**：详情页对每项声明能力只在**异常时**画出圆形警告图标（可用时该列留空，不再铺「本环境可用」正向文案）。判定来自桥接层同步方法 `capabilityUnsupportedReason(capabilityId)`（桌面端全部可用；浏览器模式把 `browser.contentScript` 标为不可用并提示「浏览器模式不支持网页注入」），面板 UI 与私有存储两端都可用；悬停 / 点击图标展开项目统一的 `HintCard` 说明卡（标题 + 原因 + 能力标识 + 复制说明）。消费端据此展示而不是等调用失败才暴露差异，也不用 `isTauri` 自行推断环境差异。

## 生命周期与操作入口（票 15）

持久化状态是三态 `enabled / stopped / disabled`；运行态（running / error）由宿主派生、不落库。

| 操作 | 语义 |
| --- | --- |
| 禁用（`disabled`） | 不运行、不挂载面板；**保留**授权、宿主副本与插件存储 |
| 停止（`stopped`） | 不注入内容脚本，但面板沙箱仍可挂载；保留授权与存储 |
| 启用（`enabled`） | 需宿主副本存在；导入即视为已确认，启用不再弹授权向导 |
| 卸载 | 删除登记项、授权、宿主副本与存储命名空间；**不触碰用户源目录**，源目录需用户自行删除 |
| 清空本插件数据 | 只删该插件的全部私有存储键；登记项、授权与副本保留，下次启用从空存储开始 |
| 版本变更 | 重新导入不同版本时替换副本并回到 `disabled`；授权清空，需在「权限」表重新逐项开启 |

操作入口两处同源，执行后状态点、筛选计数与主内容区同步更新：

| 入口 | 位置 |
| --- | --- |
| 主内容区动作条 | 插件详情顶部「启用 / 停止 / 禁用 / 卸载」四项；当前状态对应的按钮高亮（`aria-pressed`）并显示「当前状态」 |
| 插件右键菜单 | 目录树插件行与列表/搜索行右键，或行末「更多操作」：四项操作 +「清空本插件数据」+「复制 ID」+「卸载」（危险项） |

只有卸载与「清空本插件数据」会弹二次确认；权限开关与三态切换都即时生效，没有确认对话框。

- 禁用或停止不会清除任何数据：重新启用后授权、副本与存储原样恢复。
- 卸载是不可恢复操作：删除 `plugins/<id>/` 副本与 `plugin_storage` 对应行，重装同一 id 也不会继承旧数据。
- 副本被外部删除后再点启用会被拒绝（提示重新导入），避免出现“已启用但打不开”的插件。
- 版本变化不静默升级：只在新版本被显式重新导入时发现；授权清空后需在「权限」表重新开启。

接口：`POST /plugin/status`（三态切换）、`POST /plugin/grants`（逐项授权 / 撤销）、`POST /plugin/uninstall`（卸载）。桌面与浏览器模式共用同一组路由；浏览器预览（ad-server 不可达）没有登记表，卸载回 `NOT_SUPPORTED` 而不是伪造成功。

## 主内容区摘要（票 17）

原左侧下「选中插件 · 摘要」不再单独存在；它承载的信息并入主内容区档案页的**摘要分组**。

| 摘要项 | 内容 |
| --- | --- |
| ID | 插件标识（等宽单行 + 复制按钮；与右键菜单「复制 ID」同源） |
| 所属分类 | `A / B` 路径（未归属 → 默认分类名） |
| 安全说明 | 「不受信任，按插件隔离」 |
| 版本 | `v<版本>` |
| 网页注入范围 | origin 纯文本列表；无声明时显示「未声明网页注入范围」 |

插件不区分「域」：所有插件同等对待，归属完全由用户自建分类决定，因此摘要里没有域 / 出厂标识。

运行状态**不在摘要里**：它只在档案顶部的状态行出现一次（状态点 + 文案），摘要因此不会与状态行重复。能力授权也不在摘要里，而是「权限」分组逐项列出。

选择器：`.adl-plugin-archive__status`（状态行）、`.adl-plugin-archive__dl`（摘要键值表）、`.adl-plugin-archive__table-row`（权限行）、`.adl-plugin-archive__plain-item`（origin 文本）。

## 分类菜单与级联删除（票 16）

分类右键或分类头尾部「分类操作」打开同一份菜单：

| 菜单项 | 语义 |
| --- | --- |
| 新建子分类 | 先选中该分类，再开命名对话框，按归属规则建为其嵌套子目录 |
| 在此添加插件 | 选中该分类并把导入的插件归入它（与悬停「添加插件」同源） |
| 重命名 | 复用新建分类的命名对话框，初值为当前名称；默认分类禁用 |
| 删除分类 | 危险项，尾部 `!` 说明卡；默认分类禁用 |

**`!` 说明卡**（悬停展示，沿用项目既有菜单说明卡 `adl-menu-item__hint` + `HintCard`）三条要点：该分类及其所有嵌套子目录一并删除、分类下的插件不删除而是移到「默认分类」、操作不可撤销。点击 `!` 本身只展示说明，不触发删除。

删除前还有二次确认弹窗（标题「确认删除分类」）。实际行为与说明严格一致：

- 级联：目标分类 + 全部嵌套子目录一起消失（`pluginCategoryCascadeIds`）。
- 插件：登记表条目不动，归属映射被清空 → 缺省回落默认分类；分类内顺序表一并丢弃。
- 若被删分类正处于「选中分类」状态，选中态清空。

选择器：`.adl-menu-item__hint`（`!` 说明入口）、`.adl-confirm-dialog`（二次确认）；菜单项 `aria-label` 为「删除分类」「重命名」「在此添加插件」。

## 快捷键与菜单

| 入口 | 键位 / 位置 |
| --- | --- |
| 命令 `view.plugins` | `Ctrl/Cmd + Shift + X` |
| 标题栏「视图」菜单 | 「打开插件面板」 |
| 右侧工具切换器 | terminal 与 settings 之间的「插件」tab |

## 已知限制

- **撤销授权不会撤回已注入的脚本**：撤销后不再注入新的页面，已打开的页面要等重新加载
  才不再执行；界面文案按「需重载页面」说明。
- **内容脚本与页面脚本同权**：脚本在页面主世界执行，能看到页面自身的全局对象；在
  https 远程页面上也继承该页面已有的 `core:default` IPC 能力（页面本来就能做的），
  但拿不到插件授权、存储与总线以外的东西。宿主不向它传任何上下文对象。

- 授权与生命周期接口（`/plugin/status`、`/plugin/grants`、
  `/plugin/storage/clear`、`/plugin/uninstall`）与 ad-server 的其它本地路由一样
  **没有鉴权**（见 `SECURITY.md`）。插件沙箱 iframe 与该服务同机，理论上可自行调用授权接口；
  本地服务鉴权尚未收口，票 07 只做能力可用性展示与四端语义一致性。
- 撤销授权只影响后续导航：已注入的内容脚本需要重载页面才会停止，界面文案已按此说明。
