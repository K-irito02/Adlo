# 扫描与 HTML 报告指南（Phase 1–2）

> 配合 `SKILL.md` 使用；方法基线来自 `improve-codebase-architecture` 与 `codebase-design`（`SKILL.md`、`DEEPENING.md`、`DESIGN-IT-TWICE.md`），并包含本仓对 HTML 审查报告的硬性要求（暗主题「用大白话说」「after 之后，请这样验」、存放与索引、交付前自检）以及性能 / 资源要求。

## 1. 扫描前

- 先读 `GLOSSARY.md`、`docs/adr/README.md`（按域定位 ADR）、`docs/agents/domain.md`，以及相关 `.agents/rules/`（`dev-rules`、`phase-boundary`、`hint-color-usage`、`rust-patterns` 等）与 `docs/knowledge-base/` 对应域。
- 用 `codegraph-knowledge-graph` 查符号、调用链与变更影响面；字面量（i18n key、文案、CSS 类名、配置键、命令键值）用 `grep`；单文件细节直接 `read`。
- 读台账：`docs/architecture/deepening/BACKLOG.md` 的「域覆盖表」与 `open` 项；`stale` 项先重验锚点再决定去留。
- **范围（默认不从 git 热点起手）**：用户点名方向 > 台账 `open` top 3 > 最冷 2 个域（覆盖表里「最近扫描」最久 / 未扫描）。`git log` 只用于：给已落地候选做回归核对、给冷区挑入口文件（`git log --oneline -n 20`、`git show --stat --summary <sha>`、`git log --format= --name-only <range>`；不要无过滤 `git show` / `git log -p`——单行生成物会输出 MB 级内容；临时统计脚本落 `$env:TEMP` 再跑，见 [agent-products.md](../../../../docs/agents/agent-products.md#单行生成物)）。
- **冷却**：台账最近 2 轮 `landed` 的模块不出新卡，除非有回归证据（失败测试 / 遥测 / 用户报告）；证据写进候选卡与进度文件。
- **门槛与上限**：新卡至少满足一条——删 ≥1 个 module 或 ≥80 行；有可测指标；解锁一个点名的用户能力；不达标记台账 `micro`，走 `root-cause-to-close`。每轮 1–3 项。
- 只审高杠杆区域，不求全量理论重构。
- 可派一个 fresh context 子代理走查代码库，自行走查也可以；子代理返回证据（文件:行、调用路径、测量方法），主代理核对后再成卡。

## 2. 词汇纪律（codebase-design）

技术叙述（报告的非「大白话」部分、进度文件、决策记录）**只用**：**module**、**interface**、**implementation**、**depth**、**deep / shallow**、**seam**、**adapter**、**leverage**、**locality**。

- 不用 *component / service / unit* 代替 module；不用 *API / signature* 代替 interface（interface 包含调用者必须知道的一切：类型、不变量、顺序、错误模式、配置、性能特征）；不用 *boundary / layer / wrapper* 代替 seam/module。
- 例外：每个候选的「用大白话说」块**禁止**使用 module / seam / interface / depth 等术语，改用日常语言与类比（见 §5、§6）。
- **Depth** = 接口带来的 leverage：小接口背后大量行为；浅模块 = 接口几乎和实现一样复杂。
- **Deletion test**：删掉模块后复杂度消失 = pass-through；复杂度在多个调用点重现 = 在挣饭吃。
- **Seam 纪律**：一个 adapter 只是假设接缝，两个 adapter 才是真实接缝（如生产 + 测试）；内部接缝可达，但别为测试暴露到外部接口。
- **依赖分类**（DEEPENING.md）：`in-process`（纯计算/内存，直接合并测）、`local-substitutable`（本地替身可用）、`ports & adapters`（自有远程服务，定义 port + HTTP/内存 adapter）、`true external`（第三方，注入 port + mock adapter）。
- **测试策略**：replace, don't layer——旧浅模块单测在新接口测试到位后删除；新测试只断言接口可观察行为，不测内部状态。

## 3. 架构加深信号（逐项问）

- 理解一个概念是否要在多个小模块 / 纯函数间来回跳（locality 差）？
- 哪些模块是浅模块：接口复杂度接近实现复杂度？
- 哪些纯函数是为测试而抽，但真实缺陷藏在调用处（没有 locality，interface 不是测试面）？
- 哪些模块跨接缝泄漏、互相摸内部数据、需要长链调用（message chains）？
- 哪些区域没测试，或难通过当前接口测试？
- 哪些包装 / 中间人只转发；删掉后复杂度会被集中而不是转移？

## 4. 性能 / 资源信号（逐项问；Adlo 为线索不是结论）

> 先测量后下结论；没有基线就写「测量计划」，不要编造收益数字。性能退化不看日志猜，先建计时 harness / profiler / query plan / rAF 或 DOM 采样 / payload 大小。

| 维度 | 重点检查 |
| --- | --- |
| CPU / 主线程 / 事件循环 | Tauri 同步 command 里做文件 I/O、子进程、重计算阻塞主线程；React 重渲染 / selector 不稳定 / 大列表全量计算；启动期同步工作；重复解析 / regex / 序列化；忙循环 / 过频 rAF；过度动画与布局抖动 |
| 内存 / 资源生命周期 | 无界 `Map`/`Set`/缓存/缓冲/队列；事件、IPC 订阅、MutationObserver、定时器未清理；object URL / Blob / DOM 节点残留；重复大 payload 拷贝 / base64 / JSON 往返；隐藏面板仍挂载；WebView2、PTY、子进程、DB 连接等原生句柄生命周期 |
| 磁盘 I/O / 存储 / 启动 | 重复读盘 / 写盘；SQLite N+1、缺索引、全表扫描；watcher 过频；重复 spawn 进程；冷启动导入 / bundle 体积；启动阶段日志与初始化；网络缓存策略 |
| 渲染 / GPU / 能耗 | 隐藏或最小化窗口仍跑定时器 / 动画 / 轮询；无意义合成层、大面积重绘、backdrop-filter、layout shift；后台空闲耗电；dev 与 prod 行为差异；长任务拆分 |
| 线程 / 并发 | 主线程等待 IPC / 锁 / channel；并发重复请求无合并 / 去重；旧请求晚到覆盖新状态；大任务串行阻塞其他入口；取消 / 超时缺失 |

**性能 ↔ 资源权衡表（候选必须写）：**

| 手段 | 可能收益 | 可能代价 / 风险 | 何时值得 |
| --- | --- | --- | --- |
| 缓存 / memo | 延迟下降、重复计算减少 | 内存上涨、失效复杂度、数据过期 | 读多写少、计算贵、可明确失效键 |
| 批处理 / 防抖 / rAF 合帧 | 主线程峰值下降、重绘减少 | 交互延迟、状态时序复杂 | 高频事件、大批量输出 |
| 懒加载 / 虚拟列表 | 启动/首屏更快、内存更少 | 首次使用时延迟、滚动/状态复杂度 | 非首屏大模块、长列表 |
| 索引 / 持久化缓存 | 查询更快 | 写入成本上升、磁盘占用、迁移/一致性 | 高频查询、数据量大 |
| 移出主线程 / 异步化 | UI 更顺滑、吞吐提升 | 线程/状态复杂度、额外内存与 IPC | 重计算、I/O、解析 |
| 压缩 / 流式 / 批量 IPC | 内存与 IPC 开销下降 | 延迟/复杂度、解码成本 | 大 payload、高频数据流 |
| 降级 / 限流 / 后台暂停 | 空闲资源消耗下降 | 恢复时延迟、用户体验差异 | 不可见/空闲态、低频后台任务 |

## 5. 候选字段（进度文件、报告与轮次 README 共用）

每个候选 **C1…Cn / 01…N** 必须写全（缺项不进报告）；旧进度里的 `D1…Dn` 只是历史别名，新记录统一 `C1…Cn`：

- **台账 ID**：`B-<n>`（新发现先建台账条目；已有条目更新锚点与「最近核验」；`micro` 项不进卡）。
- **标题**：短、直接命名加深（如 “Collapse the X pipeline” / “Move Y off the UI thread”）。
- **类型**：depth / seam / locality / performance / resource / tradeoff。
- **推荐强度**：`Strong` / `Worth exploring` / `Speculative`。
- **证据来源**：实测 / codegraph / 遥测 / issue / 代码事实（说明是哪种，未实测的写「假设」）。
- **依赖类别**（每个候选必填 tag）：`in-process` / `local-substitutable` / `ports & adapters` / `mock`。
- **文件 / 模块**：具体路径与 module 名（`path:line` 可追溯）。
- **Problem**：一句话，问题是什么、为何造成摩擦。
- **Solution**：一句话，改什么（不展开实现细节）。
- **Wins**：≤6 条短句，优先 `codebase-design` 词汇（如 `leverage: one interface, N call sites`、`locality: fixes concentrate`、`delete 4 shallow wrappers`）或具体指标。
- **Before / After 图意**：选一种图示与两栏对比（见 §6）。
- **用大白话说**：3–5 句，固定标签；**不用** module / seam / interface / depth 等术语；讲清：① 这条摩擦在用户或维护者侧表现成什么；② 为什么现在的代码会这样；③ after 之后有什么不同。允许用代码路径或界面名词（面板、终端、补丁评审），并用「像……一样」的日常类比。
- **after 之后，请这样验**：两列内容（HTML 固定两列布局）：
  - **影响的层面 / 功能**：after 会触达的界面位置、持久化数据、运行模式；用短句，不写实现细节。
  - **桌面 / 浏览器各走一遍**：编号步骤，必须可执行——写清入口（哪个面板/菜单）、操作、观察点（应看到什么 / 不应看到什么）；能用命令或脚本的地方给出命令（如 `window.__adlPerf.snapshot()`、`tput cols`、`read-webview-state.mjs`）。至少覆盖：正常路径、一条边界（重启 / 空列表 / 大文件 / 关闭面板）、以及双端差异点（如浏览器模式无原生 WebView）。
- **Performance & resources**：影响维度、基线/测量方法（命令或 harness）、预期收益/代价（已测 or 假设）、权衡（哪些会变差、约束、放弃的方案）。
- **测试接缝与验证计划**：公共接缝、抓什么/漏什么、期望值真源、删除性推演思路。
- **ADR / 规则冲突**（如有）：引用 ADR / 规则 + 一句为何值得重开或已遵守。

## 6. HTML 报告规范（本仓硬性要求）

### 存放与索引

- **触发**：候选 ≥2 且用户要对比时才出报告；1 项直接进 Matt 流程（在进度文件与轮次 README 记「单项，未出 HTML」）。
- 报告路径：`docs/architecture/reviews/<YYYY-MM-DD>-<主题 slug>/architecture-review.html`；单个自包含 HTML，**不要写进系统临时目录或仓库外**。
- 进度与审查报告归档独立存放：进度在 `docs/architecture/deepening/YYYY-MM/progress-YYYY-MM-DD-HHmmss.md`（模板 `docs/architecture/deepening/_template.md`），Phase 4 报告在 `docs/architecture/deepening/YYYY-MM/reviews/<progress-stem>/`；不与 `docs/root-cause-to-close/` 共用。
- 同目录 `README.md`：本轮摘要、候选与状态表（状态：`未开始 / 进行中（分支名）/ 已落地（提交）/ 已否决（ADR 或理由）`）、范围与未覆盖项、下一步。
- 同目录 `plan.md`：执行顺序与理由、每项完成定义、各候选落地要点（作为后续 Spec 轴规格真源之一）。
- 更新 `docs/architecture/reviews/README.md` 的轮次索引与「按能力域找候选」表；新目录首次出现时，在 `docs/architecture/README.md` 的 `reviews/` 一节登记。
- 生成后打开给用户：Windows `start <path>`（或直接打开仓库路径）、macOS `open`、Linux `xdg-open`，并告知绝对路径 / 仓库相对路径。

### 暗主题（只提供暗色外观）

- **不要**亮色 fallback 或主题切换。
- 基准配色：
  - 页面底：`#070b14`；正文：`slate-200`；次要文字：`slate-400/500`
  - 卡片：`#0c1220`，边框 `#1e293b`；图示容器：`#0a0f1a`
  - 强调：emerald（deep module / 验证块）；警示：amber；泄漏：red-400
- Mermaid 必须暗色主题：`mermaid.initialize({ theme: "dark", themeVariables: { background: "#0a0f1a", primaryColor: "#1e293b", primaryTextColor: "#e2e8f0", lineColor: "#64748b" } })`；`classDef` 的 `fill` 也要暗色值，不要留白底节点。
- 自绘图示同样遵守：条形 / 网格单元用深灰底，不要白底。
- 图示交互控件与灯箱沿用同一暗色基准（页面底 `#070b14`、图示底 `#0a0f1a`、边框 `#1e293b / #2b3a50`、强调 emerald）；不得出现白底控件或亮色灯箱。

### 图示交互（所有 Mermaid 图，强制）

- **覆盖类型**：流程图、依赖关系图 / 有向图、配置关系图、时序图、状态图等所有 `<pre class="mermaid">` 一律走同一套通用交互（只操作渲染后的 `<svg>` 与 `viewBox`，不按图类型分支）。
- **就地操作（每个图框）**：初始「适应窗口」；鼠标在图框内直接滚轮缩放（**不按修饰键**，以鼠标位置为锚点；在图框内 `preventDefault()` 不让页面滚动——这是有意的权衡，图框外页面正常滚动）；按住拖拽平移；双击或「适应」复位（图框单击不触发动作，避免与双击复位冲突）；右下常驻工具条 `− / 比例 / + / 适应 / 放大`；画布聚焦后键盘 `+` / `-` 缩放、`0` 复位、方向键平移、`Enter` / 空格打开灯箱；**点右下「放大」按钮（或画布聚焦后按 `Enter` / 空格）**打开灯箱。
- **灯箱（全页共用一个）**：暗色遮罩 + 居中大画布；滚轮以鼠标位置缩放、拖拽平移、双击 /「适应」复位、「100%」切到 1:1、`− / +` 按钮；`Esc`、✕ 或点遮罩关闭，并把焦点还给来源图。打开时**克隆**来源 SVG（原图留在原框）；克隆必须重写全部 `id`（前缀 `pz<n>-`）并同步 `url(#…)` / `href="#…"`、`aria-labelledby` 与 SVG 内部 `<style>` 选择器，保证全页无重复 `id`、克隆样式与源码一致；关闭时清空克隆并 `detach`。
- **性能 / 资源约束**：交互只改 SVG 的 CSS `transform: translate(...) scale(...)`，不重新渲染 Mermaid、不重写 DOM；无定时器 / 轮询 / rAF 循环（仅打开灯箱时一次 `requestAnimationFrame` 等待布局）；每个画布一个 `ResizeObserver`，仅在 `fit` 模式且尺寸变化时重算；`wheel` 监听只挂在 `.diagram-stage` 上（`{ passive: false }`）；灯箱关闭即释放克隆节点。
- **按钮与灯箱头部外观**：「放大」按钮与「适应」等工具栏按钮同款，不得加单独的绿色 / 强调色或边框（`data-diagram-open` 只作为钩子，不写专属样式）；灯箱头部标题容器 `flex: 1; min-width: 0`，让提示文案与关闭按钮始终贴靠弹窗顶部最右侧（标题过长时在容器内截断，不把右侧控件挤到中间）。
- **自包含边界**：除 Tailwind CDN、Mermaid ESM CDN 外不引入任何外部库 / 字体 / 图片；交互 CSS 与脚本内联在报告 HTML 中（参考实现见下），只负责图示缩放 / 平移 / 灯箱，不写业务逻辑。
- **检查器契约（`check-review-html.mjs` 静态 + 交互门禁依赖这些钩子）**：

| 位置 | 必需属性 / 值 | 说明 |
| --- | --- | --- |
| 每个图 | `data-diagram-frame` | 一个 Mermaid 图一个；运行脚本初始化完成后写 `data-diagram-ready="true"` |
| 图框画布 | `data-diagram-stage` | 包含 `<pre class="mermaid">`，`tabindex="0"` |
| 图框控件 | `data-diagram-controls`、`data-diagram-pct`、`data-diagram-action="zoom-out" / "zoom-in" / "fit"`、`data-diagram-open` | 每图一套；「放大」按钮打开灯箱 |
| 灯箱 | `data-diagram-lightbox`（初始 `hidden`）、`data-lightbox-stage`、`data-diagram-lightbox-title`、`data-diagram-close` | 全页仅一个 |
| 灯箱控件 | `data-lightbox-pct`、`data-lightbox-action="zoom-out" / "zoom-in" / "fit"`（推荐再带 `"actual"`） |  |

### 骨架

```html
<!doctype html>
<html lang="zh-CN">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>Architecture deepening for {{repo}}</title>
    <script src="https://cdn.tailwindcss.com"></script>
    <style>
      body { font-feature-settings: "kern"; }
      .seam { stroke-dasharray: 4 4; }
      .leak { stroke: #f87171; }
      .deep { background: linear-gradient(135deg, #0f172a, #1e293b); }
      /* 追加下方「图示交互参考实现」的 CSS */
    </style>
  </head>
  <body class="bg-[#070b14] text-slate-200 font-sans antialiased">
    <main class="max-w-6xl mx-auto px-6 py-12 space-y-10">
      <header>…repo / 日期 / 图例…</header>
      <section id="candidates" class="space-y-10">
        <article id="c1" class="rounded-xl border border-slate-800 bg-[#0c1220] p-6 space-y-5">
          <!-- header / files / problem / solution / wins / 大白话 / after 验证 -->

          <div class="grid md:grid-cols-2 gap-4">
            <div class="diagram-shell" data-diagram-frame>
              <div class="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
                <p class="label-xs"><span class="diagram-title">before · …</span></p>
                <p class="diagram-hint">滚轮缩放 · 拖拽平移 · 双击复位</p>
              </div>
              <div class="diagram-viewport">
                <div class="diagram-stage" data-diagram-stage tabindex="0" role="group" aria-label="可缩放图示：before · …">
                  <pre class="mermaid">
flowchart LR
  A["…"] --> B["…"]
                  </pre>
                </div>
                <div class="diagram-controls" data-diagram-controls role="toolbar" aria-label="图示缩放控制">
                  <button type="button" class="diagram-btn" data-diagram-action="zoom-out" aria-label="缩小" title="缩小（-）">−</button>
                  <span class="diagram-pct" data-diagram-pct>100%</span>
                  <button type="button" class="diagram-btn" data-diagram-action="zoom-in" aria-label="放大" title="放大（+）">+</button>
                  <span class="diagram-sep"></span>
                  <button type="button" class="diagram-btn" data-diagram-action="fit" title="适应窗口（0 / 双击）">适应</button>
                  <button type="button" class="diagram-btn" data-diagram-open aria-label="在灯箱中放大查看" title="在灯箱中放大查看">放大</button>
                </div>
              </div>
            </div>
            <!-- after 图同上：每个 Mermaid 图各自一个 data-diagram-frame / data-diagram-stage / 控件四件套 -->
          </div>

          <div class="rounded-lg bg-slate-800/40 border-l-2 border-emerald-400/50 px-4 py-3">
            <p class="text-[.65rem] uppercase tracking-wider text-slate-500 mb-1">用大白话说</p>
            <p class="text-sm text-slate-300 leading-relaxed">……</p>
          </div>

          <div class="rounded-lg border border-emerald-500/25 bg-emerald-500/[0.06] px-4 py-3">
            <p class="text-[.65rem] uppercase tracking-wider text-emerald-400 mb-2">after 之后，请这样验</p>
            <div class="grid md:grid-cols-2 gap-5 text-sm">
              <div>
                <p class="text-xs font-semibold text-slate-300 mb-1">影响的层面 / 功能</p>
                <ul class="text-xs text-slate-300 space-y-1"><li>· ……</li></ul>
              </div>
              <div>
                <p class="text-xs font-semibold text-slate-300 mb-1">桌面 / 浏览器各走一遍</p>
                <ol class="list-decimal ml-4 space-y-1 text-xs text-slate-300"><li>……</li></ol>
              </div>
            </div>
          </div>
        </article>
      </section>
      <section id="top-recommendation">…</section>
    </main>

    <div class="diagram-lightbox" data-diagram-lightbox hidden>
      <div class="diagram-lightbox-panel" role="dialog" aria-modal="true" aria-labelledby="diagram-lightbox-title">
        <header class="diagram-lightbox-head">
          <div class="min-w-0">
            <p class="label-xs">放大检视</p>
            <h2 id="diagram-lightbox-title" data-diagram-lightbox-title>—</h2>
          </div>
          <p class="diagram-hint hidden sm:block">滚轮缩放 · 拖拽平移 · 双击复位 · Esc 关闭</p>
          <button type="button" class="diagram-btn" data-diagram-close aria-label="关闭灯箱" title="关闭（Esc）">✕</button>
        </header>
        <div class="diagram-lightbox-body">
          <div class="diagram-stage diagram-lightbox-stage" data-lightbox-stage tabindex="0" role="application" aria-label="灯箱放大画布"></div>
          <div class="diagram-controls diagram-lightbox-controls" role="toolbar" aria-label="灯箱缩放控制">
            <button type="button" class="diagram-btn" data-lightbox-action="zoom-out" aria-label="缩小" title="缩小（-）">−</button>
            <span class="diagram-pct" data-lightbox-pct>100%</span>
            <button type="button" class="diagram-btn" data-lightbox-action="zoom-in" aria-label="放大" title="放大（+）">+</button>
            <span class="diagram-sep"></span>
            <button type="button" class="diagram-btn" data-lightbox-action="fit" title="适应窗口（0 / 双击）">适应</button>
            <button type="button" class="diagram-btn" data-lightbox-action="actual" title="100%">100%</button>
          </div>
        </div>
      </div>
    </div>

    <!-- 末尾原样内联下方「图示交互参考实现」的 <script type="module">（替换 deterministicIDSeed） -->
  </body>
</html>
```

### 图示交互参考实现（CSS + JS，原样内联）

> 与通过 `check-review-html.mjs` 的样例一致；生成报告时把下面 CSS 并入 `<style>`、把最后的 `<script type="module">` 原样放在 `</body>` 前（仅替换 `deterministicIDSeed` 为当轮唯一值）。

```css
.label-xs { font-size: .65rem; letter-spacing: .12em; text-transform: uppercase; color: #94a3b8; }
.diagram-shell { border: 1px solid #1e293b; background: #0a0f1a; border-radius: .6rem; padding: .75rem; }
.diagram-viewport { position: relative; height: 300px; margin-top: .25rem; overflow: hidden; border-radius: .4rem; background: #070b14; }
.diagram-stage { position: absolute; inset: 0; overflow: hidden; outline: none; cursor: grab; touch-action: none; }
.diagram-stage.is-dragging { cursor: grabbing; }
.diagram-stage:focus-visible { box-shadow: inset 0 0 0 1px rgba(52, 211, 153, 0.45); }
.diagram-stage pre.mermaid { position: absolute; inset: 0; display: block; margin: 0; padding: 0; overflow: visible; border: 0; background: transparent; white-space: normal; text-align: left; }
.diagram-controls { position: absolute; right: 8px; bottom: 8px; z-index: 4; display: flex; align-items: center; gap: 2px; padding: 3px; border: 1px solid rgba(51, 65, 85, 0.95); border-radius: 8px; background: rgba(7, 11, 20, 0.9); backdrop-filter: blur(4px); }
.diagram-btn { display: inline-flex; align-items: center; justify-content: center; min-width: 24px; height: 24px; padding: 0 6px; border: 1px solid transparent; border-radius: 5px; background: transparent; color: #cbd5e1; font-size: 10.5px; line-height: 1; cursor: pointer; }
.diagram-btn:hover { background: #1e293b; color: #f1f5f9; }
.diagram-btn:focus-visible { outline: 2px solid rgba(52, 211, 153, 0.6); outline-offset: 1px; }
.diagram-pct { min-width: 38px; color: #94a3b8; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 10px; text-align: center; user-select: none; }
.diagram-sep { width: 1px; height: 14px; margin: 0 2px; background: #263449; }
.diagram-hint { font-size: .6rem; letter-spacing: .02em; text-transform: none; color: #64748b; }
.diagram-lightbox { position: fixed; inset: 0; z-index: 80; display: flex; align-items: center; justify-content: center; padding: 20px; background: rgba(2, 6, 23, 0.84); backdrop-filter: blur(5px); }
.diagram-lightbox[hidden] { display: none; }
body.report-lightbox-open { overflow: hidden; }
.diagram-lightbox-panel { display: flex; flex-direction: column; width: min(1280px, 96vw); height: min(880px, 92vh); overflow: hidden; border: 1px solid #2b3a50; border-radius: 14px; background: #0c1220; box-shadow: 0 30px 100px rgba(0, 0, 0, 0.65); }
.diagram-lightbox-head { display: flex; align-items: center; gap: 12px; padding: 10px 14px; border-bottom: 1px solid #1e293b; background: #0b1220; }
.diagram-lightbox-head > div { flex: 1; min-width: 0; }
.diagram-lightbox-head .diagram-hint, .diagram-lightbox-head .diagram-btn { flex: 0 0 auto; }
.diagram-lightbox-head h2 { margin: 0; overflow: hidden; color: #f1f5f9; font-size: 13px; font-weight: 600; text-overflow: ellipsis; white-space: nowrap; }
.diagram-lightbox-body { position: relative; flex: 1; min-height: 0; background: #070b14; }
.diagram-lightbox-stage { cursor: grab; touch-action: none; }
.diagram-lightbox-controls { left: 50%; right: auto; bottom: 14px; transform: translateX(-50%); }
```

```html
<script type="module">
  import mermaid from "https://cdn.jsdelivr.net/npm/mermaid@11/dist/mermaid.esm.min.mjs";

  mermaid.initialize({
    startOnLoad: false,
    theme: "dark",
    securityLevel: "loose",
    deterministicIds: true,
    deterministicIDSeed: "adlo-arch-<YYYY-MM-DD>",
    themeVariables: {
      background: "#0a0f1a",
      primaryColor: "#1e293b",
      primaryTextColor: "#e2e8f0",
      primaryBorderColor: "#475569",
      secondaryColor: "#0f172a",
      tertiaryColor: "#0b1120",
      lineColor: "#64748b",
      edgeLabelBackground: "#0b1120",
      clusterBkg: "#0f172a",
      clusterBorder: "#334155",
      actorBkg: "#1e293b",
      actorBorder: "#475569",
      actorTextColor: "#e2e8f0",
      signalColor: "#94a3b8",
      signalTextColor: "#e2e8f0",
      labelBoxBkgColor: "#1e293b",
      labelBoxBorderColor: "#475569",
      noteBkgColor: "#1e293b",
      noteTextColor: "#e2e8f0",
      noteBorderColor: "#475569",
      fontSize: "12px",
      fontFamily: 'ui-monospace, SFMono-Regular, Menlo, Consolas, "Microsoft YaHei", monospace',
    },
  });

  const $ = (selector, root = document) => root.querySelector(selector);
  const $$ = (selector, root = document) => Array.from(root.querySelectorAll(selector));
  const lightboxEl = $("[data-diagram-lightbox]");
  const lightboxStage = $("[data-lightbox-stage]");
  const lightboxTitle = $("[data-diagram-lightbox-title]");
  const lightboxPct = $("[data-lightbox-pct]");
  let lightboxPz = null;
  let lightboxTrigger = null;
  let cloneSeq = 0;

  function prepareSvg(svg) {
    let vb = svg.viewBox && svg.viewBox.baseVal;
    if (!vb || !vb.width || !vb.height) {
      try {
        const bb = svg.getBBox();
        if (bb && bb.width && bb.height) svg.setAttribute("viewBox", `${bb.x} ${bb.y} ${bb.width} ${bb.height}`);
      } catch {}
      vb = svg.viewBox && svg.viewBox.baseVal;
    }
    const w = vb && vb.width ? vb.width : 800;
    const h = vb && vb.height ? vb.height : 400;
    svg.setAttribute("width", String(w));
    svg.setAttribute("height", String(h));
    Object.assign(svg.style, {
      maxWidth: "none",
      width: `${w}px`,
      height: `${h}px`,
      position: "absolute",
      left: "0",
      top: "0",
      margin: "0",
      transformOrigin: "0 0",
      display: "block",
      transform: "",
      visibility: "visible",
    });
    return { w, h };
  }

  class PanZoom {
    constructor(stage, { paddingX = 16, paddingY = 16, onChange, onActivate } = {}) {
      this.stage = stage;
      this.paddingX = paddingX;
      this.paddingY = paddingY;
      this.onChange = onChange;
      this.onActivate = onActivate;
      this.svg = null;
      this.w = 1;
      this.h = 1;
      this.scale = 1;
      this.tx = 0;
      this.ty = 0;
      this.minScale = 0.05;
      this.maxScale = 8;
      this.mode = "fit";
      this.drag = null;
      this._bind();
      this.resizeObserver = new ResizeObserver(() => {
        if (!this.svg || this.stage.clientWidth < 2 || this.stage.clientHeight < 2) return;
        if (this.mode === "fit") this.fit();
      });
      this.resizeObserver.observe(stage);
    }

    _bind() {
      const stage = this.stage;
      stage.addEventListener("pointerdown", (event) => {
        if (!this.svg) return;
        if (event.pointerType === "mouse" && event.button !== 0) return;
        if (event.target instanceof Element && event.target.closest("button, input, a, select, textarea")) return;
        event.preventDefault();
        if (stage.hasAttribute("tabindex")) stage.focus({ preventScroll: true });
        try {
          stage.setPointerCapture(event.pointerId);
        } catch {}
        this.drag = { id: event.pointerId, startX: event.clientX, startY: event.clientY, baseTx: this.tx, baseTy: this.ty, moved: false };
        stage.classList.add("is-dragging");
      });
      stage.addEventListener("pointermove", (event) => {
        const drag = this.drag;
        if (!drag || drag.id !== event.pointerId) return;
        const dx = event.clientX - drag.startX;
        const dy = event.clientY - drag.startY;
        if (!drag.moved && Math.hypot(dx, dy) > 3) drag.moved = true;
        if (!drag.moved) return;
        this.tx = drag.baseTx + dx;
        this.ty = drag.baseTy + dy;
        this.mode = "manual";
        this.apply();
      });
      const endDrag = (event) => {
        if (!this.drag || this.drag.id !== event.pointerId) return;
        try {
          stage.releasePointerCapture(event.pointerId);
        } catch {}
        this.drag = null;
        stage.classList.remove("is-dragging");
      };
      stage.addEventListener("pointerup", endDrag);
      stage.addEventListener("pointercancel", endDrag);
      stage.addEventListener(
        "wheel",
        (event) => {
          if (!this.svg) return;
          event.preventDefault();
          const rect = stage.getBoundingClientRect();
          const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? stage.clientHeight : 1;
          const delta = Math.max(-240, Math.min(240, event.deltaY * unit));
          this.zoomAt(Math.exp(-delta * 0.0018), event.clientX - rect.left, event.clientY - rect.top);
        },
        { passive: false },
      );
      stage.addEventListener("dblclick", (event) => {
        if (!this.svg) return;
        event.preventDefault();
        this.fit();
      });
      stage.addEventListener("keydown", (event) => {
        if (!this.svg) return;
        const handled = ["+", "=", "-", "_", "0", "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"];
        if (handled.includes(event.key)) {
          event.preventDefault();
          event.stopPropagation();
          this.handleKey(event.key);
        } else if ((event.key === "Enter" || event.key === " ") && this.onActivate) {
          event.preventDefault();
          event.stopPropagation();
          this.onActivate(event);
        }
      });
    }

    setSvg(svg) {
      if (!svg) return;
      this.svg = svg;
      const { w, h } = prepareSvg(svg);
      this.w = w;
      this.h = h;
      this.drag = null;
      this.stage.classList.remove("is-dragging");
      this.fit();
    }

    detach() {
      if (this.svg) this.svg.style.transform = "";
      this.svg = null;
      this.drag = null;
      this.stage.classList.remove("is-dragging");
    }

    size() {
      return { sw: this.stage.clientWidth, sh: this.stage.clientHeight };
    }

    fit() {
      if (!this.svg) return;
      const { sw, sh } = this.size();
      if (sw < 2 || sh < 2) return;
      const nextFit = Math.min((sw - this.paddingX * 2) / this.w, (sh - this.paddingY * 2) / this.h);
      const fitScale = nextFit > 0 ? nextFit : 0.01;
      this.minScale = Math.min(0.05, fitScale * 0.5);
      this.maxScale = Math.max(4, fitScale * 12);
      this.scale = fitScale;
      this.tx = (sw - this.w * this.scale) / 2;
      this.ty = (sh - this.h * this.scale) / 2;
      this.mode = "fit";
      this.apply();
    }

    apply() {
      if (!this.svg) return;
      this.svg.style.transform = `translate(${this.tx}px, ${this.ty}px) scale(${this.scale})`;
      if (typeof this.onChange === "function") this.onChange(this);
    }

    clamp(value) {
      return Math.min(this.maxScale, Math.max(this.minScale, value));
    }

    zoomAt(factor, cx, cy) {
      if (!this.svg) return;
      const next = this.clamp(this.scale * factor);
      if (next === this.scale) return;
      const k = next / this.scale;
      this.tx = cx - (cx - this.tx) * k;
      this.ty = cy - (cy - this.ty) * k;
      this.scale = next;
      this.mode = "manual";
      this.apply();
    }

    zoomCentered(factor) {
      const { sw, sh } = this.size();
      this.zoomAt(factor, sw / 2, sh / 2);
    }

    actualSize() {
      if (!this.svg) return;
      const { sw, sh } = this.size();
      this.scale = this.clamp(1);
      this.tx = (sw - this.w * this.scale) / 2;
      this.ty = (sh - this.h * this.scale) / 2;
      this.mode = "manual";
      this.apply();
    }

    panBy(dx, dy) {
      if (!this.svg) return;
      this.tx += dx;
      this.ty += dy;
      this.mode = "manual";
      this.apply();
    }

    handleKey(key) {
      if (key === "+" || key === "=") this.zoomCentered(1.25);
      else if (key === "-" || key === "_") this.zoomCentered(0.8);
      else if (key === "0") this.fit();
      else if (key === "ArrowLeft") this.panBy(48, 0);
      else if (key === "ArrowRight") this.panBy(-48, 0);
      else if (key === "ArrowUp") this.panBy(0, 48);
      else if (key === "ArrowDown") this.panBy(0, -48);
    }
  }

  function cloneSvgForViewer(sourceSvg) {
    const clone = sourceSvg.cloneNode(true);
    const prefix = `pz${++cloneSeq}-`;
    const idMap = new Map();
    const nodes = [clone, ...clone.querySelectorAll("[id]")];
    for (const node of nodes) {
      const oldId = node.getAttribute("id");
      if (oldId) idMap.set(oldId, prefix + oldId);
    }
    for (const node of nodes) {
      const oldId = node.getAttribute("id");
      if (oldId) node.setAttribute("id", idMap.get(oldId));
    }
    const rewriteRefs = (value) => {
      let out = value.replace(/url\(\s*(['"]?)#([^)'"]+)\1\s*\)/g, (match, _quote, id) => (idMap.has(id) ? `url(#${idMap.get(id)})` : match));
      if (/^#[^\s]+$/.test(out)) {
        const id = out.slice(1);
        if (idMap.has(id)) out = `#${idMap.get(id)}`;
      }
      return out;
    };
    for (const node of [clone, ...clone.querySelectorAll("*")]) {
      for (const attr of Array.from(node.attributes)) {
        if (attr.name === "id") continue;
        if (attr.name === "aria-labelledby" || attr.name === "aria-describedby") {
          const mapped = attr.value.split(/\s+/).map((token) => idMap.get(token) || token).join(" ");
          if (mapped !== attr.value) node.setAttribute(attr.name, mapped);
          continue;
        }
        if (attr.value && (attr.value.includes("url(") || attr.value.trim().startsWith("#"))) {
          const mapped = rewriteRefs(attr.value);
          if (mapped !== attr.value) node.setAttribute(attr.name, mapped);
        }
      }
    }
    const orderedIds = [...idMap.keys()].sort((a, b) => b.length - a.length);
    for (const styleNode of clone.querySelectorAll("style")) {
      let css = styleNode.textContent || "";
      for (const oldId of orderedIds) css = css.split(`#${oldId}`).join(`#${idMap.get(oldId)}`);
      styleNode.textContent = css;
    }
    clone.style.transform = "";
    return clone;
  }

  function openLightbox(block) {
    if (!block || !block.svg || !lightboxEl) return;
    lightboxTrigger = block;
    if (lightboxTitle) lightboxTitle.textContent = block.displayTitle;
    if (lightboxPct) lightboxPct.textContent = "100%";
    const clone = cloneSvgForViewer(block.svg);
    lightboxStage.replaceChildren(clone);
    lightboxEl.hidden = false;
    document.body.classList.add("report-lightbox-open");
    if (!lightboxPz) {
      lightboxPz = new PanZoom(lightboxStage, {
        paddingX: 26,
        paddingY: 26,
        onChange: (pz) => {
          if (lightboxPct) lightboxPct.textContent = `${Math.round(pz.scale * 100)}%`;
        },
      });
    }
    window.requestAnimationFrame(() => {
      if (lightboxEl.hidden) return;
      lightboxPz.setSvg(clone);
      lightboxPz.fit();
      lightboxStage.focus({ preventScroll: true });
    });
  }

  function closeLightbox({ restoreFocus = true } = {}) {
    if (!lightboxEl || lightboxEl.hidden) return;
    lightboxEl.hidden = true;
    lightboxStage.replaceChildren();
    if (lightboxPz) lightboxPz.detach();
    document.body.classList.remove("report-lightbox-open");
    const trigger = lightboxTrigger;
    lightboxTrigger = null;
    if (restoreFocus && trigger) trigger.stage.focus({ preventScroll: true });
  }

  function initLightbox() {
    if (!lightboxEl) return;
    lightboxEl.addEventListener("click", (event) => {
      if (event.target === lightboxEl) closeLightbox();
    });
    $("[data-diagram-close]")?.addEventListener("click", () => closeLightbox());
    for (const btn of $$("[data-lightbox-action]")) {
      btn.addEventListener("click", () => {
        if (!lightboxPz) return;
        const act = btn.dataset.lightboxAction;
        if (act === "zoom-out") lightboxPz.zoomCentered(0.8);
        else if (act === "zoom-in") lightboxPz.zoomCentered(1.25);
        else if (act === "fit") lightboxPz.fit();
        else if (act === "actual") lightboxPz.actualSize();
      });
    }
    window.addEventListener("keydown", (event) => {
      if (lightboxEl.hidden) return;
      if (event.key === "Escape") {
        event.preventDefault();
        closeLightbox();
      }
    });
  }

  async function main() {
    try {
      await mermaid.run({ querySelector: "pre.mermaid" });
    } catch (error) {
      const box = document.createElement("p");
      box.className = "rounded-lg border border-red-400/40 bg-red-900/20 px-4 py-3 text-xs text-red-200";
      box.textContent = `Mermaid 渲染失败：${error instanceof Error ? error.message : String(error)}（需联网加载 Mermaid CDN）`;
      $(".report-col, main")?.prepend(box);
      return;
    }
    initLightbox();
    for (const frame of $$("[data-diagram-frame]")) {
      const stage = $("[data-diagram-stage]", frame);
      const svg = stage && ($("pre.mermaid svg", stage) || $("svg", stage));
      if (!stage || !svg) continue;
      const displayTitle = $(".diagram-title", frame)?.textContent.trim() || "图示";
      const pctEl = $("[data-diagram-pct]", frame);
      const block = { frame, stage, svg, displayTitle };
      const pz = new PanZoom(stage, {
        paddingX: 16,
        paddingY: 16,
        onChange: (state) => {
          if (pctEl) pctEl.textContent = `${Math.round(state.scale * 100)}%`;
        },
        onActivate: () => openLightbox(block),
      });
      block.pz = pz;
      pz.setSvg(svg);
      for (const btn of $$("[data-diagram-action]", frame)) {
        btn.addEventListener("click", () => {
          const act = btn.dataset.diagramAction;
          if (act === "zoom-out") pz.zoomCentered(0.8);
          else if (act === "zoom-in") pz.zoomCentered(1.25);
          else if (act === "fit") pz.fit();
        });
      }
      $("[data-diagram-open]", frame)?.addEventListener("click", () => openLightbox(block));
      frame.dataset.diagramReady = "true";
    }
  }

  main();
