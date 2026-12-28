# 收集更新内容并写发布说明

发版第 5 步用本文。目标是：**自动收集上次发布以来已完成/已解决的事**，整理成一份让用户一眼看懂、并亲自确认的更新内容。所有命令在**仓库根**执行；`gh` 已登录（`gh auth status`）。版本号 `X.Y.Z` 的选择与用户确认见 [versioning.md](./versioning.md)。

> 快捷采集：先跑 `pnpm --dir adlo run release:notes:collect -- --tag <上一个正式 tag>`。脚本把区间提交、GitHub issue/PR 查询结果（含空结果或失败）、区间内 progress 摘要与事项状态、改动路径及旧版存在性写成 UTF-8 临时报告（默认 `%TEMP%/release-notes-collect-<tag>.md`，路径见 stdout）。完成时间早于或等于上一 tag 提交（`closedAt`/`mergedAt` <= tag 提交时间）的 issue/PR 会单列为「已排除（属于上一正式版）」，不计入本版候选。报告是内部候选素材与溯源底稿，不是用户文案；来源缺口写进 release commit 正文或发版记录，不写进发布说明。

## 1. 确定比较区间

```powershell
# 上一个 release tag（没有 tag 时命令会报错，走「首版」分支）
git describe --tags --abbrev=0            # → v0.1.0
git log -1 --format=%cI v0.1.0            # → 2026-11-30T12:34:56+08:00，取前 10 位得日期

# 比较：tag..HEAD 之间的提交；写文件再 read，管道 + Select-Object 会把 CJK 正文弄成乱码
git log v0.1.0..HEAD --pretty=format:"%h %s" > $env:TEMP\release-range.log
```

`release-range.log` 只有 `%h %s`（主题行）；需要正文或改动范围时对单个 sha 跑
`git show --stat <sha>`，别整段 dump（会被截断）。

- 提交区间 `<tag>..HEAD`；issue / PR 的查询起点用 **tag 日期往前一天**（`2026-11-29`），避免时区或发版当天边界漏项。
- 比较基准是上一个**正式发布** tag 的安装版；同版本本地测试构建（如 `v0.1.7-pre-*` 或本地 `release:build:local` 产物）不是参考基准，其专属行为见 §3。
- 仓库**没有任何 tag**（首版）：日期取首个提交 `git log --reverse --format=%cI | Select-Object -First 1`，草稿里注明「首个版本」，不要写「相比上版」。

## 2. 采集三条来源

把 `SINCE` 设为上一步得到的 `YYYY-MM-DD`（tag 日期往前一天）。

```powershell
$SINCE = "2026-11-29"

# ① 关闭的 issue（GitHub 是唯一 issue tracker）
#    gh search issues 在本机会直接报 Invalid search query，用 gh issue list 的 --search。
#    -label:ci-failure 排除 CI 自动失败单（ci.yml 给它们打了这个标签，否则 100% 是噪音）
gh issue list --repo K-irito02/Adlo --state closed `
  --search "closed:>=$SINCE -label:ci-failure" `
  --limit 100 --json number,title,closedAt,url

# ② 合并的 PR
gh pr list --repo K-irito02/Adlo --state merged --base main `
  --search "merged:>=$SINCE" --limit 100 --json number,title,mergedAt,url

# ③ 区间提交（补没有 issue/PR 的小改动）
git log v0.1.0..HEAD --pretty=format:"%h %s" > $env:TEMP\release-range.log

