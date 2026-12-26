# 架构审查报告

> 定位：`architecture-deepening` 技能（吸收 `/improve-codebase-architecture` 方法）产出的审查报告与后续结论。这里只记录「哪里该加深、为什么」，不替代 ADR；候选被选定、否决或落地后，决策按 [docs/adr/](../../adr/) 立 ADR，状态回写到本轮 `README.md`。

## 组织方式（为什么按轮次、不按功能）

报告按**审查轮次**归档（`YYYY-MM-DD-主题`），因为一轮审查的 before/after 图与 `file:line` 证据只在生成那一刻成立，混进功能目录会让「半年前的判断」和「当前判断」分不清。跨轮次回看时按**能力域**找候选——见下方索引表。

渐进式入口：本文件 → 轮次目录的 `README.md`（候选清单与状态）→ 该轮的 `architecture-review.html`（完整报告）。

## 轮次索引

| 轮次 | 报告 | 候选 | 结论 |
| --- | --- | --- | --- |
| [2026-12-14-deepening](./2026-12-14-deepening/) | [architecture-review.html](./2026-12-14-deepening/architecture-review.html) | 8（5 Strong / 2 Worth exploring / 1 Speculative） | 8/8 已落地；见轮次 README 状态表 |
| [2026-12-17-deepening](./2026-12-17-deepening/) | [architecture-review.html](./2026-12-17-deepening/architecture-review.html) | 12（9 Strong / 3 Worth exploring） | 12/12 已落地；双轴审查 R1/R2 已收口；见轮次 README 状态表 |
| [2026-12-19-deepening](./2026-12-19-deepening/) | [architecture-review.html](./2026-12-19-deepening/architecture-review.html) | 12（9 Strong / 3 Worth exploring） | 12/12 已落地；双轴审查 R1/R2 已收口；见轮次 README 状态表 |
| [2026-12-25-deepening](./2026-12-25-deepening/) | [architecture-review.html](./2026-12-25-deepening/architecture-review.html) | 3（2 Strong / 1 Worth exploring） | 3/3 已落地（`3b54e789b` / `8db3137a7` / `6ac875d02`）；双轴审查 R1/R2 已收口；见轮次 README 状态表 |
| [2026-12-26-deepening](./2026-12-26-deepening/) | [architecture-review.html](./2026-12-26-deepening/architecture-review.html) | 3（3 Strong） | 3/3 已落地（`bec6e922e` / `aea219d4c` / `fb6af95d2`）；双轴审查 R1/R2 已收口；见轮次 README 状态表 |
| [2026-12-26-deepening-b](./2026-12-26-deepening-b/) | [architecture-review.html](./2026-12-26-deepening-b/architecture-review.html) | 3（3 Strong） | 3/3 已落地（`281eb5f06` / `2eabbd5eb` / `789833e78`）；双轴审查 R1/R2 已收口；见轮次 README 状态表 |

## 按能力域找候选

