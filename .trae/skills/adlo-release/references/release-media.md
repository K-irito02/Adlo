# 发布说明与媒体物料：演示视频需求预判与经批准制作

本文定义「生成 / 整理发布说明」后演示视频需求预判的统一判据、触发时机与交接流程。目标：**预判只做内部建议；更新说明图与演示视频都必须先获得用户明确批准后才制作**，发布完成不自动开工。

## 1. 触发时机（预判自动；制作须用户批准）

| 时机 | 何时触发 | 做什么 | 不做什么 |
| --- | --- | --- | --- |
| **草稿预判** | 发版第 5 步发布说明草稿经用户确认后（或用户只要求「整理发布说明」且草稿确认后） | 按 §3 对中文草稿逐条做演示视频需求预判，输出版本级结论 + 推荐候选摘要；结果写进发版记录 / release commit 正文，或仓库已忽略的 `.release/media-preview.md` | 不写进 `notes` 正文、不改变草稿确认门、不创建 `MediaWorkspace` 版本目录或任何媒体文件、不启动 dev 实例或采集、不渲染 |
| **正式发布后提示** | 正式发版第 13 步：`release:verify` 两行 `OK`、清单已并回本地 `main` | 在普通助手消息正文报告发布完成，询问用户是否需要制作更新说明图 / 演示视频（可附内部预判摘要或推荐）；等待用户明确答复 | **不自动制作**：不创建 `MediaWorkspace/projects/adlo/release-notes/vX.Y.Z/`、不写 README / 候选表 / 源文件、不渲染说明图、不建 `videos/`、不采集不提交 |
| **用户批准后执行** | 用户明确批准制作更新说明图 / 演示视频（可只批一项，或用户事后点名「生成更新说明图 / 发版物料」） | 仅执行获批部分：说明图按 §4.2；演示视频按 §4.3 先产出候选表并交用户拍板具体条目 | 不替用户决定演示视频具体清单；只批准说明图时不做视频，只批准视频时不做说明图；未批准不制作 |

## 2. 文案真源与发布日期（先核对再动手）

1. **文案真源**：该版 `release/latest.json` 的 `notes` 中文段，但**必须核对文件里的 `version` 字段等于目标 `X.Y.Z`**。正确取法：
   - 本地已并回清单提交后：`git show main:release/latest.json`（或工作区 `release/latest.json`）；
   - 线上核对：Gitee `raw/main/release/latest.json`（客户端更新源）。
   - **严禁**用 `git show vX.Y.Z:release/latest.json` 当文案真源：tag 钉在 `chore(release): vX.Y.Z` 版本号提交上，`release/latest.json` 是在 publish 之后的 manifest commit 才更新的，**tag 上的 `latest.json` 装的是上一版 notes**。这是真实踩过的坑。
2. **快照文件**：从 `notes` 中文段解析出 `summary` 与 `items[{id, group, text}]`（`id` 为 `n01`、`n02`…；`group` 为 `new` / `fix` / `improve`；`text` 去掉 `- ` 前缀但保留原文一字不差），存为媒体仓版本目录下的 `notes-zh.json`。HTML 条目与摘要必须与其逐字一致（忽略标签与空白差异）。
3. **发布日期**：取正式 tag 提交时间的本地日期（Asia/Shanghai，`YYYY-MM-DD`）。
4. 若正式 tag 或线上清单还没就绪，说明尚未发布：只做 §1 的草稿预判，不提前写正式物料目录。

## 3. 演示视频需求自动判据（逐条 + 版本级）

### 3.1 四个评估维度

逐条问四个问题，再定推荐度（`高 / 中高 / 中 / 低 / 不建议`）与「能否实机演示」：

1. **画面可感知性**：变化结果是否肉眼可见（位置、顺序、开关态、进度数值、页面渲染内容、面板状态）？纯内部架构调整、日志/缓存策略、后台性能微优化若没有可见锚点，倾向「低 / 不建议」。
2. **动作 → 结果闭环**：能否用一个短操作序列演示「做什么 → 立刻看到什么」，让观众不用读源码就明白价值？如果核心价值只是证明「坏事不再发生」（不抖动、不消失、不误拦、不卡死），画面中缺少可对比的正向事件，降一档（通常「中低 / 低 / 不建议」）。
3. **采集可复现与可信性**（必须诚实标注限制）：
   - **系统鼠标指针形状不在 CDP 截图里**：光标形状 / I-beam 类条目默认标「不建议」（后期叠加假光标不能证明系统指针行为，除非使用外录且明确标注）；
   - 需要「首次准备环境 / 首次安装」状态的（如首次 Git/Node 依赖下载），先确认能在 slot-2 隔离数据根内安全复位且不触碰用户数据；构造代价大或受外网下载时长波动影响时降档并写明前提；
   - 依赖第三方应用（如特定 TUI 程序）或 IME 组字的，标明前置依赖与复现难度；
   - 内部性能/延迟类优化若画面差异只是毫秒级，标「中低 / 低」。