# ④ 事项摘要（最好用的一手素材：已是用户语言，含根因与修复范围）
#    docs/root-cause-to-close/YYYY-MM/README.md 与 docs/architecture/deepening/YYYY-MM/README.md 的摘要列 + 本期 progress 的「根因 / 修复」段
#    采集报告的进度摘要只收录 `<tag>..HEAD` 实际改动过的进度文件（首版除外），上一版已发布的事项不会混入
```

- 四条都跑；`gh` 无权限/无结果时不要编造，只用能查到的来源归纳；来源缺口写进 release commit 正文或发版记录，**不写进用户可见的发布说明草稿**（发布公告不写查询过程说明）。
- `gh issue list --search` 与 `gh pr list --search` 的日期谓词要写在引号内；`gh search issues`（参考命令的旧写法）在本机会报 `Invalid search query`，别再照抄。
- 区间提交的日志写进文件再 `read`：管道给 `Select-Object` 会把中文正文变成乱码（U+FFFD），且长 dump 会被截断。
- Gitee 是镜像，不单独采集；客户端只读 GitHub 文案。

## 3. 筛选与合并

保留与丢弃的判断标准（按用户可感知程度取舍）：

| 处理 | 内容 |
| --- | --- |
| 保留 | 新功能、Bug 修复、性能/体验优化、明显的界面或交互变化、重要依赖升级 |
| 合并 | 同一主题的多条 issue / PR / 提交合成一条，不要逐条罗列 |
| 丢弃 | `Merge ...`、纯 `chore`/`release`/版本号 bump、格式与注释微调、仅内部重构且不改变行为 |
| 改写 | 把 commit 的技术措辞翻译成用户语言（「修了 xxx 竞态」→「修复偶发的 xxx 异常」） |

### 措辞边界（用户可见 vs 内部兜底）

只写设置页或界面上真实存在、用户能触发的选项与行为。实现内部的兜底（例如默认浏览器接管后 `open_external_smart` 改开其它已安装浏览器）不要写成用户可配置的「外部浏览器打开」选项；这类产出归入「优化」或省略。涉及时先对照设置页实际文案（`docs/operations/ui-manual/rightpanel/tools/settings.md`、`BrowserDefaultSettings.tsx`），不要把内部实现名称当成界面选项。

### 条目归属判据（写任何条目前必过）

每条 bullet 都必须是**相对上一个正式发布 tag 的用户可见变化**；参考对象是上一个正式版安装包，不是进度文件里的记录，也不是本轮本地构建的同版本测试包。

- commit 说「修复」不等于上一个正式版里有这个缺陷。**本轮自引入又自修**的回归，上一版用户从未见过，所有分组都不写（2026-12-02：`@xterm/addon-webgl` 不在 `v0.1.1`，空白屏缺陷随本轮渲染器诞生、同轮修掉 → 改为写「终端渲染升级：TUI 程序改用 GPU 渲染」）。
- 旧版树里存在相关文件 / 依赖，不等于旧版能触发该缺陷**行为**。触发路径本轮才被引入或改动、上一正式版没有该问题。2026-12-21 反例：`MenuScrollArea` 与 `--with-sub::after` 在 `v0.1.7` 已存在，但「菜单卡片多余水平细线滚动条」由本轮改动引发，上一正式版没有 → 不进「修复」，也不进任何分组。
- 只在本地测试包出现、正式发布前又关闭的行为同样不是正式版变化。2026-12-21 反例：本地 `v0.1.7` 测试版曾默认写 perf 日志、v0.1.8 正式发布前关闭 → 正式用户无变化，不写进任何分组。

| 查证结果 | 归类 |
| --- | --- |
| 上一个正式版可触发该缺陷行为（不是仅依赖代码存在） | 「修复」 |
| 缺陷行为随本轮代码/依赖才出现，或本轮引入后又同轮修复 | 不进「修复」；有真实净产出才写「优化」，净产出为零则省略 |
| 上一正式版已有该功能/行为，本轮只改进体验或性能 | 「优化」 |
| 行为在 `<prev-tag>..HEAD` 内新增后又修改/撤回（含本地测试版专属后关闭的特性） | 所有分组都不写（例：本地测试包专属遥测默认开关） |
| 上一版确实有该缺陷，但进度文件里事项状态仍是「待用户确认」 | 默认归「优化」（性能类可写「明显缓解」）；用户确认修复生效后才写「修复」 |
| 一条修复同时覆盖两种情况 | 只留上一正式版成立的那半边，措辞收窄（如「含内嵌 PDF 的 Markdown 预览」） |

```powershell
# 1) 先确认路径在旧版真实存在（路径写错时 git log 只给空输出，不能当成「旧版没有」）
git ls-tree -r --name-only v0.1.1 -- adlo/frontend/package.json
# 2) 看相关触发路径是否在本轮被引入/改动
git log --oneline v0.1.1..HEAD -- adlo/frontend/src/.../相关文件
# 3) 把旧版文件导到临时文件，再用 read / grep 查，确认旧版能触发缺陷行为而不只是依赖存在
git show v0.1.1:adlo/frontend/package.json > $env:TEMP\prev-package.json
# 4) 字符串/特性哪一轮引入：reverse 看首个提交
git log --oneline -S"@xterm/addon-webgl" --reverse -- adlo/frontend
```

shell 里的 `Get-Content` / `Select-String` / `git grep` 会被权限拒绝；一律把输出或旧版文件落到临时文件再用 `read` / `grep` 读取。

每条 bullet 一句话、动词或结果开头、尽量 ≤ 35 字；可附 `（#123）` 编号便于追溯，不必放长链接。

## 4. 排版模板

客户端通知卡**按界面语言只展示一种语言**，并保留完整段落（默认两行，可展开读全文）。因此发布说明必须写成中英双语，规则：

