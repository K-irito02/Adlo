## 范围

- scope：changes-panel
- phase：r1
- rev：2

- 本范围文件：`FileNavigatorShell.tsx`、`useFileTreeSelectionExpansion.ts`、`useFileTreeSelectionExpansion.test.tsx`、`dshActions.ts`、`dshActions.test.ts`；跨 scope 只读核对 `dshVersionRuntime.ts`。
- 需求真源：进度文件事项 1（多工作区文件树展开态隔离）与事项 3（DSH 同端口前缀 URL 误复用）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（sameServiceOrigin catch 分支未校验 DSH 应用页，low）：已关闭。`dshActions.ts:29-31` 的 catch 分支已改为 `return false`，与第 16 行注释「都须是 DSH 应用页」一致；`isDshAppUrl` 对不可解析字符串/空串同样返回 false。新增用例 `dshActions.test.ts:1156-1159` 断言 `sameServiceOrigin('not a url', 'not a url')` 与 `sameServiceOrigin('', '')` 均为 false，删掉 catch 改回 `trim()` 相等后两条断言都会变红。
- F2（dshVersionRuntime closeDshTabsByUrl 注释漂移，low）：已关闭。`dshVersionRuntime.ts:18-20` 注释已改为「按卸载前运行中 URL 的同源 DSH 应用标签关闭（不含同端口 `/api` 插件/接口页，含中心承载标签）」，与 `sameServiceOrigin` 的 origin + 双端 `isDshAppUrl` 行为逐句相符。

## 新增发现

- 无（Spec 轴：事项 1 的 `selectedFileWorkspaceId === activeWorkspaceId` 条件与不匹配重置、事项 3 的 `/api` 页面不复用/不移动/不关闭均与需求一致，新增用例覆盖回归路径；Standards 轴：注释与实现一致，未发现回归或新问题）。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0
