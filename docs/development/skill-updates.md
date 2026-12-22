# 技能更新与三目录同步（skills-sync）

> 入口：`pnpm --dir adlo run skills:<command> -- [options]`
> 脚本：`adlo/scripts/skills-sync.mjs`
> 真源：`.agents/skills/`；镜像：`.opencode/skills/`、`.trae/skills/`
> Manifest：`.agents/.skill-lock.json`（每个第三方技能的上游仓库、路径与 tree hash）
> 本地补丁：`adlo/skills-overlays/<skill>/*.overlay`

## 命令

| 命令 | 作用 |
|------|------|
| `skills:audit` | 浅克隆上游到临时缓存，逐技能比较文件差异与 overlay 状态 |
| `skills:apply -- --all` | 从上游刷新**已安装**技能，应用本地 overlay，然后依次 mirror / lock / docs / verify；输出逐文件变更清单并写 Markdown 差异报告；缺失目录不会被补装，那要用 `skills:restore` |
| `skills:retire <name>` | 退役上游已删除的第三方技能：备份 `.agents/skills/<name>` 到 `.adl-instance/skill-retire-backups/`，批量移除三个技能目录、lock 条目、`SKILLS.md` 行与计数、`.gitignore` 对应三行，再跑 verify |
| `skills:mirror -- --all` | 把 `.agents/skills` 同步到两个镜像；`--check` 只比对 |
| `skills:worktrees:sync` | 跨全部 git worktree 对齐技能整树（`.agents` / `.opencode` / `.trae`，含新增/修改/删除、镜像与 junction 跳过）；第三方技能仍 gitignored，项目自建技能仅在 HEAD 对齐且技能目录无未提交修改时参与；退役残留默认保留，`--prune-orphans` 备份到 `.adl-instance/skills-worktrees-orphans/` 后移除；支持 `--report <path>` |
| `skills:worktrees:check` / `check:skills-worktrees` | `skills:worktrees:sync` 的 `--check` 只读版本；分叉/冲突退出码 1，单工作树自动跳过 |
| `skills:lock` | 用上游 `git rev-parse HEAD:<skillPath>` 刷新 lock 哈希；`--check` 只报告漂移 |
| `skills:docs` | 刷新 `SKILLS.md` 的计数、§4 标题、调用名与缺失行；`--check` 只报告 |
| `skills:verify` | 跑 `check-agent-dirs` 与 `git diff --check` |
| `skills:update` | `apply --all` 的快捷入口（含 mirror / lock / docs / verify / 更新报告） |

通用选项：`--skill <name>`（可重复/逗号分隔）、`--all`、`--dry-run`、`--check`、`--prune`、`--report <path>`、`--skip-mirror/lock/docs/verify`。

## 入库边界（哪些技能进远程）

远程只保留**项目自建技能**（`SKILLS.md` §4.3，数量以 `SKILLS.md` §1.1 为准，不要再在本文另写一份计数）。第三方技能（Superpowers / Matt Pocock / 其他社区，数量以 `SKILLS.md` §1.1 为准）不进远程，真源仍在本机 `.agents/skills/`，随时可从各自上游取回：

- **判定依据**：`.agents/.skill-lock.json` 有记录即第三方；`SKILLS.md` §4.1/§4.2/§4.4 与之一一对应。
- **忽略范围**：三个技能目录下的同名子目录，`.gitignore` 末尾有逐条清单（每个技能 3 行）。新增第三方技能后要补这 3 行，否则会混进远程。
- **恢复**：`pnpm --dir adlo run skills:restore`；`setup:worktree` 已内置（`ADL_SKIP_SKILLS_RESTORE=1` 可跳过）。
  `restore` 以 `SKILLS.md` §4 的行作为“应装清单”，只补缺失目录——lock 里还有历史残留条目，不会因此把早已卸载的技能装回来。
- **计数口径不变**：`SKILLS.md` 合计指“装齐后”的数量（数值以 `SKILLS.md` §1.1 为准）；未恢复的 checkout 过不了 `check-agent-dirs`，先 restore 再提交。
- **上游退役技能**：上游删除某技能（例如 `setup-pre-commit`）后，按提示同步退役：`skills:retire <name>` 会批量移除三个技能目录、lock、`SKILLS.md` 行与 `.gitignore` 对应三行，并先备份到 `.adl-instance/skill-retire-backups/`；`skills:docs --prune` 也能清理已不在磁盘且不在 lock 的残留文档行。`apply --all` 会因上游路径缺失中止（且不会留下半更新状态）。

