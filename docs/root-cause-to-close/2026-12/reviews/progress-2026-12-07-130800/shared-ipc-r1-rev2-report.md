## 范围

- scope：shared-ipc
- phase：r1
- rev：2
- 文件：`adlo/frontend/src/shared/ipc/plugin.ts`、`adlo/frontend/src/shared/ipc/__tests__/plugin-parity.test.ts`（本轮只看 rev2 快照 + 工作区源码）。
- 需求真源：插件不设「域」（ADR 0048），`PluginSummary.domain` 移除，IPC 契约与四端实现同步；`plugin.ts` 契约注释须与最终实现逐句相符。
- 未运行测试套件；测试有效性用删除性推演。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 已关闭：`plugin.ts:38-44` 现写「缺省为 `null`，界面回落按插件 id 派生的兜底图标」；`:159` 现写「启用前内核会校验授权确认与宿主副本存在」。核对实现：`crates/plugin/src/registry.rs:580-596` 的 `set_status` 只检查 `consented` 与 `plugins_dir.join(id).is_dir()`，无域判定；`pluginLogo.tsx` 已无 `DOMAIN_GLYPHS`，只有 `PLUGIN_GLYPHS` 单族（`fallbackVariant(pluginId)` 只吃 id）。全仓复查「域图标 / 域可用性」：`shared/ipc/**` 与 `features/plugins/**` 的生产代码零命中（仅 `PluginsPanel.test.tsx:1034,1048` 的用例标题/注释仍写「domain icon」，属 plugin-tree scope 的测试文案，不在此表）。
- F2 已关闭（按记录不修处理，接受）：`plugin.ts:23-29` 的 `builtin` 与 `:51-57` 的 `installedAt` 注释如实写明「前端面板当前不直接读取它 / 前端当前没有读取点」，并说明其内核与契约用途；未反过来写成「有消费方」。复核：生产代码 `src/**`（排除 `*.test.*`）里 `.builtin` / `installedAt` 仍无读取点，注释与现状一致。
- F3 已关闭：`plugin.ts:11-15` 已降级为「字段须与 `adl-server` 的 `PluginSummary` 保持一致（形状由代码审查核对；`plugin-parity.test.ts` 只锁四端 bridge 的方法集，不做字段形状断言）」。复核 `plugin-parity.test.ts:20-27` 确实只比较 `Object.keys`，不再声称 parity 守字段形状。

## 新增发现

- 无。（本轮 diff 仅修改注释，接口方法集与四端实现未变；`plugin-parity.test.ts` 本快照与 rev1 逐字一致。）`plugin.ts:134`「插件域桥接」沿用 rev1 基线表述，指 IPC 桥接域（`docs/development/adding-an-ipc-domain.md` 的「IPC 域」概念，与插件产品语义的「插件域」无关），非被删概念的回潮，不按缺陷计。

## 记录不修

- `PluginsPanel.test.tsx:1034,1048` 的用例标题与注释仍写「falls back to the domain icon on load failure / 回落域图标」；文件属 plugin-tree scope，文案待该 scope 一并改（实现已改为按 id 派生的单族兜底图标）。
- `plugin-parity.test.ts` 两处 summary fixture 只带部分字段、未标注 `PluginSummary` 类型，属合法最小 fixture（断言的是 envelope 原样映射），不按缺陷计；若要加字段形状守卫属可选增强。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
