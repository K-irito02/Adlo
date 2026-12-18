# 收集更新内容并写发布说明

发版第 5 步用本文。目标是：**自动收集上次发布以来已完成/已解决的事**，整理成一份让用户一眼看懂、并亲自确认的更新内容。所有命令在**仓库根**执行；`gh` 已登录（`gh auth status`）。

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
#    docs/root-cause-to-close/YYYY-MM/README.md 与 docs/architecture/deepening/YYYY-MM/README.md 的摘要列 + 本期 progress 文件的「根因 / 修复」段
```

- 四条都跑；`gh` 无权限/无结果时不要编造，只用能查到的来源归纳，并在草稿末尾用一行注明缺口（如「GitHub 查询未返回，本次仅按提交归纳」）。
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

### 修复条目的归属判据（写「修复」前必过）

commit 说「修复」，不等于上一个正式版里就有这个缺陷。**本轮自引入又自修**的回归，上一版用户从未见过，
写进「修复」等于虚构一版线上缺陷（2026-12-02：`@xterm/addon-webgl` 不在 `v0.1.1`，空白屏缺陷随本轮渲染器
诞生、同轮修掉 → 改写为「终端渲染升级：TUI 程序改用 GPU 渲染」）。

| 查证结果 | 归类 |
| --- | --- |
| `v<prev>` 树里已有该缺陷依赖的代码 / 依赖 | 「修复」 |
| 缺陷依赖的代码只在本轮出现（新组件、新依赖、新渲染器） | 不进「修复」；真实产出写进「优化」 |
| 上一版确实有该缺陷，但进度文件里事项状态仍是「待用户确认」 | 默认归「优化」（性能类可写「明显缓解」）；用户确认修复生效后才写「修复」 |
| 一条修复同时覆盖两种情况 | 只留上一版成立的那半边，措辞收窄（如「含内嵌 PDF 的 Markdown 预览」） |

```powershell
# 上一版有哪些依赖 / 代码：把旧版本的文件导到临时文件，再用 read / grep 查
git show v0.1.1:adlo/frontend/package.json > $env:TEMP\prev-package.json
git log --oneline -S"@xterm/addon-webgl" --reverse -- adlo/frontend # 字符串哪一轮引入
```

shell 里的 `| Select-String` / `git grep` 会被权限拒绝；一律「落盘再读」。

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

草稿写好后**原样展示**给用户（就是最终写进 `.release/notes.md` 的内容），并明确问：

> 确认用这版，还是要改？

- 用户改：按反馈调整后再展示一次，直到确认。
- 用户确认：才写入 `.release/notes.md`，继续第 6 步。
- **确认前不落盘、不进入构建/发布**。这是发版文案的唯一入口；确认门不可跳过。
- 落盘后跑 `pnpm --dir adlo run check:release-notes -- .release/notes.md` 自检（`release:publish` 上传前也会用同一份规则拦一次）。

`.release/notes.md` 已 gitignore，不需提交；但 `--notes-file` 必须传给它，否则脚本会使用测试版默认文案。
