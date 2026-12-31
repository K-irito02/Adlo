# Rune React 迁移与官方组件复用调研

> 调研时间：2026-12-31  
> 官方证据固定到 `references/rune` 当前只读 pin：`2327e7048dbd4ab3731ccd2186f69890840c88ca`（`dev`）。  
> 本文只新增本报告，不修改 Rune pin、Adlo 实现或旧版 oracle。

## 1. 摘要

- **不存在自动的 React→Rune 代码转换路径。** 官方给出的是一套“概念映射 + 逐 surface 迁移”的手工方法：组件是普通 Rust 函数，状态集中在 `S`，事件直接改 `&mut S`，没有 hooks、生命周期或 React 式 effect。官方目标原话是 “A concept map for moving React code to Rune, and a list of the habits that break silently when you do it one surface at a time.”（[REACT.md:3](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/REACT.md#L3)）
- **`useEffect` 不逐字对应到 `on_ready`。** 初始化取数应在 `App::on_ready` 启动，避免阻塞第一帧；异步结果、取消/最新结果语义分别用 `AppSpec.poll`、`Latest<T>`、任务和 `AppHandle::update` 表达。`poll` 只能在实际可见状态变化时返回 `true`。（[REACT.md:14–33](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/REACT.md#L14-L33)、[REACT.md:70–102](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/REACT.md#L70-L102)）
- **官方已有可直接复用的 Markdown、Diff、CodeEditor 公共组件，不是示例代码。**
  - `Markdown` 在 `rune-kit-core/src/markdown.rs`，由 `markdown` feature 开启；
  - `DiffView`/`DiffState` 在 `rune-kit-core/src/diff/`，**无 feature 开关、始终编译**；
  - `CodeEditor` 在 `rune-kit-core/src/code_editor/`，由 `code-editor` feature 开启。
  三者都通过 `rune-kit` 重导出；`rune-kit/examples/` 只是演示和用法参考，不应当作另一套实现复制。（[rune-kit-core/src/lib.rs](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/lib.rs#L20-L62)、[rune-kit/examples](https://github.com/anomalyco/rune/tree/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit/examples)）
- **Markdown 的关键边界：**官方提供的是 renderer，不含 Markdown 编辑器，也不自动等于旧版 `markdown-it + DOMPurify + PDF/iframe 嵌入` 的完整产品行为。Markdown 支持 GFM、表格、任务列表、代码块、diff fence、可选 Mermaid；代码 fence 的语法着色依赖 `syntax` feature 或自定义 `Markdown::highlight`。（[markdown.rs:1–47](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/markdown.rs#L1-L47)）
- **Diff 的关键边界：**官方 `DiffView` 是基于虚拟列表的查看/审阅组件，支持 unified/split、word change、语法色、可展开未改区域、行注释/行选择，并能通过 `DiffState::start_edit` 接入源码编辑；但**没有内置的 Adlo 式工具栏/主题菜单**，也不包含旧版的 CodeMirror 扩展生态和重型变更 gate。应由 Adlo 保留工具栏、菜单、i18n 与安全/降级策略，再嵌入官方 viewer。（[diff/mod.rs:1–23](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/diff/mod.rs#L1-L23)）
- **Adlo 当前并不处于“默认全量 studio”依赖状态。**根清单显式 `default-features = false`，只为 `rune-kit` 开启 `["menu", "table"]`；`markdown`、`code-editor`、`syntax` 均未开启。设计系统文档中“按需启用 features、避免默认全量 studio”的方向与当前清单一致；后续引入组件应按需加 feature，而不是改成全量 `studio`。（[adlo/Cargo.toml:41–42](../../Cargo.toml#L41-L42)、[设计系统基线与复用策略](../design-system/README.md#L7-L10)）
- **建议采纳“大组件官方优先、小 UI 旧版优先”的双轨策略。**先做 Markdown 只读预览试点；DiffView 作为独立 spike 在 R4b 之后、或并入 R6 补丁审阅时接入，不与当前 R4b 混做；CodeEditor 暂不整体替换已通过旧版对等的自研编辑器，待编辑器增强需求触发时再评估。所有复用都收口到 Adlo 的 `kit` 门面，外观、文案、几何和焦点流程仍以旧版 slot-2 的 CDP 基线为准。

## 2. 调研范围与证据

- 主要一手来源：[`REACT.md`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/REACT.md)、[`README.md`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/README.md)、[`WEB.md`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/WEB.md)、[`AGENTS.md`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/AGENTS.md)、[`examples/react-port`](https://github.com/anomalyco/rune/tree/2327e7048dbd4ab3731ccd2186f69890840c88ca/examples/react-port)，以及 `crates/rune-kit-core`、`rune-kit/README.md`、`rune-kit/examples/` 的实际源码和目录。
- Adlo 侧核对了 [`AGENTS.md`](../../../AGENTS.md)、[ADR 0011](../adr/0011-legacy-ui-ux-hard-baseline.md)、[`feature-ledger.md`](../parity/feature-ledger.md)、`adlo/rune-app` 的 `kit`/`features` 源码与 Cargo 配置；旧版行为仅读取只读的 `slot-2` worktree，并对照其 Markdown、Diff 与工具栏实现。
- 写作时一次 `git ls-remote https://github.com/anomalyco/rune.git refs/heads/dev` 返回 `d9f7eb9727196a15bd30348d87c9e5139dfff5bc`，说明上游 `dev` 在任务给出的 `b2712407…` 之后仍继续移动。本报告没有 fetch、没有改 pin；所有引文固定到本地已核对的 `2327e704…` SHA。pin 升级前应重新验证文中 API 与 feature 名。
- 文中 `rune-kit-core/src/...` 路径均相对于上述固定 GitHub 仓库；Adlo 文档内链使用本仓库相对路径。

## 3. 官方 React→Rune 迁移指导

### 3.1 核心心智模型

官方 `REACT.md:7–12` 的要求可归纳为：

> “one owned state `S` and a pure view `fn(&S, &mut Cx<S>) -> El`”; components are “plain Rust functions” with no local hook instances or lifecycle; handlers mutate `&mut S` directly between frames; retained identity lives on `.key`; idle work is zero and “a view does no work at rest.”

由此产生的映射：

| React 概念 | Rune 对应物 | 说明 |
| --- | --- | --- |
| component / props | 普通 Rust 函数，参数为 `&S` / 配置 | 没有组件实例、hook 顺序或隐式重渲染 |
| `useState` | `S` 的字段 | 不含 `useState` 局部持久化语义；需要驻留的输入用 `TextEdit` 放 `S` |
| `useReducer` / action | `S` 上的字段 + `fn apply(&mut S, Action, &mut Tx)` | handler 调 reducer；状态机可用 `rune::machine` |
| `useEffect` 取数/定时器 | `App::on_ready` + `AppSpec.poll` + `Latest<T>` + `task` / `AppHandle::update` | 第一帧之后启动；取消/过期结果由 `Latest` 或请求 ID 保证 |
| `useContext` / Provider | 直接传 `&S`、`&Theme`、配置 | 不必造 Provider 树 |
| `.map` + `key` / 虚拟化 | 每个同级 `.key(...)`；`El::virtual_rows` / `virtual_items` | 不要用 `Vec` 索引充当稳定 key |
| `React.memo` / `useMemo` | `rune::memo(id, version, || El)`、`Tracked<T>`、`region` / `Selector` | 必须显式给版本/Hash；没有依赖数组 lint |
| ref：focus / scrollIntoView | `Tx::focus`、`return_focus`、`scroll_into_view`、`scroll_center` | 焦点迁移/恢复由 `Tx` 表达 |
| portal / modal | `El::modal` / `modal_tx` / `on_escape` / `focus_return` / `autofocus`、`.anchored`、`.help` | 焦点陷阱、Escape 关闭和焦点归还由框架辅助 |
| controlled input | `TextEdit` 存 `S`，`text_input(...).on_edit(...)` 等 | 不要用普通 String 模拟受控输入 |
| `onKeyDown` | `.on_key` / `.on_key_preview` / `.key_layer` / `AppSpec.on_key` | 焦点内 TextEdit 会先消费键；全局快捷键用 preview/capture |
| CSS / Flexbox / Tailwind | 基于 `rune-layout` 的 builder 方法（flex/grid） | 不是 CSS；无 Tailwind；有 `hidden(true)`、hover/press paint 修饰器 |
| `display:none` | `El::hidden(true)` | 保持挂载、滚动、焦点与字段状态；条件不渲染会 unmount |
| ARIA/state | `role`、`label`、`key`、`focus_group`、`focus_selected`、`invalid`、`described_by`、`Tx::announce` | 官方组件已带部分 ARIA，自定义小 UI 仍需自己补 |
| Jest / Testing Library | `Runtime::new` / `App::headless_runtime`、`rt.click` / `find` / `key`、`accessibility_json` / `action`；`--snap` / `--tree` | 测试应断言树、可访问性、动作结果，而非 DOM |
| Storybook | `AppSpec.scenes` + `--scene` | 可用于状态 fixture 和截图 |

来源：[REACT.md:14–33](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/REACT.md#L14-L33)、[`examples/react-port/README.md:7–21`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/examples/react-port/README.md#L7-L21)。

### 3.2 状态、副作用与数据获取

- `react-port` 把 React 的 async fetch + `cancelled` 标志映射为 `on_ready` → `State::begin_load` → `Latest<Result<Vec<Item>, String>>` → `AppSpec.poll`；在 `poll` 中 `take()` 取结果并在静止时返回 `false`。这比“在 view 里 `await`”或“每帧轮询”更接近官方模型。（[examples/react-port/README.md:11–13](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/examples/react-port/README.md#L11-L13)）
- `REACT.md:70–102` 的显式说明：
  - 慢任务从 `App::on_ready` 开始，而不是在第一次 paint 前阻塞；
  - 用 `Latest<T>` 持有“最后一次请求”的语义，旧响应不会覆盖新状态；
  - `poll` 必须返回 `true` 仅当可见状态真的变了；返回 `false` 后循环停止请求帧；
  - 可用 `rune::task::spawn` / `serve`，后台完成通过 `AppHandle::update` / `update_if` 落地；
  - 通常用 `tx.instant()` 把首启后才到达的数据落到首秒画面，避免状态恰好晚到造成抖动。
- 官方性能规则也把这条提升为硬约束：`poll returns true only when visible state changed, and a loop stops asking for frames when its work ends. An idle window draws nothing.`（[`crates/rune/README.md` §Launching fast](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune/README.md#L424)）
- 受控输入、焦点和对话框的官方示例均把状态放在 `S`：`TextEdit` 字段 + `.on_edit`、`Tx::focus`、`modal_tx`/`focus_return`/`autofocus`。React 的“ref 持有 DOM 节点”在 Rune 中转为 `Tx` 命令和稳定 `key`，不应试图维护节点引用。（[REACT.md:14–69](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/REACT.md#L14-L69)）

**Adlo 落地含义：**旧版 `useEffect` 驱动的文件读取、Git 状态、Markdown 解析产物、diff 预计算和 resize/尺寸同步，应分别判断是：

1. 首启异步工作：`on_ready` + `Latest`/任务；
2. 输入事件同步派生：在 reducer/handler 内计算并写入 `S`；
3. 每帧高新的动画或滚动派生：`poll` 只在可见变化时返回 `true`，否则用 paint/live 路径；
4. 纯展示转换：在 view 中由 `&S` 计算，但大文本解析/高亮要走 `Markdown` 缓存、`Highlighter` 或后台结果，不能放进每帧 view 做无界重算。

### 3.3 布局、样式、焦点与可访问性

官方 `REACT.md:34–69` 和 `crates/rune/README.md` 给出以下注意点：

- **布局不是 CSS。**默认 `flex-shrink: 0`；需要伸缩时显式 `.grow(1)`。滚动容器放在自动高度列中时，文本可能收缩到 0pt；必须给有界高度并给每一级中间列 `.min_h(0.0)`。文本默认不换行，需要 `.wrap()`。0pt 边框画在内部，想占外部空间需 `.border_layout()`。（[REACT.md:103–132](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/REACT.md#L103-L132)）
- **避免整窗重建。**用 `Cx::window_layout` 监听会每帧/每次尺寸变化重跑 view；优先 `Cx::window_layout_with` 的粗粒度谓词或 `layout_size`。只有真正改变布局的 handler 才重建；只改 live value 的滚动/缩放/变换用 `Tx::live_only()`。（[crates/rune/README.md](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune/README.md#L424)、[REACT.md:103–132](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/REACT.md#L103-L132)）
- **焦点语义不同。**macOS/AppKit 的 focused button 用 Space 激活而不是 Return；从 Web 移植的按钮可用 `.press_on_return()` 或 `.default_button()`。TextEdit 聚焦时会先消费键，全局快捷键走 `on_key_preview` / `App::on_key_capture`。
- **通过角色和 `Tx` 表达可访问性。**`role`、`labelled_by`、`described_by`、`focus_group`、`focus_follows`、`focus_selected`、`invalid`、`Tx::announce` 是官方示例里的标准做法；不要只在视觉上画一个假模态或假 listbox。
- **图标不要依赖系统字体符号。**Web 没有桌面系统字体发现，符号字形可能变方框；官方建议把图标画成向量 `Shape`/SVG，`react-port` 也展示了 `.label(...).help(...)` 与 `canvas` 图标。（[REACT.md:116–121](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/REACT.md#L116-L121)、[examples/react-port/README.md:16](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/examples/react-port/README.md#L16)）
- **主题与组件风格以 token/Kit 为入口。**`rune-kit` 组件通常接收 `&Kit`；无 Kit 时可 `render(&MarkdownStyle::neutral(dark))` 或使用 `MarkdownStyle::from_kit`。不要全局替换主题 token 只为了一个组件，应先做 Adlo 的 `AdloTokens` → `Kit`/`KitExt` 映射。（[rune-kit/README.md](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit/README.md#L13-L18)、[markdown.rs:10–20](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/markdown.rs#L10-L20)）

### 3.4 增量迁移策略

官方没有提供“先替换外壳再一次性删除 React”的路线。`REACT.md` 的目标就是帮助开发者 **port one surface at a time**，并提前识别“静默破坏”的习惯。推荐按如下粒度切：

1. **一个 surface 一个 surface 地迁移**：每个 surface 先写一份状态/事件/焦点/数据流清单，再做 Rune 版本；
2. **对照测试**：官方示例为 Rune 版本提供 Storybook 式 scenes、headless tree/accessibility integration tests，以及交互和输入测试；
3. **区分静态 port 与 live 状态**：示例 scenes 覆盖 `loading/loaded/error/modal`；真实数据流通过 `Latest` 和 `poll` 接入，不把场景 fixture 当运行时状态管理；
4. **Adlo 的现有切片策略已经匹配官方方向**：R1 左栏、R2 文件、R3 变更、R4 终端逐段迁移，旧版 slot-2 作为行为 oracle。建议继续沿用“一个切片完整验收后再切下一个”的节奏，不改为“一次性整体换壳”。

官方 `examples/react-port` 的结构就是该方法的最小样板：同一份 inbox 语义分别由 React 组件、Rune 组件和 headless tests 实现，README 逐项列出状态、取数、memo、受控输入、listbox 键盘、对话框焦点、校验可访问性和场景的映射。（[examples/react-port/README.md:1–42](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/examples/react-port/README.md#L1-L42)）

#### 与 Web React 互操作不是桌面混合方案

`WEB.md` 确实提供两条 Web 侧增量路径：

- “Hosting islands from JavaScript and React”：`rune::web::register_*_island` + JS `mount_rune_island(element, name, propsJson)`；支持容器或 canvas、焦点保留、`handle.update/unmount` 和 `IslandHost.emit` 事件冒泡，示例为 `examples/web-react-island`；
- “Hosting DOM and React inside Rune (`El::native_view`)”：通过 `NativeView`/`El::native_view` 命名 slot 反过来嵌 React。

这两条都是 **Web-only**；不能据此假设原生 Windows 桌面的 `adlo-rune` 可以直接嵌 React/DOM。Adlo 当前是原生 Rune 重写，应继续以“旧版桌面作为 oracle、Rune 为唯一新 UI 实现”推进。（[WEB.md:666](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/WEB.md#L666)、[WEB.md:677](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/WEB.md#L677)）

### 3.5 官方列出的反模式与陷阱

以下来自 [REACT.md:103–132](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/REACT.md#L103-L132)，应按“迁移检查表”使用：

1. **重复同级 key**：官方不会拒绝重复 key，而是悄悄改名，并在 debug 显示 `key#dupN`；测试中用 `strict_keys(true)` / `RUNE_STRICT_KEYS=1` 使其失败。
2. **裸 key 作用域过宽**：窗口内全局匹配；应使用有路径/作用域的 key。
3. **memo 没有 exhaustive-deps lint**：漏写依赖不会报警只显示旧数据；用 `RUNE_VERIFY_MEMO=1`、`rt.verify_memos(STRICT)` 或改 `Tracked`/region。
4. **memo 复用捕获了索引**：复用闭包若捕获 `Vec` 索引，重排后仍指向旧位置；捕获稳定 ID。
5. **条件不渲染即卸载**：会丢失保留状态；要隐藏但保留用 `El::hidden(true)`。
6. **hover 状态放进 `S`**：每次指针移动都提交/重建；hover/press 用 paint 修饰器。
7. **`poll` 永远返回 `true`**：窗口永不睡眠、空转耗电；用 `Latest`/`Attempt`/请求 ID 并在 `update_if` 中判断。
8. **把 flex 当 CSS**：`shrink=0`、滚动列收缩到 0pt、文本不换行、0pt 边框不占位；逐项用 `.grow(1)`、`.min_h(0.0)`、`.wrap()`、`.border_layout()`。
9. **在 `Cx::window_layout` 上重建整窗**：滚动后每次布局变化都重跑 view；优先 `window_layout_with` 粗谓词和 `layout_size`。
10. **桌面按钮的 Return 激活假象**：AppKit 用 Space；Web 迁移按钮使用 `.press_on_return()` / `.default_button()`。
11. **TextEdit 抢先消费快捷键**：聚焦输入框里的键先到 TextEdit；全局快捷键用 `on_key_preview` / `App::on_key_capture`。
12. **Web 系统字体和符号字形**：无桌面字体发现，符号可能显示方框；图标使用向量 `Shape`/SVG，或随应用打包字体。

**对 Adlo 的直接提醒：**旧版是 React WebView/浏览器语义，迁移到 Rune 后下面这些“看起来像 CSS 吗”的问题最容易在像素回归和交互测试中暴露：默认 `shrink=0`、文本不换行、边框内缩、hover 每帧提交、聚焦输入框吞掉 Ctrl+S/Ctrl+F 等快捷键、`display:none` 与条件卸载状态差异。对等验收必须覆盖鼠标和键盘两条链路，而不能只截静态图。

## 4. 官方组件与能力的实际盘点

状态说明：“公共组件”指在 `rune-kit-core` 公开导出、可直接构造/配置的类型；“示例”指 `crates/rune-kit/examples` 或独立 example，不应复制成 Adlo 的长期分支。

| 能力 | 官方实际发布形态 | 模块/API 与 feature | 对 Adlo 的判断 |
| --- | --- | --- | --- |
| Markdown 只读渲染 | **公共组件**，不是只有 example；支持标题、段落、强调、行内代码、列表/任务、引用、分隔线、链接、GFM 表格、代码 fence、` ```diff ` fence、可选 Mermaid | `rune_kit_core::markdown::Markdown`，`Markdown::new(&text)`, `.build(&Kit)` / `.render(&MarkdownStyle)`，`markdown` feature；语法色需 `syntax` 或自定义 `.highlight(...)`。（[markdown.rs:1–47](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/markdown.rs#L1-L47)） | **优先复用**：适合 Files/Changes 只读预览。旧版的 HTML sanitize、PDF/iframe、主题切换和嵌入解析不在该组件职责内，需 Adlo 外层处理或保留 unsupported 状态。 |
| Markdown 编辑/WYSIWYG | 未发现专用 Markdown 编辑器公共组件 | 可用 `TextArea::return_inserts_newline(true)` 做源码编辑，或用 `CodeEditor` 做带 gutter/syntax 的编辑；`examples/rich_editor.rs` 是富文本演示 | **不创造“官方 Markdown 编辑器”前提**；编辑器相关需求另立评估 |
| Diff 审阅 | **公共虚拟化组件**；unified/split、word diff、语法色、可展开未改区域、行注释、行选择、滚动条、贴顶文件头等 | `rune_kit_core::diff::{DiffView, DiffState, ...}`，始终编译；`DiffView::new(get, get_mut)`，`DiffView::labels(...)`、`on_select`、`on_comment`、`on_edit`、`scroll_bar(...)`、`line_numbers(...)`；`DiffState::set_mode/set_wrap/set_collapsed/set_highlighter/start_edit`。`DiffOptions::from_texts(&old,&new)` / `parse(&patch)` 可生成输入。([diff/mod.rs:1–23](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/diff/mod.rs#L1-L23)、[diff/state.rs](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/diff/state.rs#L185)、[diff/view.rs:308–409](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/diff/view.rs#L308-L409)) | **优先复用 viewer**，但保留旧版工具栏/菜单/主题/几何和 i18n；在 R4b 后独立 spike，不要混入当前终端工单。旧版重型 gate/CodeMirror 扩展先不承诺由官方替代。 |
| Diff 应用/示例 | `rune-kit/examples/diff.rs` 是可运行示例；`rune-kit/tests/integration/diff*.rs` 覆盖 custom/labels/toggle/scroll 等 | 例：`DiffView` 只负责绘制，不提供外部 layout toolbar；`DiffState` 由应用持有 | **引用其用法，不复制其结构**；Adlo 有自己的 `changes` 状态机、菜单和工具栏 |
| 代码编辑 | **公共组件** `CodeEditor`，带行号 gutter、当前行/括号高亮、行选择、显式折行、关闭自动 wrap、水平滚动、gutter 宽度/数字、`.language` / `.highlight_with` / `.highlight_spans` / `.wrap` / `.wrap_anywhere` / `.folds` / `.scroll_bar` / `.on_edit` 等 | `rune_kit_core::code_editor::{CodeEditor, ...}`，`code-editor` feature；src `code_editor/mod.rs:106+`；使用 `TextEdit` 作为模型 | **候选，不立即整体替换**：Adlo 当前 R2 编辑器已实现旧版查找、脏状态/保存、字体缩放等；官方组件缺少 Adlo 的集成功能与 CodeMirror 生态，需单独立项和 golden/交互对比 |
| 代码语法高亮 | `rune-highlights`，官方 `syntax` feature 默认带约 190 种语言；`CodeEditor` 可直接高亮，Markdown fence 可选开启或用自定义 highlighter | `rune-kit` 的 `syntax` feature；`Highlighter`；`Markdown::highlight(...)` | 看板 R2c2d 已把 Markdown 代码高亮列延期项；启用 `syntax` 要评估编译/包体成本，不应“为了一个 fence”无脑开启全量语言 |
| 通用虚拟列表 / 长树 | 核心 `El::virtual_rows` / `virtual_items`；官方组件 `Tree`/`FileTree`、`Table`、`DiffView` 内部已虚拟化 | `rune_kit_core::tree::{Tree, FileTree, ...}`；`Tree::new(...)`、`FileTree::new(...).build(...)`；`examples/tree.rs`；README 说明在 Sidebar/SplitView 中使用 `Sidebar::body` 接收已构建的树 | **候选**：Adlo 现有多工作区文件树和过滤语义复杂，先保持自定义；若未来出现 5 万行目录/性能或键盘树语义需求，再评估以 `TreeModel`/`Tree` 替换 view 层 |
| 表格 | 公共 `Table`，当前 Adlo 根清单已开启 `table` feature | `rune-kit-core` `table` module；`examples/table.rs` | 已可在 Adlo 门面下复用；新表格/文档视图优先走门面，不直接引上游 |
| 文本输入/多行输入 | 公共 `TextInput` / `TextArea`；`TextInput` 以 `&TextEdit` 绑定；`TextArea` 默认可按 Enter 提交（聊天语义），多行编辑器要 `.return_inserts_newline(true)` | `controls/text_input/{input,area}.rs`；`TextArea::new(&edit).rows(...).return_inserts_newline(true).on_edit(...)`；[area.rs:16–39](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/controls/text_input/area.rs#L16-L39) | **小 UI 保持旧版**：已通过旧版样式验收的输入框不整体替换；新表单/新模态框可用官方输入并包在 Adlo 门面与 token 中 |
| 树/表格/文件树 | `Tree`、`FileTree` 为公共组件；文件行支持选中、打开、折叠、菜单、拖放、重命名、复选等 handler | `rune_kit_core::tree::view::Tree`、`tree/file_tree.rs`、`examples/tree.rs`；[tree/view.rs:575–603](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/tree/view.rs#L575-L603) | 同“通用虚拟列表”；旧版文件面板的小行高/图标/文案和过滤规则必须由 Adlo 控制 |
| 菜单、上下文菜单、对话框、弹出层、Tooltip、Toast | 公共组件：`Menu`、`context_menu`、`Dialog`、`Popover`、`HoverCard`、`Select`、`Combobox`、`PopupList`、`Tooltip`、`Toast` | `rune-kit/README.md` 的 Overlays 清单；`Dialog` 文档说明默认焦点陷阱、Escape、关闭后焦点归还；`examples/tab_strip.rs` 等演示 | **新表面可用；既有旧版几何/文案保持 Adlo 包装**：官方默认间距/按钮/图标不可直接当作旧版对齐结果 |
| Tabs / 分段控制 | 公共 `Tabs` / `TabStrip` 等 kit 组件 | `rune-kit-core` 的 tabs 模块；`examples/tab_strip.rs` | 仅作为新表面候选；Adlo 的 31px 工具条、右侧多标签/右键菜单和焦点流程不可因替换而改形 |
| 滚动容器/滚动条 | 公共 `scroll_area`/`ScrollBarStyle` 等；`DiffView`/`Tree` 自带滚动条配置；view 支持 `.scroll_bar(...)` / `.scroll_bar_styled(...)` | `rune-kit-core` scroll/scrollbar API；Diff `view/actions.rs:158–179` | 新的大组件沿用官方滚动条配置；旧版小控件和外观仍按旧版 golden 对齐 |
| 图标 | 官方示例使用向量 `Shape`/SVG 图标与 `IconButton`；不是“所有旧版图标现成可用” | `react-port` 的 `canvas` 图标示例；[README.md:299](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune/README.md#L299) | Adlo 图标继续使用旧版对应资产/向量实现；不要为迁移换成官方默认图标集 |
| 主题/Token | 公共 `Kit`、`KitExt`、`rune-theme-*`、`Kit::neutral`；Markdown 有 `MarkdownStyle`，Diff 有 `DiffLabel`/字体/颜色配置 | `rune-kit/README.md`；`markdown.rs:10–20`；`diff/view.rs` 的 labels/style API | 将 `AdloTokens` 映射到 Kit 扩展，保持一明一暗两套；官方组件内部 token 只能作为起点，最终按旧版 CDP 对照校准 |
| 路由/导航 | 在已核对的官方 README / rune-kit 组件与示例中未发现独立“app router”组件 | 导航通常是应用自己的 `S`/shell；Web 另有 URL/浏览器集成，本报告未深入验证 | 不要引入 React Router 式框架；Adlo 保持自身 shell/页面状态与命令传递 |
| 数据获取/缓存 | 不是独立组件，而是运行时模式：`on_ready`、`Latest<T>`、`task`、`AppHandle::update`、`poll`、`AppSpec` | `REACT.md:70–102`、`crates/rune/README.md` 的启动/性能规则 | 数据层不找“官方 fetch hook”；按状态所有权和取消语义在 Adlo 现有 service/命令层上接 |

### 4.1 Markdown 组件的关键 API 与限制

官方样例路径：

```rust
Markdown::new(&message.text)
    .reveal(0.18)
    .on_link(|s: &mut App, url| s.open(url))
    .build(&kit)
```

或 `Markdown::new(...).render(&MarkdownStyle::neutral(dark))`。（[markdown.rs:10–20](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/markdown.rs#L10-L20)）

关键行为：

- **能处理流式增长**：按 commit 缓存最近两次顶层 block 的 parse；未变化时不做 parse，增长时只从最后一个顶层 block 开始重算；缓存按条目和字节做边界。（[markdown.rs:23–26](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/markdown.rs#L23-L26)）
- **有嵌套上限**：桌面 511 层、wasm 511/770（iOS/Android）；超过上限会压平或退化为纯文本并带 `MoreNestedLines`，不会丢弃内容。官方建议 native 4MiB 栈，wasm 不要依赖 stacker。对 Adlo 的恶意/超深 Markdown 文档，这比自研 parser 更可预测，但仍需验收截断提示。
- **列表/块 key**：默认 `b{index}`、`i{index}`；多个 Markdown 根或自定义块时应给 `.block_keys(...)` 或 root key，避免裸 key 碰撞。（[markdown.rs:44–47](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/markdown.rs#L44-L47)）
- **链接回调**：`.on_link(...)` 处理点击；若要同时携带应用状态/捕获上下文，注意使用稳定的 `.on_link_key(...)` 或显式 key，避免和官方 memory 指南中提到的 memo 捕获问题冲突。
- **不是旧版浏览器 DOM 的替代品**：旧版 `MarkdownPreview.tsx` 使用 `markdown-it` 生成 HTML、再用 `DOMPurify.sanitize` 清洗（并显式放行 `file:` URI 供内部点击路由），同时单独处理 PDF iframe、local/remote PDF 差异、主题 class 与嵌入解析；官方 Markdown 只负责把 Markdown 画成 Rune 元素，不等同于 HTML/iframe/PDF 预览器。旧版证据：`slot-2/adlo/frontend/src/app/features/preview/MarkdownPreview.tsx:1–20`、`markdownPreviewUtils.ts:1–4`（本次只读核对）。

### 4.2 Diff 组件的关键 API 与限制

- 公共入口：
  - `DiffView::new(get: impl Fn(&S) -> &DiffState + 'static, get_mut: impl Fn(&mut S) -> &mut DiffState + 'static)`；默认 key 为 `"diff"`，默认可聚焦为 `false`、sticky headers 为 `true`、行号开启、`whole=false`。（[diff/view.rs:308–409](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/diff/view.rs#L308-L409)）
  - `DiffView` 提供 `labels(...)`、`annotation(...)`、`on_select` / `on_select_event`、`on_comment`、`on_live_rows`、`scroll_bar(...)`、`scroll_bar_styled(...)`、`on_file_toggle`、`sticky_headers`、`whole`、`on_edit`、`marks`、`text_highlights`、`wrap_indent`、`word_break`、`line_numbers(...)` 等 builder。（[diff/view.rs 及 view/actions.rs、view/chrome.rs、view/rows.rs](https://github.com/anomalyco/rune/tree/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/diff/view.rs)）
  - 状态侧：`DiffState::set_mode(DiffMode)`、`set_wrap(bool)`、`set_collapsed(file, bool)`、`set_highlighter(Highlighter)`、`start_edit(file, line, DiffOptions)`；`DiffOptions::from_texts(&old, &new)`、`parse(&patch)`、`between` 等。`DiffMode` 有 inline/side-by-side（具体枚举见 `rune-headless/src/diff/rows.rs`）。
- 设计边界：
  - `DiffView` 是查看/审阅组件，不是完整应用；**没有自带 Adlo 的布局/行号/换行/折叠工具栏**。官方 `rune-kit/examples/diff.rs` 提供用法，不应复制整个 example 作为 Adlo 页面。
  - 官方支持 `on_comment` 与 `start_edit`，但 Adlo 的变更面板默认只读；迁移时应保持 `read_only`/不接入 comment 入口，除非对应工单明确要求写回/评论。
  - 旧版 diff 在轻量场景用 CodeMirror MergeView，超阈值或 cost 不通过时自动进入 `HeavyDiffPanes` + 确认 gate；另支持“折叠所有 hunk”。官方 `DiffView` 的虚拟列表和折叠 API 能替代 view 层的一部分，但**不自动实现旧版重型 gate、自动降级阈值、CodeMirror 扩展、工具栏语义或“折叠所有 hunk”的产品规则**。这些必须留在 Adlo 的 changes feature 层。
  - 旧版实现证据（只读）：`slot-2/adlo/frontend/src/app/features/diff-viewer/DiffViewer.tsx`（`classifyDiffTier`、`HeavyDiffPanes` 等）；`DiffToolbar.tsx`（inline/side-by-side、行号、换行、折叠/展开所有）；`adlo/rune-app/src/features/changes/view.rs` 当前已经有自研 `inline_diff_view` / `side_by_side_view` 及工具栏菜单。
- 可复用的官方测试样例：`rune-kit/tests/integration/diff.rs`、`diff_custom.rs`、`diff_file_toggle.rs`、`diff_labels.rs`、`diff_scroll_bar.rs`、`diff_split_unwrap.rs`。这些测试是 Adlo 新 wrapper 的验收参考，不是 Adlo 行为 oracle；最终仍以 slot-2 的交互/截图为硬基线。

### 4.3 CodeEditor 与相关组件的边界

- `CodeEditor` 是公共组件，默认有行号 gutter、当前行、匹配括号高亮、显式 fold 范围、默认不折行（水平滚动）、4 空格缩进；`.language("rust")`、`.highlight_with(...)`、`.highlight_spans(...)`、`.line_numbers(...)`、`.wrap(...)`、`.wrap_anywhere(...)`、`.folds(...)`、`.on_fold_toggle(...)`、`.scroll_bar(...)`、`.on_edit(|s: &mut App| &mut s.code)` 等。它围绕 `TextEdit` 构建，不是另一个独立编辑器状态。（[code_editor/mod.rs](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/code_editor/mod.rs#L106-L157)、[code_editor/surface.rs](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/code_editor/surface.rs#L282-L609)）
- Adlo 当前 R2 编辑器使用自研 `TextEdit` 集成：脏状态、Ctrl-S、冲突检测、标签保存、撤销历史、前进/后退、9–24 字体缩放、查找、gutter、行号、可选 wrap 等（[feature-ledger.md:27](../parity/feature-ledger.md#L27)）。这些不是把 `CodeEditor` 放进去就能免费获得的。
- 只有在需要官方 `CodeEditor` 独有能力（多语言语法、fold、gutter、hover/annotation 等）且愿意承担重新做 R2 交互对等时，才推荐做 spike。当前不建议把 R2 编辑器整体替换为官方组件。若未来引入，也应先只替换“编辑 surface”，保留 Adlo 的标签/保存/查找/字体控制和旧版键盘流程。
- `rune-kit/examples/rich_editor.rs` 是富文本编辑器演示，**不是 Markdown 编辑器的替代承诺**。

### 4.4 Tree、虚拟化与性能

- 官方 `Tree` 文档明确它是“a virtualized tree over a `TreeModel` in state”，还提供 `FileTree::new(...).build(...)` 与 `build_entries`/`build_paths` 等。它使用 `virtual_rows_version` / `.virtual_rows`，同一时间只建已挂载行，并有 `aria_tree`、滚动条等能力。（[tree/view.rs:575–603](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/tree/view.rs#L575-L603)、[tree/file_tree.rs](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/tree/file_tree.rs#L96-L178)）
- 官方 `rune-kit/README.md:86–90` 把 `Tree`/`FileTree` 描述为单 tab stop 的 ARIA tree，并提供 `Table` 等；Adlo 当前根清单已经启用 `table`，但未启用 `markdown`/`code-editor`。
- 性能规则要求“只构建已挂载的行：`virtual_rows`，在闭包内构建行内容；很少变化的行用 `memo`；缓存按条目和字节有界”。（[AGENTS.md 的 Performance 节](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/AGENTS.md)）
- 官方没有把内部 `VirtualList` 作为通用业务组件来宣传；在已核对文档中，面向应用的通用入口是 `El::virtual_rows`/`virtual_items`，高层使用见 `Tree`/`Table`/`DiffView`。不要把内部 `rune::VirtualList` 当成稳定公共 API 来写 Adlo wrapper。

### 4.5 官方测试与验证手段

官方 `examples/react-port/README.md:23–42` 给出了最直接的迁移验证命令：

```sh
# Run from the Rune repo root
cargo run -p react-port

# Render headless scenes to PNG
cargo run -p react-port -- --scene loading --snap target/react-port-loading.png
cargo run -p react-port -- --scene loaded  --snap target/react-port-loaded.png
cargo run -p react-port -- --scene error   --snap target/react-port-error.png
cargo run -p react-port -- --scene modal   --snap target/react-port-modal.png

# Inspect the element & accessibility tree headlessly
cargo run -p react-port -- --scene modal --tree target/react-port-modal.json

# Headless Testing Library-style integration suite
cargo test -p react-port
```

官方 Rune 自身运行/验证的通用命令（[`crates/rune/README.md` 的 Agent tooling 节](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune/README.md#L465)）：

```sh
# Rune repo tests for the component crate (from official AGENTS.md)
cargo test -p rune -p rune-mermaid -p rune-kit --features rune-kit/markdown,rune-kit/mermaid

# For any Rune app binary (the README uses the settings example as placeholder)
S=target/debug/settings
$S --list-scenes
$S --snap out.png [--scene light] [--at 0.4] [--settle] [--size 620x520] [--scale 2]
$S --tree tree.json [--settle]
$S --script examples/settings/scripts/demo.json --frames 24 --every 3 --strip strip.png
```

补充细节：

- 官方 headless snapshots/trees/script 是确定性验证工具，不代表真实 GPU 像素/golden 已覆盖；Adlo 仍需自己的 `golden`/CDP 视觉基线。headless script 中 `type` 作用在当前焦点，`tap`/`focus_key` 用于切换焦点；`cmd: true` 表示平台主修饰键（Windows/Linux 为 Ctrl），`ctrl: true` 才是物理 Ctrl；`wait_s` 等待，`--keys`/`--pointer` 可叠加输入可视化。带 `App::on_ready` 的初始化在 `App::headless_runtime` 默认不运行，需 `headless_runtime_with_on_ready` 或 CLI `--realtime`。（[crates/rune/README.md](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune/README.md#L465)）
- Rune 官方仓库本身的测试不会由本次调研执行；上列命令是后续实现时的验证手段。

## 5. Adlo 当前基线与可复用差距

### 5.1 当前依赖不是“全量 studio”

- `adlo/rune-app/Cargo.toml` 以 workspace 继承 `rune-kit`（当前行 42 附近），根 `adlo/Cargo.toml` 的 `rune-kit` 是：
  ```toml
  rune-kit = { git = "...", rev = "2327e704...", default-features = false, features = ["menu", "table"] }
  ```
  因而当前启用的只有 `menu`、`table`；默认的 `studio` 及 `markdown`/`code-editor`/`syntax` 都不在编译集合里。引入官方 Markdown 至少需为 `adlo-rune` 加 `markdown`；为 Markdown fence 或 Diff 语法色需加 `syntax`；`code-editor` 是另一个独立 feature。（[adlo/Cargo.toml:41–42](../../Cargo.toml#L41-L42)、[adlo/rune-app/Cargo.toml:23–49](../../rune-app/Cargo.toml#L23-L49)）
- [`adlo/docs/design-system/README.md`](../design-system/README.md) 的现有口径是：Adlo 的复杂组件（编辑器增强、CEF、终端、Git 可视化、工作区树/变更）自建，同时“优先复用官方 `Tree`/`Table`/`Markdown`/`Diff`/`Dialog`/`Menu`/`Tooltip`/`Toast`，并尽量保持官方实现”。该文档写于 M0/M1 早期；仓库现已通过 [ADR 0013](../adr/0013-official-components-and-legacy-ui.md) 正式确定分工：**大型核心组件优先评估并复用 Rune 官方/rune-kit 的组件与示例，小型 UI 继续以 slot-2 实测基线对齐**。本节与第 6 节是该决定在 Markdown/Diff 上的证据与落地细化，而不是另立口径。设计文档也强调按需启用 features，避免默认全量 studio 的编译膨胀；当前清单与该原则一致。
- `adlo/rune-app/src/kit/mod.rs` 已把官方组件通过 Adlo 门面导出（`Button`、`IconButton`、`Input`、`Select`、`Checkbox`、`Radio`、`Switch`、`Badge`、`Card`、`Divider`、`Dialog`、`Menu`、`Tooltip`、`Toast`、`Tree`、`Table` 等），`widgets` 层再做 Adlo token/styling 包装；`design/theme.rs` 用 `Kit::neutral` + `KitExt`/`AdloTokens`。后续 Markdown/Diff 也应走同一门面，禁止业务模块直接依赖多个上游路径，便于 pin 升级时集中改动。（[kit/mod.rs](../../rune-app/src/kit/mod.rs)、[design/theme.rs](../../rune-app/src/design/theme.rs)）

### 5.2 Markdown：已有自研轻量预览，官方组件可替换其 renderer 分支

- 当前实现 [adlo/rune-app/src/kit/preview.rs](../../rune-app/src/kit/preview.rs) 的文档明确写着 “Shared lightweight text/Markdown preview for Files and Changes. Binary, office and media previews are deliberate explicit unsupported states.”；`PreviewKind` 只区分 `Markdown/Text/Unsupported`，`kind_for` 决定类型，`view(path, content, tokens, language)` 画图。Files 的 view 与 Changes 的 preview 都调用它。
- 因此它不是一套必须保留的 Markdown 生态：最多是 Adlo 的外层“文件预览壳 + 标题/空态/unsupported 状态”。可以把 `PreviewKind::Markdown` 分支替换为官方 `Markdown::new(&content).build(&kit)`（需要 `markdown` feature），保留 `Text`/`Unsupported` 以及路径标题、工具栏和旧版几何。
- 需要补齐/保留的旧版产品行为（只读核对）：
  - 旧版 `MarkdownPreview.tsx` 有允许 `file:` URI 和 DOMPurify sanitize 的链接策略、`.md` 主题映射、data-md-theme、PDF 本地 iframe 与远端 PDF 仅链接的安全分流、closed shadowRoot iframe 嵌入解析等；这些不是官方 renderer 的行为。
  - 旧版预览的“主题按钮、复制/打开链接、嵌入解析结果、PDF iframe、HTML/Office/媒体 unsupported”属于 Adlo 产品层；官方 Markdown 只负责 Markdown AST → 元素。不要因为启用 Markdown 就顺手声称实现了 HTML/PDF/Office 预览。
- 对等风险：官方 Markdown 的段落间距、标题字号、代码块、表格、列表缩进、链接颜色/Hover、引用样式与旧版 CSS 未必一致；需以 slot-2 代表文档（长文档、嵌套列表、表格、代码 fence、任务列表、超深嵌套）做 CDP/golden 对比，差异登记到 feature ledger。R2c2d 已明确代码高亮和 HTML/PDF/Office/av 延期（`issues/12`，blocked R5/R8），启用 `syntax` 或把语法色纳入 Markdown 会改变该延期边界，需单独决定而不是悄悄扩大范围。[feature-ledger.md:28](../parity/feature-ledger.md#L28)

### 5.3 Diff：官方 Viewer 可复用，但 Adlo 已有自研 viewer 与工具栏

- 当前 `adlo/rune-app/src/features/changes/view.rs` 有自研 `build_side_by_side_rows`/`compute_line_diff` 和 `inline_diff_view`/`side_by_side_view`，工具栏状态包含 inline/side-by-side、自动换行、行号、自动折叠不可用、折叠所有等；行号/换行/配色等已在旧版对等中接收检验。
- 官方 `DiffView` 是**组件级替代候选**，不是“把 R3 整个页面交给它”：
  - 应替换的是 diff 行渲染/虚拟化/行选择/行折叠/滚动的主视图；
  - 保留 Adlo 的 `changes` 状态、文件列表/树、工具栏、菜单项、i18n、字体缩放、行号/换行控件、空态与请求 lifecycle；
  - 旧版 `changes.autoCollapseUnavailable` 是“自动折叠不可用”的当前产品行为，不应为了适配官方“可展开未改区域”就擅自恢复自动折叠；
  - 旧版重型 gate（`classifyDiffTier`、`HeavyDiffPanes`、确认阈值）是否在新 viewer 上继续存在、还是官方虚拟化后在后续 R6 patch review 阶段重新评估，需要产品/对等决策与单独工单，不应在 R4b 中顺带删掉。
- 建议以 `DiffView` 的公共 API 做新 spike：把旧/新文本经 `DiffOptions::from_texts` 生成 `FileDiff`，用 `DiffState` 持有 mode/wrap/collapsed/highlighter，`DiffView::new` 绑定到页面状态；用 `.labels(...)` 对齐旧中文文案（注意标签覆盖是否完整，需实际测试），并覆盖 50k 行 diff、白空格、rename/binary、折叠/展开、inline/split 切换、滚动/选择、键盘焦点等。只有在 spike 通过之后才替换生产 view。

### 5.4 CodeEditor、Tree/Table、Inputs/Overlays

- **CodeEditor**：当前 R2 自研编辑器与旧版 CSS/CodeMirror 交互已有较深绑定，且禁用了某些 CodeMirror 特定能力；官方 `CodeEditor` 可作为未来“编辑 surface”的候选，不能在本次迁移中把 R2 已对等行为视为可免费替换。唯一例外是若后续要补“多语言语法/fold/行号 gutter 新能力”，先 spike 小范围，保留 Adlo 的标签、保存、查找、字体缩放与焦点逻辑。
- **Tree/Table**：`table` 已启用，`Tree`/`FileTree` 是公开的虚拟化实现；当前 Adlo 的文件树/多工作区选择逻辑复杂且是旧版对等核心，不建议现在整体换掉。将 `Tree`/`FileTree` 作为未来大数据目录或统一 ARIA 树交互的候选；新的大表格/大列表可直接复用 Table 或 `El::virtual_rows`，但要在 Adlo 门面内。
- **TextInput/TextArea/Overlays**：小而密的旧版控件（31px 工具条、右侧多标签、文件行、菜单项、Tooltip 位置、Dialog 尺寸/间距/焦点次序）继续由 Adlo facade/自定义样式控制。官方 Dialog/Menu/Tooltip/Toast 已经存在并被门面包装，可以作为底层行为实现；不要为了“用官方组件”换掉旧版文案、图标、按钮次序或像素几何。

## 6. 建议的 Adlo 采纳策略

### 6.1 决策原则

1. **大而复杂、行为密度高的核心组件优先复用官方 Rune 公共组件**：Markdown renderer、Diff viewer、未来的 CodeEditor/长列表/树；不在 Adlo 重复造一套虚拟列表、Markdown AST renderer、diff 行渲染。
2. **小而密集、旧版几何/文案/焦点强约束的 UI 保持 Adlo 自研轻量封装**：按钮、输入框、工具条、标签、菜单、Tooltip、状态条、弹窗外壳等仍以 slot-2 的 CDP 基线对齐；官方组件只做被包装的底层实现。
3. **官方 example 不是公共 API**：不要把 `rune-kit/examples/*` 复制到 Adlo 后长期分叉；公共组件 `Markdown`/`DiffView`/`CodeEditor` 通过 `kit` 门面使用，example 只作验收参考。
4. **旧版硬基线不变**：ADR 0011 要求布局几何、颜色、字体/图标、文案、键位与鼠标/键盘/焦点流程等价；React DOM/CSS 或抗锯齿无需逐像素一致，但不得因为换官方组件而静默改变行为。差异必须登记到 feature ledger，未实现的 HTML/PDF/Office/av 仍显式 unsupported。
5. **功能开关按需开启**：不把 `studio` 或全部 `rune-kit` features 一股脑打开；每次引入一个组件都评估编译/包体/初始化成本，并在 pin 变更时重跑特征测试。

### 6.2 三类清单

#### (a) 现在可复用/立即低风险复用

- **Markdown 只读 renderer**：为 `adlo-rune` 按需开启 `rune-kit/markdown`，把 Files/Changes 的 `PreviewKind::Markdown` 分支换成 `Markdown`（先只做无语法高亮的只读预览也可；是否同时启 `syntax` 另行决策）。保留 preview 外层壳、标题、文本/unsupported 分支、路径和旧版布局。
- **已经通过门面接入的官方基础组件**：`Dialog`、`Menu`、`Tooltip`、`Toast`、`Tree`、`Table` 等继续走 `kit` 门面；不为迁移而把现有小控件替换成官方默认外观。
- **官方测试设施**：用 `--scene`/`--snap`/`--tree`/`--script` 和 `App::headless_runtime_with_on_ready` 为新的 Markdown/Diff wrapper 写确定性场景和可访问性测试。

#### (b) 需要提取/适配官方 example 或做 spike 的候选

- **DiffView（高优先，但排在当前 R4b 之后）**：以官方 `DiffState` + `DiffView` 替换 Adlo 自研 diff 行 view；保留 Adlo 工具栏/菜单/i18n/字号/主题、自动折叠禁用语义和重型 gate（是否保留由后续产品/对等决定）。先做独立 spike/工单，验证长 diff 性能、焦点、键盘、折叠、行号/换行、旧版截图、暗亮主题；通过后再改生产。R6 补丁审阅若要真做行编辑/评论，可复用同一套 state/view，但仍需单独设计写回安全。
- **CodeEditor**：仅在未来需要官方多语言语法、fold、gutter 等新能力时做 spike。默认保留当前 R2 编辑器；如果采用，只替换编辑 surface，保留 Adlo 标签/保存/查找/字体缩放/脏状态/冲突检测。
- **Tree/FileTree 与 Table 的大规模替换**：当前不整体替换文件树；新的大表格或新树视图可直接用官方 `Tree`/`FileTree`/`Table`/`El::virtual_rows`，再逐步评估旧文件树是否需要迁移。
- **TextInput/TextArea**：仅用于新表单/新模态框或旧版没有的小表面；不批量替换已有旧版输入。若新编辑器文本域替代 TextEdit，记得显式 `.return_inserts_newline(true)`，否则默认 Enter 会提交。
- **菜单/对话框/工具提示的新用法**：可以用官方实现作为底层，但新表面的外观需要通过 Adlo token/facade 校准，不以官方默认样式充当旧版。

#### (c) 应保持 Adlo 自研并对齐旧版 slot-2（CDP 对比）

- 应用壳、面板分栏、31px 工具条、右侧多标签及其右键菜单、终端选择卡、会话/目录/分组折叠等 R4b 已交付几何与交互；
- 文件/变更面板的行高、图标、选中/悬停、过滤、空态与文案；
- diff 工具栏/菜单、主题切换、行号、换行、折叠所有、自动折叠不可用文案、重型 gate 决策与确认交互；旧版 CodeMirror 扩展相关能力（搜索/merge 装饰/语言扩展）和任何 CodeMirror-specific 行为；
- Markdown 的外层预览壳、链接/嵌入/PDF/iframe 策略、HTML/Office/媒体 unsupported 状态、主题按钮；不要把 HTML sanitize 策略替换成未经测试的假设；
- 按钮、输入框、下拉、Tooltip 定位、Dialog 间距/尺寸、Toast、图标资产、字体、中文文案和所有旧版焦点顺序。任何官方组件不具备的旧版小行为，优先在 Adlo wrapper 层修复，不修改只读的 `references/rune`。

### 6.3 推荐顺序

1. **本报告之后先无代码决策**：确认“本次只调研，不改 pin”；把 Markdown 试点和 Diff spike 分成两个独立后续工单（Diff 在 R4b 完成后或并入 R6，避免混乱当前终端切片）。
2. **Markdown 试点（最可控的第一步）**：在 `adlo-rune` 按需启用 `markdown`（`syntax` 根据是否现在就要代码 fence 高亮另议）；在 `kit` 门面定义 Adlo 的 Markdown wrapper/style 映射；替换 `PreviewKind::Markdown` 分支，保留 `Text`/`Unsupported` 和旧版外框；用 slot-2 的 Markdown 样本和 CDP 截图比对标题、段落、列表、引用、表格、链接、代码块、滚动、长文档；更新 golden 时按 AGENTS 要求在账本说明。不顺手扩大 HTML/PDF/Office/av 范围。
3. **Diff spike（第二步，R4b 后）**：新增 spike/issue，定义验收矩阵（unified/split、50k 行、word diff、语法色、行号、wrap、折叠/滚动/选择、键盘、空态、i18n、暗亮）；用官方 `DiffOptions`/`DiffState`/`DiffView` 写小场景；与 slot-2 的 diff 截图和交互录像对照，记录旧版重型 gate 何去何从；通过后迁移 `changes/view.rs` 的 viewer 层，不替换工具栏与文件列表。
4. **CodeEditor 评估（按需求触发）**：等 R2 编辑器增强/语法高亮不再是延期项时再做对照 spike；在此之前不改变已通过旧版对等的自研编辑器。
5. **持续治理**：所有新官方组件经 `kit` 门面导出；每次添加 feature 在 Cargo/文档中记录理由和成本；新增/更新 golden 要说明与旧版差异；升级 Rune pin 前按官方验证命令和新组件 API 再跑一遍，不在未批准时更新 pin。

建议的按需 feature 写法（仅作为后续实现示例，本次不改）：

```toml
# adlo/rune-app/Cargo.toml — 只在决定采纳对应组件后添加
rune-kit = { workspace = true, features = ["markdown"] }
# 如需 Markdown fence 语法色或 Diff 语法色，再评估添加 "syntax"；
# CodeEditor 另需 "code-editor"；不要在这里启用全量 "studio"。
```

这类 feature 会和根清单已启用的 `menu`/`table` 叠加；`rune-kit` 仍保持仓库 pin，不新增另一份 Rune 版本。

## 7. 风险与未决项

| 风险/未知 | 影响 | 控制措施 |
| --- | --- | --- |
| 官方组件视觉默认值 ≠ 旧版 CSS | 行高、间距、颜色、字体、边框和工具栏几何变化；可能触发大量 golden 变化 | 先做代表性文档/diff 的 CDP 对照；样式在 Adlo wrapper/token 层修正；不要用 `--update` 静默吞掉差异；账本登记 |
| feature 引入编译/包体/启动成本 | `markdown`、`syntax`（约 190 语言）、`code-editor` 会扩大依赖和构建；现有 lean 配置被破坏 | 按组件、按需求逐个启用；记录 Cargo 变更；分别跑 wasm/目标检查和现有测试；不启用 `studio` |
| 旧版行为缺口 | HTML sanitize/PDF iframe/嵌入、CodeMirror 扩展、Diff 重型 gate、自动折叠不可用语义、diff 工具栏等官方不覆盖 | 明确列为 Adlo 产品层/保留自研；未实现继续显式 unsupported；逐项登记 feature ledger；验收覆盖鼠标和键盘 |
| `DiffView` 是 viewer，不负责应用交互 | 可能误以为接入后自动获得旧版工具栏、主题菜单、文件树/i18n | 只替换行渲染/虚拟化核心；保留 `changes` 状态机、工具栏、菜单和 i18n；spike 先验证标签/回调 API 是否覆盖中文文案 |
| Markdown 安全与嵌入策略 | 官方 renderer 没有旧版 DOM 的 DOMPurify/iframe 行为；不能假定同等安全边界 | 原生 Rune 渲染不引入浏览器 DOM，但链接/嵌入策略仍由 Adlo 明确控制；HTML/PDF/Office/av 维持 unsupported 或单独设计安全验证；用恶意/超深 Markdown 测试资源限制 |
| `TextArea` 的 Enter 语义与 TextEdit 焦点吞键 | 新编辑器误提交、快捷键失效或 IME/焦点回归 | 多行编辑器显式 `.return_inserts_newline(true)`；全局快捷键用 `on_key_preview`/capture；键盘/IME/CDP 对照纳入验收 |
| 官方 example/文档漂移 | 本地 pin 的 API 可能在上游改名或新增行为；示例不是稳定 API | 引用固定 SHA；升级 pin 必须经批准并重跑验证；只依赖公共导出，不依赖示例内部结构 |
| 复制 example 导致长期分叉 | 后续升级无人维护、Adlo 产品规则混入 demo | 使用公共 `Markdown`/`DiffView`/`CodeEditor` + Adlo 门面；example 仅作参考；禁止向 `references/rune` 写入 |
| headless 测试不能替代视觉基线 | 树/脚本测试通过但 GPU/真实字体/旧版外观不一致 | headless tests 验证状态/可访问性/焦点，`golden.mjs` + `visual-parity.mjs` + slot-2 CDP 截图验证视觉；差异按 ADR 0011 判定 |

未决项：

- Markdown 试点是否现在就启用 `syntax`，还是先交付无代码 fence 高亮的只读 renderer，再按 R2c2d 延期项（`issues/12`）另议？两者编译成本与工单边界不同，需要 lead/产品决定。
- 官方 `DiffView` 接入放在 R4b 之后的独立 spike，还是并入 R6 补丁审阅工单？建议独立 spike，避免影响当前终端对等收口；若 R6 需要行编辑/评论，再在同一组件上追加。
- 官方 Diff 是否在 Adlo 保留旧版重型 gate？官方 viewer 的虚拟化可能让 gate 不再必要，但阈值、降级文案、用户确认行为是旧版产品规则，须单独立项评估；在本报告阶段不要删除。
- CodeEditor 目前没有接入需求触发；如果后续需要 LSP/补全/CodeMirror 特定扩展，官方 `CodeEditor` 是否足够仍需 API/行为验证，不能直接假定。

## 8. 官方验证命令与 Adlo 验收命令

### 8.1 官方仓库（仅后续实现/升级 pin 时执行）

```sh
# 在固定 Rune checkout 根
cargo test -p rune -p rune-mermaid -p rune-kit --features rune-kit/markdown,rune-kit/mermaid
cargo test -p react-port
cargo run -p react-port -- --scene modal --snap target/react-port-modal.png
cargo run -p react-port -- --scene modal --tree target/react-port-modal.json
```

来源：[AGENTS.md 的 Commands](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/AGENTS.md)、[examples/react-port/README.md:23–42](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/examples/react-port/README.md#L23-L42)。

### 8.2 应用级 headless 工具

官方 README 的通用参数（把 `$S` 指向应用可执行文件；在 Adlo workspace 中通常为 `target/debug/adlo` / `target\debug\adlo.exe`）：

```sh
$S --list-scenes
$S --snap out.png [--scene <name>] [--at 0.4] [--settle] [--size 620x520] [--scale 2]
$S --tree tree.json [--settle]
$S --script script.json --frames 24 --every 3 --strip strip.png
```

说明：参数方括号表示 README 的可选项，并非字面量；`--script` 的 `type` 作用于当前焦点，`tap`/`focus_key` 切焦点，`wait_s` 等待，`cmd: true` = 平台主修饰键（Windows/Linux 为 Ctrl），`ctrl: true` = 物理 Ctrl；`--keys`/`--pointer` 调试输入可视化。带 `App::on_ready` 的取数逻辑在 `App::headless_runtime` 默认不运行，测试须用 `headless_runtime_with_on_ready` 或 CLI `--realtime`。（[crates/rune/README.md Agent tooling](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune/README.md#L465)）

### 8.3 Adlo 本地验收命令

这些命令来自本仓库 [`AGENTS.md`](../../../AGENTS.md)，应在后续实现工单中执行，而不是本调研中修改代码：

```powershell
cd adlo
cargo check -p adlo-rune
cargo test -p adlo-rune --lib
cargo clippy -p adlo-rune --all-targets -- -D warnings
node scripts/scene-smoke.mjs
node scripts/golden.mjs
node scripts/visual-parity.mjs
node scripts/check.mjs
```

若测试需要更新 golden，不能只运行 `node scripts/golden.mjs --update` 覆盖；按 AGENTS 约定必须在 feature ledger 中说明。Markdown/Diff 迁移的完成标准至少包括：Rune 场景树/可访问性、键盘与焦点、鼠标/滚动、暗亮主题、长内容/长 diff、旧版 slot-2 CDP 对照与 golden 差异说明；仅有 headless tree 通过不算完成。

## 9. 主要来源索引

- 官方迁移总纲：[`REACT.md`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/REACT.md)（固定 SHA 全部 132 行；核心模型 L7–12、映射 L14–33、取数示例 L70–102、陷阱 L103–132）
- 官方 React port 对照与命令：[`examples/react-port/README.md`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/examples/react-port/README.md)、[`react/App.tsx`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/examples/react-port/react/App.tsx)、[`src/lib.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/examples/react-port/src/lib.rs)、[`tests/port.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/examples/react-port/tests/port.rs)
- Rune 运行时与性能/工具：[`crates/rune/README.md`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune/README.md)、[`AGENTS.md`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/AGENTS.md)、[`WEB.md`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/WEB.md)
- rune-kit 组件总览与 feature：[`crates/rune-kit/README.md`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit/README.md)、[`crates/rune-kit/Cargo.toml`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit/Cargo.toml)、[`rune-kit-core/src/lib.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/lib.rs)
- Markdown 实现与文档：[`rune-kit-core/src/markdown.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/markdown.rs)、[`rune-kit/examples/markdown_math.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit/examples/markdown_math.rs)
- Diff 文档/状态/视图/示例：[`diff/mod.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/diff/mod.rs)、[`diff/state.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/diff/state.rs)、[`diff/view.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/diff/view.rs)、[`examples/diff.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit/examples/diff.rs)
- CodeEditor：[`code_editor/mod.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/code_editor/mod.rs)、[`code_editor/surface.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/code_editor/surface.rs)
- Tree/FileTree：[`tree/view.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/tree/view.rs)、[`tree/file_tree.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/tree/file_tree.rs)、[`examples/tree.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit/examples/tree.rs)
- TextInput/TextArea：[`controls/text_input/input.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/controls/text_input/input.rs)、[`controls/text_input/area.rs`](https://github.com/anomalyco/rune/blob/2327e7048dbd4ab3731ccd2186f69890840c88ca/crates/rune-kit-core/src/controls/text_input/area.rs)
- Adlo 内部分析依据：[`AGENTS.md`](../../../AGENTS.md)、[`ADR 0011`](../adr/0011-legacy-ui-ux-hard-baseline.md)、[`feature-ledger.md`](../parity/feature-ledger.md)、[`design-system/README.md`](../design-system/README.md)、[`adlo/Cargo.toml`](../../Cargo.toml)、[`kit/preview.rs`](../../rune-app/src/kit/preview.rs)、[`features/changes`](../../rune-app/src/features/changes)