## 典型流程

1. `pnpm --dir adlo run skills:audit`，确认哪些技能有上游变化、哪些本地 overlay 已应用。
2. 需要更新时跑 `skills:apply -- --all`（或 `--skill <name>`）；先用 `--dry-run` 可只看计划与将变更的文件清单。
3. `skills:verify` 必须通过；`check-agent-dirs` 仍是三目录一致性的最终门禁。
4. 打开 stdout 的 `[skills:report] <路径>` 报告，按「更新报告与交付要求」向用户完整汇报更新文件与内容变化。
5. `SKILLS.md` 的计数/调用名/缺失行由 `skills:docs` 维护；中文摘要仍按 `writing-for-agents` 的措辞人工打磨。
6. 合并/对齐工作树分支后跑 `pnpm --dir adlo run skills:worktrees:sync`，并用 `check:skills-worktrees` 校验全部工作树技能一致（见下节）。

## 工作树间技能对齐（skills-worktrees）

第三方技能不入库（`.gitignore` 逐技能忽略），项目自建技能与规则一样随 git 跟踪；但**.opencode / .trae 镜像、第三方技能目录与退役残留**在每个工作树各有一份，合并分支不会自动搬运。处理方式与 `docs/roadmap/` 的 `local-docs-sync` 同构：

- `pnpm --dir adlo run skills:worktrees:sync`（覆盖**全部技能：第三方 + 项目自建**）：
  - 扫描所有 git worktree 的三个技能目录（`.agents/skills`、`.opencode/skills`、`.trae/skills`）；
  - 每个技能以各工作树 `.agents/skills/<name>` 中**最近修改**的整树为源（mtime ±1s 内内容不同 → 冲突，不覆盖）；
  - 同步整棵树（新增、修改、删除文件都处理）到所有工作树的三目录，保持内部镜像与跨树一致；
  - 项目自建技能是 git 跟踪文件：只在所有工作树 HEAD 对齐且相关技能目录无未提交修改时参与同步；分支未对齐时跳过并提示 `heads-differ`，工作区脏时报 `dirty-worktree` 冲突（先提交并合并对齐）；当前工作树正在开发 tracked 技能时未提交即报冲突属预期，提交并合并对齐后再作为收尾检查运行，不阻塞 P5 文档同步；
  - 不在 lock、也不被任何工作树 git 跟踪的残留技能目录只报告、不自动删除；显式加 `--prune-orphans` 时先备份到 `.adl-instance/skills-worktrees-orphans/<时间戳>/` 再移除；
  - 输出每个同步项的具体变更文件（`+`/`~`/`-`）；可加 `--report <path>` 写 Markdown 报告；冲突（同刻内容不同、`dirty-worktree`）不覆盖并返回退出码 1；
  - junction（如媒体仓 `video-shotcraft`）保持链接不写穿。
- `pnpm --dir adlo run skills:worktrees:check`（`check:skills-worktrees`）只报告分叉/冲突，退出码 1；单工作树（CI / 全新检出）自动跳过，并已加入 `check:all`。
- `worktree:env --all` 的 `[WORKTREES]` 表新增 `skills` 列（`ok` / `drift` / `conflict`），有分叉时打印修复命令。
- 技能更新流程不变：先 `skills:apply` / `skills:restore`，再提交并合并分支，最后 `skills:worktrees:sync` 让其它工作树的本地副本对齐；第三方技能继续保持 gitignored。

## 更新报告与交付要求（每次更新必须执行）

