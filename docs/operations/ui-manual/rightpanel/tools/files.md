# 文件工具面板

> 文件浏览器、编辑器和预览面板。

## 容器选择器

| 选择器 | 说明 |
|--------|------|
| `#files-panel` | 文件面板容器 |
| `.adl-tool-panel--files` | 文件工具面板根节点 |
| `.adl-tool-surface--files` | 文件面板主布局容器 |

---

## 文件树

> 多工作区文件树（MultiWorkspaceFileTree）
>
> 文件面板同时展示多个工作区的文件结构。每个工作区为一个独立可展开/折叠的条目，支持置顶排序、拖拽重排和隐藏操作。
>
> 文件树按真实目录结构展示全部条目（含 `.git`、`node_modules`、`out`、构建产物等，不按忽略规则隐藏）；工作区与目录在展开时按目录加载该目录的全部直接子项（不一次加载整棵树，无全局节点预算）；符号链接/junction 目录按目标展示并带循环防护；`node_modules` 内包管理器符号链接目录只显示节点、不展开副本内容（真实 `.pnpm` 目录正常展示）。加载较慢时目录行/工作区头显示圆圈旋转指示；加载指示延迟约 150ms 出现，且一旦出现至少停留约 300ms，快加载不闪烁。

### 定位选择器

| 优先级 | 类型 | 选择器 |
|--------|------|--------|
| 1 | CSS | `.adl-multitree` |
| 2 | CSS | `.adl-multitree-scroll` |
| 3 | CSS | `.adl-multitree-entry` |

### 工作区条目

| 选择器 | 说明 |
|--------|------|
| `.adl-multitree-entry` | 单个工作区条目 |
| `.adl-multitree-entry__header` | 条目头部（整体 hover/active 背景） |
| `.adl-multitree-entry__expand-btn` | 展开/折叠按钮（▶/▼） |
| `.adl-multitree-entry__name` | 工作区名称（截断显示） |
| `.adl-multitree-entry__actions` | 悬停时浮现的操作按钮组 |
| `.adl-multitree-entry__menu` | ⋮ 按钮弹出的菜单卡片 |
| `.adl-multitree-entry__tree` | 展开后的文件树容器 |
| `.adl-multitree-entry.is-current` | 当前活跃工作区 |
| `.adl-multitree-scrollbar` | 自定义滚动条轨道 |
| `.adl-multitree-scrollbar__thumb` | 自定义滚动条滑块 |

### 操作

#### 展开工作区文件树（点击名称区域）

```javascript
// 点击名称区域切换展开/折叠
await page.locator('.adl-multitree-entry__namezone').first().click();
await page.waitForSelector('.adl-multitree-entry__tree .adl-filetree');
```

```javascript
// 也可点击左侧文件夹图标触发展开
await page.locator('.adl-multitree-entry__expand-btn').first().click();
await page.waitForSelector('.adl-multitree-entry__tree .adl-filetree');
```

#### 右键打开更多操作菜单

```javascript
// 右击名称区域弹出菜单
await page.locator('.adl-multitree-entry__namezone').first().click({ button: 'right' });
await page.waitForSelector('.adl-multitree-entry__menu');
```

> 菜单与「⋮ 更多操作」是同一份：包含「粘贴」。剪贴板为空时「粘贴」置灰；有内容时把剪切/复制的目录或文件放到该工作区根目录（同区走复制/移动，跨区走跨区复制/移动，失败保留剪贴板）。
>
> 未保存编辑的灰色圆点（`.adl-filetree__dirty-dot`）按工作区隔离：只显示在正在编辑文件所属工作区的节点上，其它工作区的同名文件不会串亮。

#### 切换到工作区

```javascript
await page.locator('.adl-multitree-entry__name').filter({ hasText: 'notes' }).click();
```

#### 悬停显示操作按钮

```javascript
await page.locator('.adl-multitree-entry__namezone').first().hover();
await page.waitForSelector('.adl-multitree-entry__actions button', { state: 'visible' });
```

#### 打开更多操作菜单

```javascript
// 先悬停显示操作按钮
await page.locator('.adl-multitree-entry__namezone').first().hover();
// 点击 ⋮ 按钮
await page.locator('.adl-multitree-entry__actions button[aria-label="更多操作"]').click();
await page.waitForSelector('.adl-multitree-entry__menu');
```

#### 工具栏操作