- **中文在前，`## English` 单独一行作为语言分界**，之后是英文；客户端中文取分界之前、英文取分界之后。
- 说明里没有 `## English` 时，客户端会把整篇当作当前语言显示（旧版单语说明的兼容行为）。
- 中文、英文**各 ≤ 4000 字符**，两种语言讲同一批变更，不要一边多一边少。
- 卡片不渲染 Markdown：标题、列表、链接都会被剥成纯文本，所以两种语言的开头摘要都要是一句独立、通顺的人话，不要用列表/链接开头；issue 编号不要放进摘要。

```markdown
这个版本让工作区和终端更顺手，修掉了几个影响日常使用的问题，并优化了更新体验。

## ✨ 新功能
- 工作区支持批量打开最近项目，切换更省事（#128）
- 终端新增标签页快捷键，来回切换不用点鼠标（#131）

## 🐛 修复
- 修复大文件预览偶发卡住的问题（#126）
- 修复升级后侧栏宽度被重置（#133）

## 🔧 优化
- 冷启动更快，首次打开工作区明显提速
- 更新检查失败时给出更明确的提示

## 📝 其他
- 依赖升级与文档补漏

---

## English

This release makes workspaces and the terminal smoother, fixes several everyday issues, and improves the update experience.

### ✨ New
- Batch-open recent projects from the workspace switcher (#128)
- Tab shortcuts for the terminal, no mouse needed (#131)

### 🐛 Fixes
- Fixed the large-file preview occasionally hanging (#126)
- Fixed the sidebar width resetting after an upgrade (#133)

### 🔧 Improvements
- Faster cold start and noticeably quicker first workspace open
- Clearer messages when an update check fails

### 📝 Other
- Dependency bumps and documentation fixes
```

排版规则：

- 每种语言的分组顺序固定：新功能 → 修复 → 优化 → 其他；**没有内容的分组直接删掉**，不要留空标题。
- emoji 只用作分组标记，保持轻量克制；正文不堆 emoji。
- 测试版在两种语言开头都写「测试版本（非正式发布）：」/「Test build (not a stable release): 」。
- 每种语言 ≤ **4000 字符**（客户端上限 8000，留出双份余量）。条目 6–12 条为宜；素材少就少写，不硬凑。
- 排版要在 GitHub / Gitee Release 页面预览时层次清晰；两种语言各自单独读也像完整的人话。

## 5. 用户确认门

草稿写好后**原样放在普通助手消息正文**展示给用户（就是最终写进 `.release/notes.md` 的内容），并明确问：

> 确认用这版，还是要改？

- 草稿必须放在普通消息正文中并结束回合；不要只通过 `question` 工具或工具卡片发问（用户可能看不到草稿）。
- 发布说明是用户公告，不写「GitHub 未查询到…」这类来源缺口说明；缺口写进 release commit 正文或发版记录。
- 用户改：按反馈调整后再展示一次，直到确认。
- 用户确认：才写入 `.release/notes.md`，继续第 6 步。
- **确认前不落盘、不进入构建/发布**。这是发版文案的唯一入口；确认门不可跳过。
- 落盘后跑 `pnpm --dir adlo run check:release-notes -- .release/notes.md` 自检（`release:publish` 上传前也会用同一份规则拦一次）。

`.release/notes.md` 已 gitignore，不需提交；但 `--notes-file` 必须传给它，否则脚本会使用测试版默认文案。

## 6. 文案确认后的媒体预判与批准门（不写入 notes）

1. **草稿确认后立即预判（仅内部记录）**：按 [release-media.md](./release-media.md) §3 对已确认中文条目逐条判断「是否需要 / 适合做演示视频」（画面可感知性、动作→结果闭环、slot-2 采集可复现性、30s 单主题可讲性），给出版本级结论与推荐候选。结果只写发版记录 / release commit 正文或 `.release/media-preview.md`，**不追加到 `.release/notes.md` 或线上发布说明正文**；不在 `MediaWorkspace` 创建任何目录或文件、不渲染、不采集。
2. **正式发布后只提示并征求批准**：`release:verify` 通过且清单并回后，报告发布完成并询问用户是否制作更新说明图 / 演示视频；**未经用户明确批准不得自动启动制作**。用户批准后仅执行获批部分：说明图用 `poster-render` 管线（§4.2）；演示视频先产出候选表并交用户拍板具体条目，再用 `video-shotcraft` 共同创作（§4.3）。未批准不创建 MediaWorkspace 版本目录、不渲染、不采集不制作。完整流程与文案真源防坑见 [release-media.md](./release-media.md)。
