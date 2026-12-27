# 技能与工具链维护

入口 `pnpm --dir adlo run skills:<command>`（在 `adlo/` 内可省 `--dir adlo`）。外部技能以 `.agents/skills/` 为真源，规则/技能镜像和跟踪清单各司其职；[SKILLS](../../SKILLS.md)与 [规则体系](../../RULES.md) 是清单和加载说明的唯一来源，不为功能文档复制总数或每条技能摘要。常规开发结束后按 [并行技能](../../.agents/skills/parallel-branch-development/SKILL.md) 决定是否需要跨树维护。

## 命令边界与常见流程

| 命令 | 做什么 / 何时可用 |
| --- | --- |
| `skills:audit` / `skills:apply -- --all` | 浅克隆上游缓存，比较差异；`apply` 更新已安装项、应用 overlay、镜像、刷新 lock/docs 并校验，缺失项不自动补装 |
| `skills:restore` | 依赖安装恢复缺失项；清单看 SKILLS 已登记的技能，不凭旧 lock 条目复活已退役技能 |
| `skills:mirror -- --all` / `--check` | 将已选真源增量同步到 `.opencode/skills`、`.trae/skills`；先确认不存在未解决的分支/本地修改冲突 |
| `skills:lock -- --check` / `skills:docs -- --check` | 上游 tree hash 与 SKILLS 摘要的漂移检查/生成；`skills:verify` 另核对三目录和格式 |
| `skills:retire <name>` | 上游移除项经备份后删三目录及对应清单，维护 docs / lock / ignores；不手工批量删 |
| `skills:worktrees:sync` / `skills:worktrees:check` | 各工作树中本地技能副本对齐/报告；不写穿 junction，不把本地资料误加到 Git 索引 |

`--dry-run` 用来查看计划；`--skill` 可重复或逗号分隔，另有 `--prune`、`--report <path>`、`--skip-mirror/lock/docs/verify`。以脚本的 help 和 [commands 规则](../../.agents/rules/commands.md)为准。内部三方镜像通过项目脚本做，**不可把 `.agents/rules` 的规则镜像方式和技能镜像的参数/所有权混同**。交叉树同步与远端推送是两回事。

## 更新报告、发布边界与安全写入

- 第三方技能由 `.agents/.skill-lock.json` 的上游定位；ignore 与 SKILLS 决定恢复和发布范围，不能因 lock 有条目就发布正文。自建项目技能才会随 Git 跟踪；修上游时同步本地 overlay，否则下次刷新丢失。`skills:apply`/`restore` 报告写 `adlo/.adl-instance/skill-updates/`；更新交付逐技能列出实际文件及首尾差异、本地覆盖影响、退役结果和报告位置，无变化也明确说。`SKILL.md` 的 description 变更要人审对照 SKILLS，不自动改中文摘要冒充已复核。
- **批写与运行中 watcher**：先在内存完成 fetch/缓存与目标计划，再连续写真源与镜像；不在项与项之间触发网络，减少多次 watcher rescan。 `.agents/skills`、`.opencode/skills` 的变化可能断开 live OpenCode TUI，运行中不要手工逐目录交替改。
- 上游缓存默认系统临时目录，缺失/损坏会重建，fetch/clone 有重试与退避；网络受控时用 `ADL_SKILLS_CACHE` 指向临时目录之外路径，`ADL_SKILLS_GIT_ATTEMPTS` 调重试。大资源包优先增量 `--check` 后再同步。
- 根级技能（如上游仓根即技能）可登记 `skillPath = "."`，列举/复制要跳过 `.git`。上游在本地是 junction 时按链接保留，不写穿。
- **工作树对齐**：所有树 HEAD 相同且相关自建技能目录干净时才纳入；第三方技能目录也存在独立本地副本，不能靠规则/普通 `git merge` 自动补齐。常见 drift/冲突报告须按脚本指示处理；现存孤儿只在明确授权时 `--prune-orphans`，脚本先备份后移除。回退/强制推送不由同步命令代行。
- `worktree:env --all` 的 `skills` 列只表达与分支、镜像、原型的对齐状态，不能替代文件校验；`check:skills-worktrees` 加入门禁，CI 单树退出可跳过。扩展这类常规同步项时，按 [本地工作树](local-worktrees.md#仓库内外的资料与核验步骤)维护显式清单和回归，别把同步逻辑散到两个文档。

## Overlay 写法

本地 patch 是文本，字段由 `skills-sync` 读取：`target`、`note`、`---FIND---` / `---REPLACE---` / `---END---`。每个源锚点匹配数须唯一，替换内容需要包含它以便重复执行幂等；匹配不上就失败，正文不一致时不静默改写。新增/修改上游后追踪对应 overlay、验证结果和报告，旧 overlay 已经可由最终文本检查跳过。目标目录和第三方边界直接读 [技能维护脚本](../../adlo/scripts/skills-sync.mjs)与 SKILLS，不从报告数量推测能力。
