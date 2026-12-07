## 范围

- scope：panel-regions
- phase：r1
- rev：2
- 文件：`adlo/frontend/src/app/regions/right-panel/hooks/useRightPanelViewProps.test.ts`（diff 仍只有删掉 fixture `domain: 'browser'` 这一处）
- 审查方式：主代理自查（rev1 已由子代理审出 0 条，本轮为本轮修复的定向确认）

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（rev1 结论即为零问题）。

## 新增发现

- 无。

核对记录（不产生 finding）：

- 本轮 rev1→rev2 期间没有任何文件归入本 scope 的额外改动：rev2 快照里该 scope 的 diff 与 rev1 相同（只删 fixture 的 `domain` 字段）。
- fixture 形状仍与 `PluginSummary` 一致（`shared/ipc/plugin.ts` 本轮只改了注释，字段集未变：id/name/version/status/consented/builtin/grants/capabilities/origins/panelEntry/icon/installDir/installedAt）。
- 用例有效性未受影响：`badges.plugins === 1` 仍由 `filter((p) => !p.consented)` 决定，删掉该过滤会得 2 变红。
- 本轮删除 `pluginDomain.tsx`（零引用的域图标组件）不影响本 scope：测试文件没有引用它，也没有快照里的 diff 变化。

## 记录不修

- 同 rev1：`useRightPanelViewProps.test.ts:122/143/155` 的 `as never` 属预存写法，`check-no-new-any` 只拦新增，不属本轮需修复项。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
