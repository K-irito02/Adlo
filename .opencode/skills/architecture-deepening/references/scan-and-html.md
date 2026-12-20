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

### 骨架

```html
<!doctype html>
<html lang="zh-CN">
  <head>
    <meta charset="utf-8" />
    <title>Architecture deepening for {{repo}}</title>
    <script src="https://cdn.tailwindcss.com"></script>
    <script type="module">
      import mermaid from "https://cdn.jsdelivr.net/npm/mermaid@11/dist/mermaid.esm.min.mjs";
      mermaid.initialize({
        startOnLoad: true,
        theme: "dark",
        securityLevel: "loose",
        deterministicIds: true,
        deterministicIDSeed: "adlo-arch-review",
        themeVariables: {
          background: "#0a0f1a",
          primaryColor: "#1e293b",
          primaryTextColor: "#e2e8f0",
          lineColor: "#64748b",
        },
      });
    </script>
    <style>
      .seam { stroke-dasharray: 4 4; }
      .leak { stroke: #f87171; }
      .deep { background: linear-gradient(135deg, #0f172a, #1e293b); }
    </style>
  </head>
  <body class="bg-[#070b14] text-slate-200 font-sans antialiased">
    <main class="max-w-6xl mx-auto px-6 py-12 space-y-10">
      <header>…repo / 日期 / 图例…</header>
      <section id="candidates" class="space-y-10">
        <article id="c1" class="rounded-xl border border-slate-800 bg-[#0c1220] p-6 space-y-5">
          <!-- header / 图示 / files / problem / solution / wins -->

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
  </body>
</html>
```

### 页头 / 候选卡 / Top recommendation

- **页头**：仓库名、日期、紧凑图例（实线框 = module，虚线 = seam，红箭头 = leakage，粗深框 = deep module；性能/资源徽章说明 CPU / MEM / IO / GPU / 能耗）。不写开场长段。
- **候选卡**（每个候选一个 `<article>`）：
  - Title；Badge 行（推荐强度 `Strong` 绿 / `Worth exploring` 琥珀 / `Speculative` 灰、机会类型、依赖类型 tag、性能/资源标签如有）；Files（等宽 `path:line`）。
  - Before / After 图并排约 320px 高：Mermaid 流程图 / 序列图、手写 div + 内联 SVG、横截面（多层浅层 → 一个厚带）、质量图（接口高度 vs 实现高度）、调用树折叠；性能类画时序 / 热路径 / 内存条 / payload 对比。
  - Problem / Solution 各一句；Wins ≤6 短句。
  - **「用大白话说」**：固定标签，位于 problem / solution 之后、验证块之前（骨架见上）。
  - **「after 之后，请这样验」**：固定标题，两列——影响的层面 / 功能；桌面 / 浏览器各走一遍（步骤至少覆盖正常路径、一条边界、双端差异点）。
  - Performance & resources 紧凑表/bullets；ADR / 规则 callout（如适用）。
- **Top recommendation**：更大卡片：候选名、一句为什么、锚点链接到候选卡。
- **风格**：编辑式暗色，不用企业仪表盘；颜色克制；图示标签 `text-xs uppercase tracking-wider`；不写没证据的数字；技术叙述严格用 §2 词汇，「用大白话说」反过来禁用术语、用日常类比。
- 除 Tailwind CDN 与 Mermaid ESM 外保持静态：无应用代码、无自定义交互脚本。

### 交付前自检（全部通过才可展示）

1. `pnpm --dir adlo run check:docs-links` 绿（报告/README/索引链接有效）。
2. 用无头浏览器实际渲染一次，确认 Mermaid 图为真 SVG、无 `Syntax error`：
   ```powershell
   # 仓库根执行；--screenshot 可选，用于同时落一张暗色截图
   node adlo/scripts/check-review-html.mjs docs/architecture/reviews/<YYYY-MM-DD>-<slug>/architecture-review.html --screenshot "$env:TEMP\arch.png"
   ```
   脚本用无头 Edge/Chrome（`--dump-dom`）打印 `mermaidTotal` / `processed` / `withSvg` / `withNodes` / `svgIds` / `duplicateIds` / `emptyNodes` / `syntaxError`，并逐块断言每块都已处理且含带 `viewBox` 的非空 `<svg>` 与节点 `<g>`；有重复 `svg id`、某块缺少非空节点 `<g>` 或出现 `Syntax error` 时退出码非 0。可用 `--browser <path>` 或 `ADL_PROBE_BROWSER` 指定浏览器。只数 `data-processed` 不够：多图在同一毫秒并发渲染会共用一个 id，导致后续 `<pre>` 为空或节点被合并进前一张 SVG（仍未报 `Syntax error`）。
3. 在暗色主题下对报告截图（或计算值）确认一次对比度：正文、卡片、tag / badge、琥珀或绿色提示块均清晰可读（WCAG 对比度）。

## 7. 交付时正文

HTML 之外，正文必须先给完整对照总表（编号、候选、类型、强度、性能/资源影响（已测/假设）、权衡/代价、工作量/风险），再写推荐项与理由、报告路径（`docs/architecture/reviews/<date>-<slug>/architecture-review.html`）、自检结果；之后按 `SKILL.md` §0（共享 `root-cause-to-close` §2.2）grilling 轮次让用户选择要解决的候选（子集 / 优先级 / 暂不处理；每轮 1–3 项），把答案写进进度文件（`docs/architecture/deepening/YYYY-MM/progress-*.md`）、轮次 `README.md` 状态表与台账（`scheduled` / 保持 `open`）。不要只弹卡片、不要在用户选择前开始改代码。