| 能力域 | 候选 | 轮次 |
| --- | --- | --- |
| 终端 · 会话生命周期 | 01 会话「活着」只留一个 owner | 2026-12-14 |
| 终端 · 输出与网格 | 02 写入/解析/改网格/上报收进一个 module | 2026-12-14 |
| 终端 · 面板与中心 | 03 共用一个 pane controller | 2026-12-14 |
| 桥接 · 四端接线 | 04 手写扇出收回 descriptor | 2026-12-14 |
| 标签宿主 | 05 宿主所有权收进一个 module | 2026-12-14 |
| 差异查看 | 06 代价分档下沉到 DiffViewer | 2026-12-14 |
| 持久化 · 工作区状态 | 07 一个 schema、一条剪枝 | 2026-12-14 |
| 代码卫生 | 08 删掉单实现 trait 与恒等映射 | 2026-12-14 |
| 插件 · 目录与列表 | 01 插件目录 / 列表 / 搜索共用一份分类与状态模型 | 2026-12-17 |
| 插件 · 拖放 | 02 插件拖放：落点判定收进纯 resolver | 2026-12-17 |
| 插件 · 沙箱与总线 | 03 插件沙箱 / 总线：按帧身份稳定监听 + 显式能力表 | 2026-12-17 |
| 浏览器 · 打开入口 | 04 浏览器打开入口：一个 store-owned `openBrowserUrl` | 2026-12-17 |
| 菜单 · 界面行为 | 05 菜单面行为：钳制 / 关闭 / 滚动宿主收进一个 module | 2026-12-17 |
| 工具链 · 门禁脚本 | 06 脚本 git-scope：一份环境 / 基线 / changed-set / added-lines | 2026-12-17 |
| 工具链 · 门禁性能 | 07 `check:changed` 按改动类别门控 | 2026-12-17 |
| 工具链 · 工作树同步 | 08 worktree 技能哈希快路径 | 2026-12-17 |
| 环境依赖 · 契约 | 09 环境依赖描述符：一张表驱动 Rust / TS / 诊断 / mock | 2026-12-17 |
| harness · 进程托管 | 10 harness 进程托管与脱敏：webapp-host 收回 adl-hosted | 2026-12-17 |
| harness · 浏览器 mock | 11 harness mock 规则对齐 ADR-0042 | 2026-12-17 |
| 默认浏览器 · 设置与桥接 | 12 默认浏览器状态与轮询：移出 UI 线程 + 隐藏暂停 + 单一 unsupported 语义 | 2026-12-17 |
| 终端 · 输出节奏 | 01 写节奏器：把在途解析字节计入预算 | 2026-12-19 |
| 终端 · 宿主可见性与渲染器 | 02 宿主可见性与渲染器归属收进池条目 | 2026-12-19 |
| 浏览器 · WebView 生命周期 | 03 屏外隐藏收进带归属守卫的 helper | 2026-12-19 |
| 浏览器 · 标签与站点元数据 | 04 标签 URL 身份键一处（端口 / hash 漂移） | 2026-12-19 |
| 后端 · 浏览器命令并发 | 05 浏览器命令按 tab 串行，站点元数据移出标签 FIFO | 2026-12-19 |
| 浏览器 · 站点元数据缓存 | 06 桌面内存/磁盘与前端镜像共用有界策略 | 2026-12-19 |
| 存储 · 设置桥接 | 07 存储状态 DTO 与策略壳 / 服务端共用一份 | 2026-12-19 |
| 工具链 · CDP 探针 | 08 CDP 客户端收一份（ui-probe 超时 + cdp-eval 复用协议） | 2026-12-19 |
| 工具链 · 门禁 changed-set | 09 测试计划与 tests 缓存共用 changed-set（含 CSS 锁路径修复） | 2026-12-19 |
| 后端 · 阻塞卸载 | 10 blocking offload 统一 + 补齐 UI 线程同步命令 | 2026-12-19 |
| 前端 · 轮询生命周期 | 11 可见性轮询 primitive，修剪贴板隐藏挂载泄漏 | 2026-12-19 |
| 浏览器 · WebView effect | 12 生命周期 effect 按 primitive 依赖 | 2026-12-19 |
| 后端 · WebView2 启动参数 | 01 WebView2 启动参数收成一个真源（补回 `--allow-file-access-from-files`） | 2026-12-25 |
| 工具链 · 门禁 `--base` | 02 剩余 3 个门禁脚本的 `--base` 解析收进 shared `parseBaseArg` | 2026-12-25 |
| 工具链 · dev 实例探针 | 03 dev-status 实例探针收一份：一次 netstat 表 + 精确端口匹配 | 2026-12-25 |
| 浏览器 · 事件与元数据 | 01 浏览器事件去重按 tab 收成一个 module（跨标签吞事件 / 无界 favicon 缓存） | 2026-12-26 |
| 插件 · 内容脚本注入 | 02 插件自动注入先过标签激活闸，只向内核询问已激活插件脚本 | 2026-12-26 |
| 工作区与检索 · 搜索 | 03 工作区搜索收成单趟遍历：`.gitignore` 边遍历边收集 + 惰性扫描 + 跳过冗余 stat | 2026-12-26 |
| 环境依赖 · 状态轮询 | 01 `/env/status` 活动任务轮询复用依赖快照，不再每次全量探测（B-29） | 2026-12-26 晚 |
| 环境依赖 · 安装归档 | 02 安装归档流式写盘 + 校验，去掉无上限 `Vec<u8>` 与 async 线程同步写（B-31） | 2026-12-26 晚 |
| 工作区与检索 · Git 可视化 | 03 `first_commit_year` 取根提交年 + 统一 git 封装 + 浏览器预览补路由（B-43） | 2026-12-26 晚 |

## 使用说明

- **生成新报告与审查循环按 [architecture-deepening](../../../.agents/skills/architecture-deepening/SKILL.md)**：候选来自 [deepening/BACKLOG.md](../deepening/BACKLOG.md)（台账优先 + 冷区轮转 + 冷却），不是现场从 git 热点发明；HTML 报告规范（暗主题、每候选「用大白话说」与「after 之后，请这样验」、存放与索引、交付前自检）见 [scan-and-html.md](../../../.agents/skills/architecture-deepening/references/scan-and-html.md)；双轴审查循环（两轴并行、候选→提交映射、修复锁、复审退出条件）见 [dual-axis-review.md](../../../.agents/skills/architecture-deepening/references/dual-axis-review.md)；其独立进度索引在 [deepening/README.md](../deepening/README.md)。
- 报告是自包含的暗主题 HTML，Tailwind 与 Mermaid 走 CDN：直接双击打开即可，但 before/after 图需要联网渲染。
- 图示交互模板约定：「放大」按钮与「适应」等工具栏按钮同款（不得专属强调色 / 边框）；灯箱头部标题容器 `flex: 1; min-width: 0`，提示与关闭按钮贴靠弹窗顶部最右侧；`adlo/scripts/check-review-html.mjs` 已断言这两项。
- 报告里的 `file:line` 以当轮记录的提交为准；代码移动后按模块名检索，不要追行号。
- 选定候选后进入 grilling：约束、依赖、seam 位置、哪些测试能活下来；结论按需落到 ADR 与 `GLOSSARY.md`。

## 相关文档

- 技能与规范：[architecture-deepening](../../../.agents/skills/architecture-deepening/SKILL.md)（报告规范：[scan-and-html.md](../../../.agents/skills/architecture-deepening/references/scan-and-html.md)；审查循环：[dual-axis-review.md](../../../.agents/skills/architecture-deepening/references/dual-axis-review.md)）
- 设计词汇：第三方技能 `codebase-design` / `improve-codebase-architecture`（已安装环境按 `.agents/skills/` 读取；安装清单见 [SKILLS.md](../../../SKILLS.md)）
- 术语表：[GLOSSARY.md](../../../GLOSSARY.md)
- 决策记录：[docs/adr/](../../adr/README.md)
- 架构总览：[docs/architecture/](../README.md)