4. **30 秒单主题可讲性**：一条视频只讲一个主题，从第一帧到最后一帧 ≤ 30.0 秒（含片头片尾），片尾静止 ≥ 0.5s。内容超 30s 时必须能自然拆成独立的 `demo-<slug>-01.mp4`、`-02.mp4`（各自也是完整主题），或精简操作步骤；拆不开又讲不清 → 降档。

### 3.2 档位参考映射

| 推荐度 | 典型特征 | 例子（仅示意判据） |
| --- | --- | --- |
| **高** | 新功能/设置入口变化、开关态或页面内容前后对比一眼可见，slot-2 内可安全复现，12–25s 讲完 | 「某开关默认关闭、可手动开启并记住」「本地 HTML 能加载同目录脚本与数据」 |
| **中高 / 中** | 能实拍且有动作闭环，但依赖特定载体（新建文件排序、外部 TUI、IME），或含部分「缺失现象」成分，或只是细节特写 | 「新建项插入默认顺序位置」「面板切换保持已加载展开态」 |
| **低 / 不建议** | 系统鼠标指针形状（CDP 不含）、纯后台策略、时序型「偶发不再发生」、30s 内无法可信呈现或构造风险高 | 「光标形状切换」「日志总量上限自动清理」「偶发闪烁光标不再消失」 |

### 3.3 版本级结论规则（回答「这版需不需要演示视频」）

- **建议做**：存在 ≥ 1 条「高」推荐 → 推荐清单默认 = 全部「高」条目，「中」条目列为机动可选。
- **可选做**：无「高」、但有 ≥ 1 条「中高/中」且画面闭环清楚 → 给出首选 1–2 条与理由，明确标注「可选」。
- **建议不做**：全部为「低 / 不建议」→ 只出说明图；若某条与已做/计划中的视频强相关（如同主题系列片），可提出「并入既有视频」的替代建议供用户选择（参考 v0.1.10 做法）。

**注意**：「建议不做」也必须在版本 README 保留覆盖 100% 条目的候选表（每行写清不推荐理由），方便用户改主意，不得留空表或省略条目。

## 4. 媒体仓落点与双产线交接

媒体仓独立位于 `E:\AI-DIGITAL-LIFE\MediaWorkspace`（与产品仓是两个 Git 仓；规则见其 `AGENTS.md`）。若该目录不存在（例如换了机器），在普通消息里如实报告并交付候选表文本，不要假装已生成图片。

### 4.1 目录与规范真源

- 规范唯一真源：`E:\AI-DIGITAL-LIFE\MediaWorkspace\docs\media\release-notes-guide.md`（先完整阅读）。
- **开工前冲突检查**：若目标版本目录 `MediaWorkspace/projects/adlo/release-notes/vX.Y.Z/` 已存在，先询问用户是否已有其他 Agent 在制作，**不要覆盖**；确认无冲突后再创建/写入。
- 版本目录：`MediaWorkspace/projects/adlo/release-notes/vX.Y.Z/`（目录名 = tag 名），包含：
  - `notes-zh.json`（文案快照）
  - `README.md`（摘要、全量条目表、全量演示候选表 + Agent 推荐与版本级结论、产物清单；表头格式严格按现有版本，以通过 `scripts/release-notes-check.mjs` 正则校验）
  - `design-spec.md`（简报 / 决策记录 / 视觉方向 / 诚实清单）
  - `src/notes.html` + `src/notes-34.html`（单张双比例；条目多放不下时才用 `notes-01.html` / `notes-01-34.html`、`notes-02.html` / `notes-02-34.html`…，不混用两种命名）+ `src/app-icon.png`（可从上一版复制）
  - 图片渲染产物 `out/*.png` 已 gitignore，不入库。

### 4.2 说明图产线（须用户批准后执行）

