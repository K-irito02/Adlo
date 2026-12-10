## 范围

- scope：browser-tab-reorder
- phase：r2
- rev：2
- 审查文件（只读）：
  - `adlo/frontend/src/app/features/browser/useOpenTabReorder.ts`
  - `adlo/frontend/src/app/features/browser/BrowserOpenTabFlatList.tsx`
  - `adlo/frontend/src/app/features/browser/__tests__/BrowserOpenTabFlatList.test.tsx`
- 本轮 rev 的实质量：仅关闭上一轮 F1 的单行简化（`zone !== element && !zone.contains(element)` → `!zone.contains(element)`，`useOpenTabReorder.ts:103`），无新增用例、无其它文件改动（`BrowserOpenTabFlatList.tsx`、测试文件在本 rev 与上一轮同形）。
- 未启动 dev server / 浏览器，未占用端口，未运行任何测试或门禁命令；判断依据为源码读 + 删除性推演。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

### F1 [severity: low] [category: 死代码] — 已关闭

- 位置：`adlo/frontend/src/app/features/browser/useOpenTabReorder.ts:103`
- 现状：`const zone = listRoot?.closest<HTMLElement>('.adl-multitree-scroll') ?? listRoot; if (!zone || !zone.contains(element)) return null;`
- 关闭理由：已按建议删除冗余子句。等价性推演覆盖全部输入：`zone` 非空时，`zone === element` 分支下 `Node.contains` 对自身返回 `true`，旧写法 `zone !== element && !contains` 为 `false`、新写法 `!contains` 亦为 `false`，两者都继续向下求值；`zone !== element` 时旧写法退化为 `!contains`，与新写法逐字相同。故不存在任何输入使两种写法分支走向不同，删除未改变行为。
- 回归确认：本 rev 未新增/修改用例，11 个用例的断言与上一轮一致；被保留的守卫仍是承重的——若把整个 zone 判据删成「无行即返回末尾」，`does not drop at the end when the pointer is outside the list zone` 会变红（`visibleTabs.length = 2`，`validateTarget` 对未固定标签放宽，`onReorderTabs` 会被调用一次），说明修复只删冗余子句、没有削弱保护。主代理记录该文件 11/11 绿，与读码结论一致（本轮未复跑）。

## 新增发现

- 无。本次修复为单子句等价删除，未改动 `targetIndexAt` 的其余分支、effect 依赖（`listRootRef` 仍在依赖数组内）或组件接线；`useOpenTabReorder.ts:98-101` 的注释仍与实现相符（「仅 --space-3 高」经 `styles/regions/rightpanel/browser-flat-list.css:110` 的 `height: var(--space-3)` 核对），未产生注释/实现漂移或新死代码。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
