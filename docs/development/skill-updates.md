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
| `skills:apply -- --all` | 从上游刷新**已安装**技能，应用本地 overlay，然后依次 mirror / lock / docs / verify；缺失目录不会被补装，那要用 `skills:restore` |
| `skills:mirror -- --all` | 把 `.agents/skills` 同步到两个镜像；`--check` 只比对 |
| `skills:lock` | 用上游 `git rev-parse HEAD:<skillPath>` 刷新 lock 哈希；`--check` 只报告漂移 |
| `skills:docs` | 刷新 `SKILLS.md` 的计数、§4 标题、调用名与缺失行；`--check` 只报告 |
| `skills:verify` | 跑 `check-agent-dirs` 与 `git diff --check` |
| `skills:update` | `apply --all` 的快捷入口（含 mirror / lock / docs / verify） |

通用选项：`--skill <name>`（可重复/逗号分隔）、`--all`、`--dry-run`、`--check`、`--prune`、`--skip-mirror/lock/docs/verify`。

## 入库边界（哪些技能进远程）

远程只保留**项目自建技能**（`SKILLS.md` §4.3，9 个）。第三方技能（Superpowers 15 + Matt Pocock 27 + 其他社区 8）不进远程，真源仍在本机 `.agents/skills/`，随时可从各自上游取回：

- **判定依据**：`.agents/.skill-lock.json` 有记录即第三方；`SKILLS.md` §4.1/§4.2/§4.4 与之一一对应。
- **忽略范围**：三个技能目录下的同名子目录，`.gitignore` 末尾有逐条清单（每个技能 3 行）。新增第三方技能后要补这 3 行，否则会混进远程。
- **恢复**：`pnpm --dir adlo run skills:restore`；`setup:worktree` 已内置（`ADL_SKIP_SKILLS_RESTORE=1` 可跳过）。
  `restore` 以 `SKILLS.md` §4 的行作为“应装清单”，只补缺失目录——lock 里还有历史残留条目，不会因此把早已卸载的技能装回来。
- **计数口径不变**：`SKILLS.md` 合计仍指“装齐后”的数量（59）；未恢复的 checkout 过不了 `check-agent-dirs`，先 restore 再提交。
- **上游退役技能**：上游删除某技能（例如 `setup-pre-commit`）后，需要同步从 `.agents/skills`、两个镜像、`.skill-lock.json`、`.gitignore` 与 `SKILLS.md` 移除；`apply --all` 会因上游路径缺失中止（且不会留下半更新状态）。

## 典型流程

1. `pnpm --dir adlo run skills:audit`，确认哪些技能有上游变化、哪些本地 overlay 已应用。
2. 需要更新时跑 `skills:apply -- --all`（或 `--skill <name>`）；先用 `--dry-run` 可只看计划。
3. `skills:verify` 必须通过；`check-agent-dirs` 仍是三目录一致性的最终门禁。
4. `SKILLS.md` 的计数/调用名/缺失行由 `skills:docs` 维护；中文摘要仍按 `writing-for-agents` 的措辞人工打磨。

## 大目录与分批

- 镜像/复制是**增量**的：逐文件比对后只写有差异的路径，源与镜像一致时不产生任何写入。overlay 也按「上游 + overlay 后的最终内容」与磁盘比较，已应用的文件不会每次重写。
- **先规划、后一次性提交**：OpenCode 以 100 ms 防抖监听 `.agents/skills` 与 `.opencode/skills`，每次 rescan 会清空并重建所有技能 watcher。`apply` / `restore` / `mirror` 因此先在内存中完成缓存拉取、overlay 应用与差异规划（全部校验通过才进入写入），再把 `.agents` 与两个镜像的全部变更连续写入，合并成一次 watcher 通知；不再在技能之间穿插网络 fetch，避免一轮更新触发几十次 rescan 导致正在运行的 OpenCode TUI 断连。
- junction（如媒体仓 `video-shotcraft`）由 `setup:worktree` 建立，`skills-sync` 见到链接就跳过，既不写穿它，也不会用实体目录替换它。
- 上游 clone 默认在操作系统临时目录（`adlo-skills-cache`），**不要**放进 `adlo/`；需要固定位置时用 `ADL_SKILLS_CACHE` 指向仓库外路径。同一进程内每个上游仓库只 fetch/clone 一次。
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