1. 视觉方向默认沿用系列已确认的 **A 纸白网格 · 发行公报**（纸白 `#f1ede4`、墨黑 `#111214`、强调蓝 `#2b57ff`）——系列方向已由用户拍板，**不要每版重新问已定的视觉方向**；用户明确要求换风格时才另起 styleframe 确认。
2. 分组：按 `✨ 新功能 / 🐛 修复 / 🔧 优化` 顺序，**条数为 0 的分组直接不渲染标题与列表**（门禁会查空分组），计数徽标同理只显示非空分组；所有条目带唯一 `data-note-id`，整套图合起来不重不漏；`<p class="summary">` 与 `notes-zh.json` 的 `summary` 逐字一致。
3. 下载入口：用真实 `<a href="...">` 分别指向 `https://github.com/K-irito02/Adlo/releases` 与 `https://gitee.com/K_irito/Adlo/releases`。
4. 说明图必须纯静态（HTML+CSS，无网络资源）；如加真实截图只能用 slot-2 dev 实拍且登记诚实清单，**不得手搓 UI 冒充产品**。
5. 渲染与门禁（在 MediaWorkspace 根目录执行）：
   ```powershell
   pwsh -File skills/poster-render/render.ps1 -Project projects/adlo/release-notes/vX.Y.Z
   node skills/poster-render/check-layout.mjs projects/adlo/release-notes/vX.Y.Z
   node scripts/check-media.mjs --banding
   ```
   渲染后用看图工具逐张检查两张 PNG（无截断、重叠、小字糊团；3:4 是独立重排而非 16:9 缩放；版面填充均衡）。完成后更新 `projects/adlo/release-notes/README.md` 版本对照表，并在 MediaWorkspace 提交源文件（遵守其 pre-commit 门禁；提交信息用 `git commit -F <文件>` 或英文避免编码问题）。是否 git push 由用户决定，不自动推送。

### 4.3 演示视频产线（须用户批准后执行，先拍板后制作）

1. 仅在用户明确批准制作演示视频后开始：把「本版是否需要演示视频」的版本级结论、全量候选表摘要和 **Agent 推荐清单（列编号与理由）** 放在**普通助手消息正文**展示，并问用户要做哪几条（或都不做 / 并入其它版本）。不要只放在工具提问卡片里而正文不写结论。
2. **用户批准具体条目之前**：不创建 `videos/`、不写 Remotion 工程、不启动采集。
3. 用户批准后：调用技能 `video-shotcraft`（共同创作模式；先读 `MediaWorkspace/docs/skill-overlays/` 的局部补充与 `docs/media/storyboard-checks.md`、`capture-gotchas.md`、`annotation-alignment.md`），按 `release-notes-guide.md` §5 执行，成片登记进 `videos/README.md` 与系列对照表。
4. **声音与字幕硬性要求（用户 2026-12-25 确认）**：发布说明演示视频（自 v0.1.11 起）必须带 **中文口播 + 中英双语字幕**——中文口播默认云希 `zh-CN-YunxiNeural`（用 toolkit `tts-node.mjs` 生成，参数参考已有功能分区片），中文字幕与口播文案逐字一致、英文副行同语义，底部不透明字幕带承载、单行不超容量，旁白后片尾静止 ≥0.5s，单条 `ffprobe` 容器时长仍严格 ≤30.0s；时间轴须按实测 TTS 时长排，不能拿旧文案直接压帧。另注意：**中英双语字幕是 MediaWorkspace 全类型视频的统一要求**（功能分区片、宣传片等所有新制或重制视频都要有，不止发布说明演示片；已交付历史片按门禁 `LEGACY_*` 豁免，重制须补齐）。

### 4.4 实例隔离红线（不破坏正在使用的 Adlo）

- 需要真实界面采集时，**只用 slot-2 工作树的 dev 实例**（标识 `com.adlo.app.slot-2`，数据根在 `<slot-2>/adlo/.adl-instance/`），后台离屏启动：
  ```powershell
  python E:\AI-DIGITAL-LIFE\MediaWorkspace\tools\dev-window.py run --worktree E:/AI-DIGITAL-LIFE/SourceWorkspace-worktrees/slot-2 --cdp-port 9335 --log E:\AI-DIGITAL-LIFE\MediaWorkspace\out\dev.log
  ```
- **绝不**杀、改、附着或重启安装版 `D:\Adlo\adlo.exe`（`com.adlo.app`），也不操作主工作树或别的 slot 实例；注意不要在用户正在跑的发版/开发进程上抢端口。
- 破坏性操作只在演练工作区（`E:\AI-DIGITAL-LIFE\Git-Test-Repository-worktrees\feature-no-upstream*`）或隔离演练目录内进行；环境依赖下载状态复位只限 slot-2 隔离数据根。
- 采集完成后只结束本轮启动的 slot-2 `target/debug/adlo.exe` 进程树，并确认安装版 `D:\Adlo\adlo.exe` 仍在正常运行。