| 按钮 | 位置 | aria-label | 说明 |
|------|------|------------|------|
| 展开/折叠全部 | Row 1 左 | 展开全部/折叠全部 | 展开全部仅展开各工作区及其根直接子项（第一层，不递归）；折叠全部收起已展开目录 |
| 刷新 | Row 1 右 | 刷新 | 刷新所有工作区及已加载目录的文件树；检索文件模式下随后用当前窗口上限原位重跑内容检索 |
| 文件树 | Row 2 左 | 文件树 | 切换到文件树视图 |
| 文档大纲 | Row 2 左 | 文档大纲 | 切换到文档大纲视图 |
| 新建文件 | Row 2 右 | 新建文件 | 创建新文件 |
| 新建文件夹 | Row 2 右 | 新建文件夹 | 创建新文件夹 |

```javascript
await page.click('button[aria-label="展开全部"]');
await page.click('button[aria-label="刷新"]');
await page.click('button[aria-label="新建文件"]');
```

#### 拖拽（放入 / 插入）

> 仅「文件」面板的文件树按钮模式启用；右侧「变更」面板**不支持**拖拽（只共享目录显示顺序）。拖拽走 Pointer Events（4px 阈值 + `elementFromPoint`），不是 HTML5 DnD。

| 操作 | 触发 | 结果 |
|------|------|------|
| 放入（Drop Into） | 拖到目录行中部 / 工作区标题中部 | 移动到该目录 / 该工作区根 |
| 插入（Reorder Insert） | 目录行按上/下 20% 区、文件行按中线二分 | 移动到目标父目录并写入自定义顺序 |
| 工作区重排 | 拖工作区标题到另一标题的上/下 | 仅非置顶区重排；置顶、自身、置顶区边界 → 非法 |
| 跨工作区 | 拖到其它工作区标题或其目录 | 走跨区**移动**（复制请用右键「复制 → 粘贴」） |

- 非法目标：目录拖进自己的子孙、拖到自身、目标工作区不可用；只显示 `cursor: not-allowed`，不渲染指示器。文件行只有「前/后插入」，不存在「放入文件」。
- 顺序持久化：`adl:files.childOrder`（键 = 工作区路径 + 目录相对路径），默认仍是「目录优先 + 名字」，手动排序后允许目录/文件混排。
- 选择器：`.adl-multitree--dnd`（开启类）、`.adl-dnd-overlay`、`.adl-dnd-insert-line`（插入线，`z-index: 10000`）、`.adl-dnd-into`（放入高亮，直角、`z-index: 9997`）、`.adl-browser-dnd-lift--tree`（抬起副本，整行宽、不放大）。

### 文件树节点（虚拟化 FileTree）