- 非 `--dry-run` 的 `skills:apply` / `skills:update` / `skills:restore` 会在提交写入前自动生成 Markdown 报告（默认 `adlo/.adl-instance/skill-updates/<ISO 时间戳>.md`，gitignored；可用 `--report <path>` 覆盖），并在 stdout 打印 `[skills:report] <路径>`。
- 报告内容：变更总览表；每个更新技能的同步目录、overlay 状态、**全部**新增/修改/删除文件（带 +/- 行数）及逐文件 unified diff（单文件超过 160 行会截断并标注）。
- `apply` / `restore` 非 `--dry-run` 启动时会检测 `.opencode/opencode.json` 的技能配置；存在技能目录监听时先打印单批写入提示，提醒不要在同一 live OpenCode TUI 会话里手工逐文件改 `.agents/skills` / `.opencode/skills`（会触发 watcher rescan / 断连）。
- stdout 在 `APPLIED` / `RESTORED` 行下逐行列出每个技能变更的相对路径（`+` 新增、`~` 修改、`-` 删除）；这些相对路径同时存在于 `.agents/skills/<技能>/`、`.opencode/skills/<技能>/`、`.trae/skills/<技能>/` 三个目录。
- `SKILL.md` 的 frontmatter `description` 发生变化时，`apply` 会在 stdout 输出 `WARN 上游 description 变化，请复核 SKILLS.md §4 摘要`，报告里同时列出旧/新 description；同步后必须复核并更新 `SKILLS.md` 对应中文摘要，不能让它静默过期。
- 向用户交付更新结果时必须：
  1. 列出**所有**有更新的技能，以及每个技能下**全部**更新文件（新增/修改/删除分开标注），不能只写数量或摘要；
  2. 基于报告中的 diff 说明每个更新技能**改了什么内容**（新增/删除/行为或规则变化、overlay 影响等），不能只贴文件名；
  3. 单独列出上游退役/移除的技能及处理结果；
  4. 附上报告路径；若本次没有任何文件变化，也要明确写“无技能文件变化”。

## 大目录与 watcher 安全写入

- 镜像/复制是**增量**的：逐文件比对后只写有差异的路径，源与镜像一致时不产生任何写入。overlay 也按「上游 + overlay 后的最终内容」与磁盘比较，已应用的文件不会每次重写。
- **先规划、后一次性提交**：OpenCode 以 100 ms 防抖监听 `.agents/skills` 与 `.opencode/skills`，每次 rescan 会清空并重建所有技能 watcher。`apply` / `restore` / `mirror` 因此先在内存中完成缓存拉取、overlay 应用与差异规划（全部校验通过才进入写入），再把 `.agents` 与两个镜像的全部变更连续写入，合并成一次 watcher 通知；不再在技能之间穿插网络 fetch，避免一轮更新触发几十次 rescan 导致正在运行的 OpenCode TUI 断连。
- junction（如媒体仓 `video-shotcraft`）由 `setup:worktree` 建立，`skills-sync` 见到链接就跳过，既不写穿它，也不会用实体目录替换它。
- 上游 clone 默认在操作系统临时目录（`adlo-skills-cache`），**不要**放进 `adlo/`；需要固定位置时用 `ADL_SKILLS_CACHE` 指向仓库外路径。同一进程内每个上游仓库只 fetch/clone 一次。
- `ensureCache` 在 fetch/clone 前校验缓存仓库是否完整（`git rev-parse --is-inside-work-tree`）；残缺缓存自动删除并重建。上游 `fetch` / `clone` 默认最多重试 4 次并指数退避（`ADL_SKILLS_GIT_ATTEMPTS` 可调），重试信息写到 stderr。
- `taste-skill` 含 1600+ 个资源文件；更新后优先跑 `skills:mirror -- --all --check`，再正式同步。
- `video-shotcraft` 是**根目录型技能**：上游仓库根即技能根，`skillPath` 记为 `.`。`skills-sync` 的 `listFiles` 在读写两侧都跳过 `.git`，因此 `apply` / `audit` 都能直接处理它（审计结果为 `IDENTICAL`），不需要手工复制。

## 根目录型技能（skillPath 为 `.`）

上游仓库根就是技能根时，`skillPath` 记为 `.`。`listFiles` 在读取上游与读取本地时都跳过 `.git`，因此 `apply` / `sync` 的整目录复制不会把 VCS 元数据带进技能目录，`audit` 也不会因此产生假漂移——这类技能按常规流程处理即可。


## 本地 overlay

每个 overlay 是纯文本，格式：

```
target: SKILL.md
note: 为什么需要这条本地补丁
---FIND---
上游文件中的唯一锚点
---REPLACE---
替换后的内容（包含锚点）
---END---
```

`skills:apply` 在复制上游后按文件名顺序应用；如果 `REPLACE` 已在文件中则跳过（幂等），锚点命中数不为 1 时直接失败。新增本地补丁时同时写 overlay，避免下次更新丢失。

## 边界

- 第三方技能的注释/兼容措辞不参与产品代码门禁；判定见 `adlo/scripts/third-party-skills.mjs`，技能一致性仍由 `check-agent-dirs` 与 `check-context-budget` 治理。
- `.agents/.skill-lock.json` 只登记第三方技能；项目自建技能是目录中不在 lock 里的那些。