</script>
```

### 页头 / 候选卡 / Top recommendation

- **页头**：仓库名、日期、紧凑图例（实线框 = module，虚线 = seam，红箭头 = leakage，粗深框 = deep module；性能/资源徽章说明 CPU / MEM / IO / GPU / 能耗）。不写开场长段。
- **候选卡**（每个候选一个 `<article>`）：
  - Title；Badge 行（推荐强度 `Strong` 绿 / `Worth exploring` 琥珀 / `Speculative` 灰、机会类型、依赖类型 tag、性能/资源标签如有）；Files（等宽 `path:line`）。
  - Before / After 图并排约 300px 高（`diagram-viewport`）：Mermaid 流程图 / 序列图、手写 div + 内联 SVG、横截面（多层浅层 → 一个厚带）、质量图（接口高度 vs 实现高度）、调用树折叠；性能类画时序 / 热路径 / 内存条 / payload 对比。所有 Mermaid 图（含手写 `<pre class="mermaid">`）都必须套上「图示交互」的 `data-diagram-frame` 骨架与控件，走同一套通用缩放 / 平移 / 灯箱脚本。
  - Problem / Solution 各一句；Wins ≤6 短句。
  - **「用大白话说」**：固定标签，位于 problem / solution 之后、验证块之前（骨架见上）。
  - **「after 之后，请这样验」**：固定标题，两列——影响的层面 / 功能；桌面 / 浏览器各走一遍（步骤至少覆盖正常路径、一条边界、双端差异点）。
  - Performance & resources 紧凑表/bullets；ADR / 规则 callout（如适用）。
- **Top recommendation**：更大卡片：候选名、一句为什么、锚点链接到候选卡。
- **风格**：编辑式暗色，不用企业仪表盘；颜色克制；图示标签 `text-xs uppercase tracking-wider`；不写没证据的数字；技术叙述严格用 §2 词汇，「用大白话说」反过来禁用术语、用日常类比。
- 除 Tailwind CDN、Mermaid ESM CDN、以及内联的「图示交互参考实现」CSS / JS 外不引入任何外部资源或应用代码；交互脚本只服务图示缩放 / 平移 / 灯箱，不写业务逻辑。

### 交付前自检（全部通过才可展示）

1. `pnpm --dir adlo run check:docs-links` 绿（报告/README/索引链接有效）。
2. 用无头浏览器实际渲染并交互一次，确认 Mermaid 图为真 SVG、无 `Syntax error`、图示交互可用：
   ```powershell
   # 仓库根执行；--screenshot 可选，用于同时落一张暗色截图
   node adlo/scripts/check-review-html.mjs docs/architecture/reviews/<YYYY-MM-DD>-<slug>/architecture-review.html --screenshot "$env:TEMP\arch.png"
   ```
   - **静态部分**（`--dump-dom`）：打印 `mermaidTotal` / `processed` / `withSvg` / `withNodes` / `svgIds` / `duplicateIds` / `emptyNodes` / `syntaxError` / `frames` / `ready` / `lightbox`，逐块断言每块都已处理且含带 `viewBox` 的非空 `<svg>` 与节点 `<g>`；同时断言每个 Mermaid 图一个 `data-diagram-frame`（`data-diagram-ready="true"`）、画布 / 控件 / 放大按钮齐全，且灯箱及控件完整。有重复 `svg id`、缺非空节点 `<g>`、出现 `Syntax error` 或图示交互钩子缺失时退出码非 0。可用 `--browser <path>` 或 `ADL_PROBE_BROWSER` 指定浏览器。只数 `data-processed` 不够：多图在同一毫秒并发渲染会共用一个 id，导致后续 `<pre>` 为空或节点被合并进前一张 SVG（仍未报 `Syntax error`）。
   - **交互部分**（CDP 无头浏览器，打印 `interactive frames=<N> status=OK`）：逐图断言图内滚轮缩放（`preventDefault` 且比例变化）、拖拽平移、双击复位、`+` / `−` 缩放按钮、`适应` 复位、「放大」按钮打开灯箱（原图留在框内、克隆无重复 id）、「放大」按钮与「适应」按钮计算样式一致（不得有专门强调色 / 边框）；灯箱内断言滚轮缩放、拖拽平移、双击复位、`适应` 复位、`Esc` 与 ✕ 关闭，并断言头部提示与关闭按钮贴靠弹窗右上角（右对齐）；并验证画布聚焦后按 `Enter` 打开灯箱。任一项失败时输出具体条目并退出非 0。
3. 在暗色主题下对报告截图（或计算值）确认一次对比度：正文、卡片、tag / badge、琥珀或绿色提示块，以及图示工具条 / 灯箱控件均清晰可读（WCAG 对比度）。
4. 手动复核一次交互手感：打开报告，鼠标在图内滚轮缩放（不按修饰键、页面不跟着滚；移到图外滚轮正常滚页面）、拖拽平移、双击复位、点「放大」或聚焦画布按 `Enter` 进灯箱、灯箱内滚轮 / 拖拽 / 双击复位 / `Esc` 关闭；确认没有控制台报错，交互只改 `transform`、不触发整页重排或重新渲染 Mermaid。

## 7. 交付时正文

HTML 之外，正文必须先给完整对照总表（编号、候选、类型、强度、性能/资源影响（已测/假设）、权衡/代价、工作量/风险），再写推荐项与理由、报告路径（`docs/architecture/reviews/<date>-<slug>/architecture-review.html`）、自检结果；之后按 `SKILL.md` §0（共享 `root-cause-to-close` §2.2）grilling 轮次让用户选择要解决的候选（子集 / 优先级 / 暂不处理；每轮 1–3 项），把答案写进进度文件（`docs/architecture/deepening/YYYY-MM/progress-*.md`）、轮次 `README.md` 状态表与台账（`scheduled` / 保持 `open`）。不要只弹卡片、不要在用户选择前开始改代码。