> 文件面板与变更面板共用同一套虚拟化 FileTree 组件。所有 `.adl-filetree` 选择器在 [变更面板的「文件树」节](./changes.md#文件树) 中有完整定义。

#### CSS 变量

| 变量 | 计算方式 | 作用 |
|------|----------|------|
| `--adl-tree-indent` | `(depth - 1) × 14px`，注入每个 `<li>` | 缩进 + `::before` 水平位置 |
| `--adl-trunk-height` | `(visibleDescendants + 1) × 28px`，注入展开目录的 `<li>` | 垂直连接线溢出 28px 到达最后一个子项 |
| `--adl-filetree-hover-offset` | 滚动条宽度（自适应） | 行 padding 右偏移，保持 hover 全宽 |

#### 树干线溢出原理

展开目录的 `::before` 使用 `height: var(--adl-trunk-height); bottom: auto` 替代 `top:0; bottom:0`，溢出父 `<li>` 边界在下方子项区域绘制连续竖线。文件节点隐藏 `::before`，树干线由其父目录的溢出 `::before` 提供。

#### 悬停传播

| 类 | 说明 |
|----|------|
| `.is-hovered-by-ancestor` | 悬停目录时，所有可见后代节点获得此类，触发 `.adl-filetree__toggle` 图标高亮（`color: var(--text-primary)`） |

计算逻辑：JS 从悬停目录在 `flatNodes` 中向后扫描，收集深度更大的所有可见后代。

#### 选中态（强选中 / 弱选中）

文件树节点有两种选中视觉，语义不同、可同时命中同一节点。选择器定义见 [变更面板「文件树」节](./changes.md#文件树)（`.is-selected` 强选中 / `.is-weak-selected` 弱选中）。

- 点击文件会使其成为编辑器打开文件，强选中与弱选中同时落在该节点：此时仍显示淡蓝弱选中以标识"被当前编辑器打开"（弱选中样式优先于强选中）。
- 右键"多选"分组只收集真正被强选中（`.is-selected`）的节点，弱选中（编辑器打开文件）不进入多选集合，避免误作用到两个节点。
- Files 与 Changes 共用同一 `FileTree` 组件，该弱选中行为对两面板同时生效。

---

## 空态

> 文件面板左侧导航器在无工作区时的提示。

- 无任何工作区：显示「点击顶部标题栏 [添加工作区图标] 按钮添加工作区」，图标复用标题栏「添加工作区」的 `IconFolderPlus`。
- 定位选择器：`.adl-empty-hint`、`.adl-empty-hint__inline`、`.adl-empty-hint__icon`、`.adl-multitree__empty`。
- 文字样式：`--text-muted` / `--text-xs`，水平居中；图标颜色 `--text-secondary`。
- 布局：该提示独占左侧导航器的滚动视口，水平与垂直都居中；换行后每一行也水平居中（依赖 `.adl-empty-hint` 基线的 `text-align: center` 与 `.adl-multitree-scroll > .adl-multitree` 的高度下限）。

---

## 搜索

> 文件搜索功能

### 定位选择器

| 优先级 | 类型 | 选择器 |
|--------|------|--------|
| 1 | aria-label | `input[aria-label="检索文件"]` |
| 2 | CSS | `.adl-search-panel input` |

### 操作

```javascript
await page.fill('input[aria-label="检索文件"]', 'test');
await page.click('button[aria-label="搜索"]');
```

### 行为（事项 33–46 落地）

- 范围分段：`内容`走后端全文检索（防抖），`文件`走后端文件名检索目标工作区全部真实条目（不依赖已加载树；`ab`/`.*` 开关在文件范围禁用；结果按全局显示上限合并最多 200 条命中，超限显示部分提示；忽略分层与内容范围一致）。
- 检索绑定工作区：默认跟随文件面板高亮工作区（进入检索即绑定，切换即作废旧结果会话、保留检索词）；可在检索设置「绑定设置」切为固定工作区（持久化，切换/重启不变）。输入框占位为"`工作区名` 检索"。
- 内容范围不设文件大小上限（ripgrep 式：流式扫描，二进制 NUL 跳过，非 UTF-8 尽力匹配，超 8MB 单行截断）；大文件命中可正常搜出，点击命中用检索工作区打开（与后端当前不一致时走显式工作区）。
- 结果区空态：未输入显示"输入关键词…"（小字居中），已键入未回车显示"回车确认"；输入框清空即提交清空，设置保存不再重跑旧词。
- 内容片段点击：内容区就绪才呈现（无中间态）；命中消失标「已失效」且不跳转；移位自动重定位；已打开文件点其他片段直接揭示。
- 选项变更（`Aa`/`ab`/`.*`）即用当前检索词重搜；切换工作区清空旧结果。
- 文件打不开：内容区显示友好错误（标题＋路径＋原因＋重试），不回退旧内容。

### 结果分页窗口（事项 5 落地；步长/上限可自定义，事项 4/21/26）

- 内容范围命中超过单页（默认 200，可在检索设置自定义）时，结果区底部显示窗口行：`已显示 N 条，结果未取尽` + 「加载更多」（+步长）+ 「显示全部」（一次性提到用户上限，默认安全阀 5000）+ 「!」说明卡（悬停/点击弹出，说明上限成因、两按钮区别、到顶行为与扫描范围提醒）。
- `hasMore` 来自后端精确值（后端多探一条判定），非"等于上限即视为截断"的保守推断；取尽时显示 `已显示全部 N 条` 且按钮隐藏；检索进行中两按钮禁用。
- 窗口行仅在**内容范围**显示；文件范围有自己的 `searchFilePartial` 提示（两者不并列）。
- 到达用户上限后即使后端仍报"还有更多"，两按钮隐藏（已到上限，帮助卡引导收窄关键词）。
- 检索设置里改了步长/上限并保存后，若当前有检索内容会按新设置立即重新检索（新检索语义，窗口重置为新步长），无需再点加载更多。

### 检索设置（检索设置弹窗，事项 1–4/10–27 落地）

- 入口：检索文件模式工具栏标题「检索」右侧齿轮按钮（`button[aria-label="检索设置"]`，图标 12px）；弹窗居中（X/背景/Esc/关闭按钮关闭，打开聚焦面板、关闭回焦）。
- 三 tab（下划线导航，与 Git 可视化热力聚合图同款共享组件）：「忽略文件设置」/「限制设置」/「绑定设置」；标题右侧说明图标内容按 tab 切换（分节说明卡；绑定 tab 无说明图标，正文已有说明行）。
- 忽略文件设置：`.gitignore` 开关（默认开，类 git 语义自动合并）+ 按工作区切换 + 内嵌勾选树（三态勾选框最左成列，目录默认折叠、展开时按目录加载直接子项，大树虚拟化渲染）；空工作区只显示提示文案（开关与展开/折叠按钮隐藏）；手动名单 ∪ `.gitignore` 并集生效；另有内置保护始终跳过 `.git` 与 Adl 自产日志/缓存目录（文件树仍展示），关闭某工作区 `.gitignore` 后 `out`/`node_modules`/`target` 等目录可被检索（除非手动忽略）；文件名/内容两种范围都过滤；按工作区持久化。
- 限制设置：每页条数（50~1000）+ 最大显示条数（200~20000，超 5000 黄条警告）；填小自动提下限、填大压上限、填错/清空恢复原值；`page ≤ max` 不变量保存时强制。
- 绑定设置：「跟随工作区」（进入检索即绑定高亮）/「固定工作区」（持久化指定工作区）双按钮（居中）+ 固定下工作区按钮；保存落盘并按新绑定重搜。
- 页脚：关闭 + 保存；保存反馈为 保存→loading→打勾（1200ms）→恢复；弹窗内修改只写草稿，关闭即丢弃。

#### 检索设置选择器

| 优先级 | 类型 | 选择器 |
|--------|------|--------|
| 1 | aria-label | `button[aria-label="检索设置"]`（工具栏齿轮入口） |
| 2 | CSS | `.adl-search-settings__tablist`（tab 导航区，居中） |
| 3 | CSS | `.adl-search-ignore__scroll`（忽略树容器，max-height 360px，内层滚动） |
| 4 | CSS | `.adl-search-ignore__check`（行首勾选框列） |
| 5 | CSS | `.adl-search-settings__input`（限制输入框，右对齐） |

### 加载态与刷新重检索

- 回车确认后防抖窗口内即显示悬浮"检索中..."，不再先闪现"无结果"。
- 加载态为悬浮层（`.adl-search-loading--overlay`，`absolute inset:0` + 半透明底 + `pointer-events:none`）：覆盖结果区上方、不占据文档流，已显示内容原位不动且仍可点击（误导航由点击校验＋重定位＋「已失效」标记纠正）；初次检索、「加载更多」/「显示全部」、「刷新全部」重检索共用。
- 窗口行始终单行不换行：黄色文本左贴边（窄宽省略截断，`title` 悬停看全文），「加载更多」+「显示全部」+「!」包入右侧按钮组右贴边；两文字按钮无边框、文字常驻主题高亮、悬停灰底。
- 检索文件模式下点「刷新全部」：先刷工作区树，再用当前窗口上限原位重跑内容检索（文件增删/改名/内容变更后手动更新结果，避免「已失效」残留）；文件范围改为后端独立文件名检索（按当前绑定工作区、词条与忽略设置运行），不再依赖已加载树；退出检索模式后文件树显示的即刚刷新的树。

#### 分页窗口选择器

| 优先级 | 类型 | 选择器 |
|--------|------|--------|
| 1 | CSS | `.adl-search-limit`（窗口行） |
| 2 | CSS | `.adl-search-limit__action`（加载更多 / 显示全部按钮） |
| 3 | CSS | `.adl-search-limit__help`（「!」说明入口） |

### 落点高亮（事项 1–4 落地）

- 点击内容片段跳转后，预览模式（Markdown）以**预览面内常驻覆盖层**高亮目标行：直角左侧警示竖线 + 黄色行背景，横向铺满并与预览面左右边缘贴合（`.adl-reveal-highlight`，视口夹层 `.adl-reveal-highlight-viewport` 裁剪溢出，本面板带 `--warning` 变体；与设置面板搜索跳转共用同一实现，见 `frontend/src/app/utils/revealHighlight.ts`）。
- 目标距可视区中心超过 1.5 屏时瞬时定位，否则平滑滚动；高亮约 1.4s 后淡出。
- 闪烁仅在**检索文件模式**出现（含其文档大纲子模式）；文件/变更面板的文档大纲导航只定位不闪烁。
- 编辑器链路（code/text 文件）跳转采用"渲染实测闭环 + 语言扩展就绪闸门"：以渲染后几何校验落点、连续两次居中且字体就绪才揭示（定位帘遮盖过程），远端大行号首次点击即精准。

---

## 编辑器与预览

> CodeMirror 编辑器与 Markdown 预览

### 定位选择器

| 优先级 | 类型 | 选择器 |
|--------|------|--------|
| 1 | CSS | `div[data-testid="editor-shell"]` |
| 2 | CSS | `div[data-testid="editor-shell"] .cm-editor` |
| 3 | CSS | `.adl-tool-editor__surface--preview` |

### 操作

#### 获取当前编辑器可见内容

```javascript
const content = await page.locator('div[data-testid="editor-shell"] .cm-content').textContent();
```

#### 编辑文件

```javascript
await page.locator('div[data-testid="editor-shell"] .cm-content').click();
await page.keyboard.type('new content');
```

#### 切换预览/编辑

```javascript
await page.locator('.adl-tool-context__group--files-actions .adl-tool-context__iconbtn').first().click();
```

- 「编辑文件」模式：文本/代码/Markdown 进入可编辑编辑器（空闲自动保存）；「预览文件」模式：只读预览（Markdown 渲染预览或只读代码视图）。编辑模式中 `"` 与 `'` 一次按键只输入一个字符，不自动配对；`()`、`[]`、`{}` 仍自动补全。
- 预览模式下点击主内容区后尝试键入、删除、粘贴、剪切、拖放或输入法组字，会弹出 warning toast「请切换为「编辑文件」状态」，不修改文件；链接、媒体控件、滚动、选择与复制不受干扰。

### 自动保存与外部变更

| 行为 | 说明 |
|------|------|
| 空闲自动保存 | 停止输入约 1 秒后自动落盘；Ctrl+S、切换文件/工作区/分支前也会先 flush |
| 保存串行 | 同一文件的后一次保存排队等待前一次落定；旧响应不会回写基线，输入中的新草稿不会被旧快照覆盖 |
| 自写回声 | watcher 会把本应用自己的新建/保存写入回传；按内容指纹识别为回声，不会误弹「保存冲突」 |
| 真外部修改 | 干净文件静默重载；有草稿时右下角出现冲突卡：「用我的覆盖」/「用磁盘覆盖」/「稍后再说」 |
| 切换保护 | 目标文件自身仍有未裁决草稿（flush 失败）时中止打开，避免读盘覆盖草稿；先处理冲突卡再切换 |
| 其它文件失败 | 只影响该文件自身，不阻塞打开无草稿的其它文件 |

### 媒体与办公文档预览

> 图片（png/jpg/svg/webp 等）、音频、视频（原生播放器）、docx（含 docm/dotx，旧版 doc/dot 给转存指引）、pdf（顶部翻页工具栏 + 页码直达）、xlsx（含多表切换）、pptx（含 ppsx，旧版 ppt 给转存指引）直接在内容区打开；`~$` 临时锁定文件显示指引而非报错；打不开的类型居中友好提示。

| 行为 | 说明 |
|------|------|
| 媒体来源 | 图片/音视频由 `GET /workspace/media` 的 **HTTP Range 流式**读取（无体积上限、可拖动进度）；Office/PDF 在确认后按需 `fetch` 字节交给解析库 |
| 大文件确认门 | 图片/音频 20MB、视频 30MB、docx/表格 10MB、pdf/演示 15MB、文本 1MB 字符，超限先提示 + “仍然打开”（按路径记忆）；文本上限 8MB |
| 图片/视频缩放 | 100% = 适配视区；范围 10%–800%，胶囊 `−` / 百分比（点击复位）/ `+`（×1.25），Ctrl/⌘+滚轮 ×1.1 按指针锚定；放大后可拖拽平移（画面小于视区的轴只允许居中）；换文件复位 |
| 无法预览 | 统一卡片：二进制/损坏文档/旧版格式/odp 等给明确说明 + 「用系统默认程序打开」；媒体解码失败文案为「内置播放器不支持此格式（如 MKV/AVI）」；0 字节文件给中性的「文件为空」且不提供系统入口 |
| 保真水印 | docx/xlsx/pptx 右上角纯文字水印，5 秒淡出（动效敏感常显），不拦截交互 |
| PDF 工具栏 | 置顶常驻：上一页/页码/下一页 + 页码输入跳转（非法回滚、超范围钳制） |
| 非 Git 工作区 | 无分支是预期态，启动不再弹全局提示 |

---

## 右键菜单

> 文件树节点支持右键弹出上下文菜单，提供文件操作功能。

### 定位选择器

| 选择器 | 说明 |
|--------|------|
| `.adl-sidebar-menu` | 右键菜单容器 |
| `.adl-sidebar-menu__item` | 菜单项按钮 |
| `.adl-sidebar-menu__item.is-danger` | 危险操作（如删除） |
| `.adl-sidebar-menu__sep` | 菜单分隔线 |
| `.adl-tree-node.is-context-menu-target` | 当前右键选中的树节点（悬停高亮） |
| `.adl-confirm-overlay` | 删除确认对话框遮罩 |
| `.adl-confirm-dialog` | 删除确认对话框 |
| `.adl-prompt-modal` | 重命名弹窗遮罩（`RenameDialog` 组件） |
| `.adl-prompt-modal__panel` | 重命名弹窗面板 |
| `.adl-prompt-modal__input` | 重命名输入框 |
| `.adl-prompt-modal__header-close` | 重命名弹窗 ✕ 关闭按钮 |

### 菜单项

| 菜单项 | 说明 |
|--------|------|
| 打开方式 | 在编辑器中打开该文件 |
| 在文件管理器中显示 | 在系统文件管理器（资源管理器/Finder）中定位并选中文件 |
| 复制完整路径 | 复制文件在工作区的绝对路径到系统剪贴板 |
| 复制相对路径 | 复制文件相对于工作区根目录的路径 |
| 剪切 | 标记文件待剪切（存入剪贴板切片） |
| 复制 | 标记文件待复制（存入剪贴板切片） |
| 粘贴 | 粘贴已剪切/复制的文件到目标目录（自动处理同名冲突 `-copyN`） |
| 重命名 | 弹出 RenameDialog 弹窗（`.adl-prompt-modal`），Enter 确认 / Escape 取消 |
| 删除 | 弹出确认对话框，确认后移至系统回收站 |

### 操作

#### 右键打开菜单

```javascript
await page.locator('.adl-filetree__label').filter({ hasText: 'target-file.ts' }).click({ button: 'right' });
await page.waitForSelector('.adl-sidebar-menu');
```

#### 执行删除

```javascript
await page.locator('.adl-filetree__label').filter({ hasText: 'target-file.ts' }).click({ button: 'right' });
await page.waitForSelector('.adl-sidebar-menu');
await page.locator('.adl-sidebar-menu__item.is-danger').click();
await page.waitForSelector('.adl-confirm-dialog');
await page.locator('.adl-btn--danger').click();
```

#### 执行重命名

```javascript
await page.locator('.adl-filetree__label').filter({ hasText: 'old-name.ts' }).click({ button: 'right' });
await page.waitForSelector('.adl-sidebar-menu');
// 点击重命名项（不含 is-danger 的最后一个分组项）
await page.locator('.adl-sidebar-menu__item').filter({ hasText: '重命名' }).click();
await page.waitForSelector('.adl-prompt-modal');
// 清空并输入新名称（输入框已自动聚焦并全选）
await page.fill('.adl-prompt-modal__input', 'new-name.ts');
// 点击确认按钮或按 Enter
await page.click('.adl-btn--primary.adl-btn--square');
// 或: await page.press('.adl-prompt-modal__input', 'Enter');
```

### 切换连续性约定

1. 点击文件树节点后，文件树 active 态应立即切换；命中缓存时目标内容应直接显示。
2. 未命中缓存时，旧文件内容应保持可见直到新文件读取完成，不允许先清空编辑器或预览区。
3. 预览 / 编辑模式切换不得出现“加载预览”或其它显式加载文案。
4. 文件工具切走再切回时，应恢复上次的导航模式和预览/编辑模式，而不是回退到默认态。

### 显示语义与视觉约定

> 文件工具中的代码文件、普通文本、Markdown 编辑态与 Markdown 预览态，共用一套“安静专业”的预览语义。颜色由主题 token 驱动，不应在组件里写死。

| 视觉元素 | 真实来源 | 含义 | 作用 |
|----------|----------|------|------|
| 编辑器底色 | `--editor-bg` | 当前可编辑/可阅读表面 | 统一代码、文本、Diff 的基础阅读背景 |
| 行号文字 | `--editor-lineNumber` / `--editor-lineNumber-active` | 普通行 / 当前活跃行 | 提供定位，不承担强提示职责 |
| 选区浅蓝底 | `--editor-selection` / `--editor-selection-inactive` | 当前文本选择或弱选择态 | 给复制、改写和聚焦提供最低噪音反馈 |
| 当前行浅色底 | `--editor-lineHighlight` | 光标所在行 | 仅帮助横向追踪，不表示变更 |
| 折叠占位块 | `--editor-fold-placeholder` | 折叠后的代码/文本片段 | 维持阅读连续性 |
| Markdown 正文最大宽度 | 预览区布局约束 | 阅读态内容宽度控制 | 避免 `.md` 预览横向铺满后难以阅读 |
| Markdown 代码块底色 | 预览区代码块样式 + 语法高亮 token | 预览态中的代码片段 | 让 Markdown 预览与编辑态语义一致 |

### Markdown 内嵌资源

> Markdown 预览中的 `![]()` 按扩展名渲染：图片为 `<img>`，`.mp3/.wav/.m4a/.ogg/.flac` 为音频播放器，`.mp4/.webm/.ogv/.mov/.m4v` 为视频播放器，`.pdf` 为内嵌文档容器。

| 能力 | 规则 |
|------|------|
| 路径 | 相对当前 md 目录、`/` 工作区根、工作区内绝对路径、`file://`；越界或不存在时回退原始 `src` |
| 来源 | 本地文件统一走 `workspace.mediaSource` → `/workspace/media` Range URL；远程 `http(s)` / `data:` 原样加载 |
| PDF 远程 | 只保留回退链接，不注入 iframe，避免第三方页面进入预览区 |
| 加载 | 图片 `loading="lazy"`，滚动进入视口才发起请求 |
| 失败 | 0 字节、解码不支持等只影响自身，不中断整页 |

> 文件面板与变更面板共用 `useMarkdownEmbedSrc`；变更面板按变更文件自身的工作区与相对路径解析。

### 行号切换行为

> 通过"更多操作"菜单中的"行号"选项可切换行号显示。

| 状态 | 行号数字 | 折叠图标 | gutter 区域 |
|------|----------|----------|-------------|
| ✅ 开启 | 显示 | 显示（auto-hide：打开文件时显示1秒后自动隐藏，鼠标进入行号区重新显示） | 正常宽度 |
| ❌ 关闭 | 隐藏 | 隐藏 | 完全消失，正文左移 |

> 取消行号时，整个 gutter 区域（行号数字 + 折叠/展开图标）全部消失，正文内容向左移动占满空间。
>
> 折叠图标默认隐藏，仅在以下情况显示：打开文件时短暂显示1秒、鼠标悬停在行号区、鼠标悬停在单个图标上。
>
> 悬停正文行或其行号时，行号区对应行显示悬停背景；滚动时高亮随该行内容移动并跟随指针所在行，不留在旧视口位置或压住其它行号。

### 国际化支持

> CodeMirror 编辑器内置 phrase 国际化机制，Diff 视图中的折叠区块控件文案随应用语言切换自动变化。`locale` prop 通过 `appInfo.config.language` 传入 CodeEditor / DiffViewer。

### Minimap / 滑动条菜单

> 代码文件编辑态、文本编辑态、Markdown 编辑态以及相关 Diff 视图，右侧都使用同一套产品自绘滚动壳。右键点击右侧滚动区域，可打开 minimap / 普通滑动条菜单。

| 菜单项 | 作用 |
|--------|------|
| `滑动条: Minimap` | 切换到缩略图模式，显示结构化内容缩略、Diff 标记与可拖拽定位滑块 |
| `滑动条: 普通` | 切换到应用内普通轨道模式，隐藏缩略图，仅保留现代化窄轨道和比例滑块 |
| `渲染字符` | 仅在 `Minimap` 模式出现；控制缩略图是否尽量绘制字符纹理 |
| `缩放` | 仅在 `Minimap` 模式出现；控制缩略图行高密度，并联动固定滑块尺寸 |
| `宽度` | 仅在 `Minimap` 模式出现；控制缩略图列宽 |
| `滑块样式: 轻 / 标准` | 调整滑块视觉存在感 |
| `设置: 全局 / 独立` | 控制当前设置是影响所有编辑器，还是仅影响当前文件/视图作用域 |

> 菜单在点击某个选项后会保持展开，并立即刷新选中状态；仅在点击外部区域或重新打开别处菜单时关闭。
>
> `Minimap` 模式下，滑块始终以固定尺寸显示，并与正文真实可见区域共用同一套内容轨道坐标。只有当缩略内容自然高度超过右侧外框高度时，内部缩略内容才会自动进入长轨道模式；中短文件保持自然缩放显示，不会被强制拉伸填满整个外框。
>
> `普通` 模式下，滚动条始终使用独立的比例滑块几何，不读取 minimap 的缩放、宽度、长轨道或固定滑块逻辑。

### 已移除的冗余提示

| 已移除元素 | 原因 |
|------------|------|
| 行号区域内的小圆点 / 独立 agent gutter | 会与正文变更提示重复，增加视觉噪音 |
| 行号区域与正文区域之间的额外分隔缝隙 | 会把阅读区切得过碎，破坏一体感 |
| 点击编辑器后四周出现的虚线焦点边框 | 对鼠标工作流没有实际价值，且破坏沉浸感 |

### 注意事项

1. 文件工具中的视觉强调，以“可读性优先”为准，不能把行号 gutter 设计成第二条状态栏。
2. Markdown 预览可以有标题、表格、引用块、代码块等层级样式，但不能引入营销化、装饰化的强背景或重阴影。
3. 任何新增视觉提示，都需要先判断是否会与变更工具中的 Diff 语义重复。

---

## 工具栏

> 文件面板工具栏

### 按钮列表

| 按钮 | aria-label | 说明 |
|------|------------|------|
| 收起导航栏 | 面板切换 | 折叠/展开左侧文件导航 |
| 搜索 | 搜索/返回 | 切换文件树与搜索视图 |
| 后退 / 前进 | 返回历史 / 前进历史 | 导航历史 |
| 文件树 | 文件树 | 树形图标按钮，切换到文件树视图 |
| 大纲 | 文档大纲 | 列表图标按钮，切换到文档大纲视图 |
| 预览 / 编辑 | 文件预览 / 文件编辑 | 眼睛图标按钮，切换预览模式 |
| 更多操作 | 更多操作 | 打开文件菜单 |
| 新建文件 | 新建文件 | 创建新文件 |
| 新建文件夹 | 新建文件夹 | 创建新文件夹 |
| 刷新 | 刷新 | 刷新文件树 |
| 折叠全部 | 折叠全部 | 折叠所有文件夹 |
| 展开全部 | 展开全部 | 展开各工作区第一层文件夹（根直接子项） |

### 操作

```javascript
await page.click('button[aria-label="新建文件"]');
await page.click('button[aria-label="刷新"]');
```

---

## 文档大纲

> 文档目录导航功能

### 定位选择器

| 优先级 | 类型 | 选择器 |
|--------|------|--------|
| 1 | aria-label | `button[aria-label="文档大纲"]` |
| 2 | CSS | `.adl-outline-tree-shell` |
| 3 | CSS | `.adl-outline-tree` |

### 大纲项与滚动壳

| 选择器 | 说明 |
|--------|------|
| `.adl-outline-tree__item` | 单个大纲节点容器 |
| `.adl-outline-tree__row` | 大纲项整行点击/高亮区域 |
| `.adl-outline-tree__label` | 标题名称按钮 |
| `.adl-outline-tree__toggle` | 收起/展开按钮 |
| `.adl-outline-tree__meta` | hover 时显示的元信息 |
| `.adl-outline-tree__scrollbar` | 自定义滚动条轨道 |
| `.adl-outline-tree__scrollbar-thumb` | 自定义滚动条滑块 |

### 操作

#### 切换到大纲视图

```javascript
await page.click('button[aria-label="文档大纲"]');
await page.waitForSelector('.adl-outline-tree');
```

#### 点击大纲项跳转

```javascript
await page.locator('.adl-outline-tree__label').first().click();
```

#### 验证 hover 元信息

```javascript
const firstItem = page.locator('.adl-outline-tree__row').first();
await firstItem.hover();
await page.waitForSelector('.adl-outline-tree__meta', { state: 'visible' });
```

### 行为约定

1. Markdown 与代码文件共用同一套树形大纲组件，支持多行标题、层级展开/收起和选中态高亮。
2. 大纲滚动区与文件树共用同一套自绘滚动壳，滑块在 hover / active 时会放大。
3. 点击 Markdown 大纲项时，预览模式优先滚动到正文标题；编辑模式跳编辑器行号。

---

## 相关元素

| 元素 | 选择器 | 说明 |
|------|--------|------|
| 文件面板 | `#files-panel` | 文件面板容器 |
| 文件树 | `.adl-filetree` | 文件树 |
| 滚动条 | `.adl-filetree-scrollbar` | 自定义滚动条 |
| 大纲树 | `.adl-outline-tree` | 文档大纲树 |
| 大纲滚动条 | `.adl-outline-tree__scrollbar` | 文档大纲自定义滚动条 |
| 编辑器 | `div[data-testid="editor-shell"] .cm-editor` | CodeMirror 编辑器 |
| 预览区 | `.adl-tool-editor__surface--preview` | Markdown / 只读预览 |
