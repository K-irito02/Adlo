# 上下文预算

自动注入的内容与本地文档是不同成本。当前体积、预算和必需锚点由 [检查器](../../adlo/scripts/check-context-budget.mjs)、[门禁规则](../../.agents/rules/quality-gates.md)和[根治理规则](../../AGENTS.md)拥有；本文说明职责与改法，报告只列证据日期与实际读数，不在文档中抄另一套硬限制。

## 谁自动加载什么

- OpenCode 读取根 `AGENTS.md`、靠近实现目录的 [实现 AGENTS](../../adlo/AGENTS.md)及技能名称/description 索引；`.agents/rules` 的 `alwaysApply` 不一定对它生效。
- Trae 同样加载治理文件，并自动注入命中的 globs 与 `alwaysApply` 规则，所以预算分「单文件常驻/原子总额/技能」而不是文档全局总字数。`.agents/rules/` 是条文真源，另外的 `.opencode`、`.trae` 是同步副本。
- 改变规则加载范围、工作目录、锚点或技能集量都要看真实工具的注入结果；本页不替代部署环境探测。详细资料引用进 `references/`，只让需要它的任务读。

## 修改预算或瘦身

1. 用 `pnpm --dir adlo run check:context-budget` 读实际值、余量和失败锚点。改预算需解释由什么新增责任带来、为何不能把参考移出常驻上下文；没有“为省字自动扩预算”。
2. **只降不升**是初始评审纪律，不是把引用列表剪断：保留根要求的[双端](../architecture/current/system-overview.md)、[问题入口](../../AGENTS.md#问题排查与调试)、[边界](../../.agents/rules/phase-boundary.md)和 `adlo/` 所必需的调试/磁盘/双端字符锚点。移出详述时在原位置留一个可找的唯一指针，不在AGENTS重新抄布局。
3. 自建技能由 [SKILLS 摘要](../../SKILLS.md)与脚本筛出，不靠本页硬编码名字；第三方体积不必纳入同一预算。改自建技能前检查正文及 reference 的价值，避免把规则复制进代理入口造成冲突。
4. 按 [技能维护](skills.md)更新三镜像，运行 `agents:verify`/对应一致性测试；需要改脚本时先登记修改范围。指标/历史例子用日期标记，不把旧快照的 SKILL 大小当当前计量。`check:repo` 是聚合入口，完整命令和范围见 [质量门禁](../../.agents/rules/quality-gates.md)，不能为“省流程”跳过失败项。

若审查发现规则或 README 出现未维护的重复，改 owner 而不是在本文增加摘要；历史语境仍保留来源。
