## 范围

- scope：heatmap
- phase：r1
- rev：3
- 审查文件（本轮快照）：`heatmap-layout.ts` / `heatmap-layout.test.ts` / `heatmap-y-axis.tsx` / `heatmap-y-axis.test.tsx` / `styles/regions/rightpanel/git-visualization.css`
- 本轮 diff 只有 `heatmap-layout.ts:687-693` 的 `clampCell` 注释一行段变化；其余 4 个文件与 rev2 快照逐字一致（diff 体积与内容均未变）。docs/** 不在 R1 范围（P5）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **rev2 F1（`clampCell` 注释把超出例外穷举为 min 夹取，漏掉固定 binSize）— 已关闭**：
  - 注释现为「下取整保证『未触发 min 夹取且固定 binSize 本身不超宽』时 `cols * cell + spacing <= innerWidth`；min 夹取或固定 binSize 超宽（如 53*30 > 244）时内容可能超出容器（由外层横向滚动兜底）」。
  - 逐支核对（`heatmap-layout.ts:699-713`）：固定 binSize 分支（`clampCell(binSize)`）在未触发 min 夹取且 `cols*binSize + spacing <= innerWidth` 时，下取整只会减小单元（整数 binSize 为恒等），不等式成立；`maxClamp` 只会再减小；min 夹取抬高与 `binSize` 本身超宽两种例外都已点明。`53*30 > 244` 与 `width=300`（`innerWidth = 300-56`）一致，示例数字正确。
  - 自适应分支（`binSize === 0` 的 fluid/fill）在未触发 min 夹取时 cell 取 `(innerWidth - totalSpacing) / cols` 的下取整，`cols*cell + spacing <= innerWidth` 成立；该分支无固定 binSize，条件里的第二项空真。
  - 只改注释、无代码/测试改动：无新增被测行为，不要求补测试；`heatmap-layout.test.ts` 的量化断言与 `tests-ack-r1-rev2.md:31` 保持有效。

## 新增发现

- 无。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0

## 记录不修

- 反例边界（不报）：若存在 `<HeatmapSeparator>`（`totalSpacing > 0`）且 `innerWidth < totalSpacing`，fluid 分支的 cell 会被 `Math.max(…, 0)` 压到 0，此时即使未触发 min、也没有固定 binSize，`cols*0 + spacing > innerWidth`。它违反注释首句的前提（单元格不再是 `(innerWidth - spacing)/cols`），且需要「分隔符 + 容器窄于 56px 边距」；仓库内 `HeatmapSeparator` 目前无生产调用点，故按不修处理。
- 措辞边界（不报）：「由外层横向滚动兜底」对 fluid（`chartWidth = naturalWidth` + 容器 `overflow-x: auto`）成立；`layout='fill'` 时溢出是绘制到容器外而非产生滚动（见 `heatmap-chart.tsx` 的 `minBinSize` JSDoc）。fill 目前无生产调用方，且相邻 `chartWidth` 注释已单独说明 fill 的宽度取整，故不另开项。
- （沿用 rev1/rev2，未变化）`scrollbar-gutter: stable` 挂在共用 `.adl-git-vis__chart` 上，BranchGraph / CommitTimeline / CodeLineEvo / FileHotspots 也会永久预留约 10px 槽位；属用户决策 Q4=A 的兜底，各图表按内容宽自适应。
- （沿用 rev1/rev2，未变化）CSS 修复无单测，依赖主代理 P4 的 CDP 扫宽证据（progress 事项 3：780–920 扫宽 `hitCount=0`、`verticalOverflowCount=0`、`ch=sh`）；按简报 §4.7 不以 CSS 文本断言替代运行态证据。
- （沿用 rev1/rev2，未变化）y 轴 `Y_AXIS_LABEL_HALF_PX = 8` 依赖 `text-xs` 行高 16px；调用方传 `className` 改行高时会失配，生产调用方均未传。
