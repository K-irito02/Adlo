# 扫描与 HTML 报告指南（Phase 1–2）

> 配合 `SKILL.md` 使用；方法基线来自 `improve-codebase-architecture` 与 `codebase-design`（`SKILL.md`、`DEEPENING.md`、`DESIGN-IT-TWICE.md`），并加入本仓的性能 / 资源维度与权衡要求。

## 1. 扫描前

- 先读 `GLOSSARY.md`、`docs/adr/README.md`（按域定位 ADR）、`docs/agents/domain.md`，以及相关 `.agents/rules/`（`dev-rules`、`phase-boundary`、`hint-color-usage`、`rust-patterns` 等）与 `docs/knowledge-base/` 对应域。
- 用 `codegraph-knowledge-graph` 查符号、调用链与变更影响面；字面量（i18n key、文案、CSS 类名、配置键、命令键值）用 `grep`；单文件细节直接 `read`。
- 范围（YAGNI）：用户点名方向优先；否则 `git log --oneline` 往回走一段，找反复改动的热点文件 / 区域，热点把注意力先拉过去；热点分散再扩网。只审高杠杆、近期变动的区域，不求全量理论重构。
- 可派一个 fresh context 子代理走查代码库，自行走查也可以；子代理返回证据（文件:行、调用路径、测量方法），主代理核对后再成卡。

## 2. 词汇纪律（codebase-design）

设计与报告中**只用**：**module**、**interface**、**implementation**、**depth**、**deep / shallow**、**seam**、**adapter**、**leverage**、**locality**。

- 不用 *component / service / unit* 代替 module；不用 *API / signature* 代替 interface（interface 包含调用者必须知道的一切：类型、不变量、顺序、错误模式、配置、性能特征）；不用 *boundary / layer / wrapper* 代替 seam/module。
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

## 5. 候选字段（进度文件与报告共用）

每个候选 **D1…Dn** 必须写全（缺项不进报告）：

- **标题**：短、直接命名加深（如 “Collapse the X pipeline” / “Move Y off the UI thread”）。
- **类型**：depth / seam / locality / performance / resource / tradeoff。
- **推荐强度**：`Strong` / `Worth exploring` / `Speculative`。
- **依赖类别**（架构类必填）：`in-process` / `local-substitutable` / `ports & adapters` / `mock`。
- **文件 / 模块**：具体路径与 module 名（monospace）。
- **Problem**：一句话，问题是什么、为何造成摩擦。
- **Solution**：一句话，改什么（不在这里展开实现细节）。
- **Wins**：bullets，每条 ≤6 词，优先 `codebase-design` 词汇（如 `leverage: one interface, N call sites`、`locality: fixes concentrate`、`delete 4 shallow wrappers`）或具体指标。
- **Before / After 图意**：选一种图示与两栏对比（见 §6）。
- **Performance & resources**：影响维度、基线/测量方法（命令或 harness）、预期收益/代价（已测 or 假设）、权衡（哪些会变差、约束、放弃的方案）。
- **测试接缝与验证计划**：公共接缝、抓什么/漏什么、期望值真源、删除性推演思路。
- **ADR 冲突**（如有）：引用 ADR 编号 + 一句为何值得重开。

## 6. HTML 报告规范

**产物位置：** 单个自包含 HTML 写到 OS 临时目录（`$env:TEMP` / `%TEMP%`，否则 `$TMPDIR` / `/tmp`），文件名 `<tmpdir>/architecture-deepening-<timestamp>.html`；**不写进仓库**。生成后打开（Windows `start <path>`、macOS `open <path>`、Linux `xdg-open <path>`）并告知绝对路径。

**骨架：** Tailwind CDN + Mermaid ESM CDN；其余静态，无应用代码、无自定义交互脚本。

```html
<!doctype html>
<html lang="zh-CN">
  <head>
    <meta charset="utf-8" />
    <title>Architecture deepening for {{repo}}</title>
    <script src="https://cdn.tailwindcss.com"></script>
    <script type="module">
      import mermaid from "https://cdn.jsdelivr.net/npm/mermaid@11/dist/mermaid.esm.min.mjs";
      mermaid.initialize({ startOnLoad: true, theme: "neutral", securityLevel: "loose" });
    </script>
    <style>
      .seam { stroke-dasharray: 4 4; }
      .leak { stroke: #dc2626; }
      .deep { background: linear-gradient(135deg, #0f172a, #1e293b); }
    </style>
  </head>
  <body class="bg-stone-50 text-slate-900 font-sans">
    <main class="max-w-5xl mx-auto px-6 py-12 space-y-12">
      <header>…repo / 日期 / 图例…</header>
      <section id="candidates" class="space-y-10">…</section>
      <section id="top-recommendation">…</section>
    </main>
  </body>
</html>
```

**页头：** 仓库名、日期、紧凑图例：实线框 = module，虚线 = seam，红箭头 = leakage，粗深框 = deep module；性能/资源徽章说明（CPU / MEM / IO / GPU / 能耗）。不写开场长段，直接进候选。

**候选卡（每个候选一个 `<article>`）：**

- **Title**：短、命名加深。
- **Badge 行**：推荐强度（`Strong` 绿 / `Worth exploring` 琥珀 / `Speculative` 灰）、机会类型、依赖类别（架构类）、性能/资源标签（如有）。
- **Files**：等宽小字列文件 / module。
- **Before / After 图**：视觉中心，两栏并排；Mermaid 流程图 / 序列图（依赖、调用流、往返次数）、手写 div + 内联 SVG（层级折叠、深模块、泄漏）、横截面（多层浅层 → 一个厚带）、质量图（接口高度 vs 实现高度）、调用树折叠；性能类可画时序/热路径/内存条/payload 对比。图高约 320px，不靠长段落解释图。
- **Problem / Solution**：各一句话。
- **Wins**：bullets，≤6 词/条，词汇纪律见 §2。
- **Performance & resources**：使用紧凑小表或 bullets：影响维度、基线+测量方法、预期收益/代价、权衡与代价；无影响也要如实写「无直接性能/资源影响」。
- **ADR callout**（如有）：琥珀底一行。
- 可选：测试接缝 / 验证计划一行。

**Top recommendation：** 一张更大卡片：候选名、一句为什么、锚点链接到候选卡。

**风格：** 编辑式而非企业仪表盘；留白充足；标题可衬线（`font-serif` + stone/slate）；颜色克制（一个主强调色 + 红色泄漏 + 琥珀警告）；示意图标签用 `text-xs uppercase tracking-wider`；不复述废话，不写没证据的数字；如果图需要段落才能懂，重画图。域概念用 `GLOSSARY.md` 词汇，架构名词严格用 §2 词汇。

## 7. 交付时正文

HTML 之外，正文必须先给完整对照总表（编号、候选、类型、强度、性能/资源影响（已测/假设）、权衡/代价、工作量/风险），再写推荐项与理由、报告绝对路径；之后按 `root-cause-to-close` §2.2 grilling 轮次让用户选择要解决的候选（全选 / 子集 / 优先级 / 暂不处理），把答案写进进度文件。不要只弹卡片、不要在用户选择前开始改代码。
