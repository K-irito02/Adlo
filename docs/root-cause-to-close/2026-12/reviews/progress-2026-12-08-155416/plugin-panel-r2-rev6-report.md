## 范围

- scope：plugin-panel
- phase：r2
- rev：6
- 快照：`.review-diffs/manifest-rev6.md`（base `111fb183eb00a7aeefcb586f94813504ca52a32b`，只看 rev6）
- 覆盖文件（25，比 rev5 多 1 个）：`adlo/frontend/src/app/features/plugins/**`、`adlo/frontend/src/styles/regions/rightpanel/files-panel-core.css`、`adlo/frontend/src/styles/plugin-panel-{primary,shell,tree-reuse}.test.ts`、`adlo/frontend/src/app/i18n/{zh-CN,en-US}/plugins.ts`、`adlo/frontend/src/app/icons/{helper.tsx,index.ts,status.tsx}`（**本轮新增 `helper.tsx`**）、`adlo/frontend/src/app/regions/right-panel/hooks/useRightPanelViewProps.ts`
- 只读上下文：`app/icons/{actions,core,file,terminal-nav,terminal-pane,terminal-profiles}.tsx`（工厂使用点）、`shared/file-icon/fallbackIcons.tsx`（`@icons/helper` 的仓内消费方）、`design-system/icons.ts:1-13`。

> **快照编号异常（交主代理，不是代码问题）**：25 个 scope 文件的 rev5↔rev6 SHA-256 **全部 SAME**；`rev6.diff` 里唯一的内容变化是 `adlo_frontend_src_app_icons_helper.tsx-rev6.diff` 新增的 2 行（`helper.tsx` 本轮才进入快照，rev5 manifest 无该文件）。即历史快照仍被当前工作树状态覆盖，本报告以工作区源码为判定基准。

实跑命令与结果（未跑 `check:changed` / 全量 vitest / cargo test）：

- `npx vitest run src/app/features/plugins src/app/icons src/styles/plugin-panel-{shell,primary,tree-reuse}.test.ts --reporter=dot` → **17 files / 193 tests passed**。
- `npx tsc --noEmit` → exit 0；`npx eslint --max-warnings 0 src/app/icons/{helper,index}.tsx` → exit 0；`npx prettier --check` 同两文件 → 通过。
- `node scripts/check-comment-claims.mjs --base 111fb18…` → `[comment-claims] ok`；`check-css-cascade` / `check-css-globals` → OK。
- 四段约定逐句复算（脚本对 `helper.tsx` 做结构化断言，见下「点名复核项」）→ 12/12 通过。
- 全仓复扫：`<IconX … viewBox=…>` 零命中（即 `iconProps` 的 24 viewBox 无使用面覆盖）；i18n 双字典 85 键零孤儿；`files-panel-core.css` 153 类零 ZERO-EMIT；反向扫描仍为既有的 2 处无规则类名。
- 未启动 dev server / 浏览器 / headless Chrome / CDP，未占用端口，无后台进程；临时脚本只写 `$env:TEMP`。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **rev5-F1（low，`helper.tsx:104` 的 viewBox 约定只分述 `make()` / `makeFilled()` / `makeFilledStroked()`，漏 `makeThin()`）→ 已关闭。**
  - 现约定块（`helper.tsx:104-116`）为四段，`makeThin()` 补在 `make()` 之后（`:107-108`）：「细描边 stroke 图标使用 makeThin()，与 make() 同为 24 24 viewBox，仅把 `strokeWidth` 降到默认 1.5（可按图标调）」。四段依次对应 `:36` `make`、`:41` `makeThin`、`:51` `makeFilled`、`:78` `makeFilledStroked`，四个工厂一一覆盖，不再缺项。
  - `index.ts:7` 的指针「构建工厂与 viewBox 约定见 `helper.tsx`」现指向完整清单；且 `helper.tsx` 本轮已进入快照（`manifest-rev6.md:69`，owner = plugin-panel），指针目标可被后续轮次直接复审。
  - diff 实证：`adlo_frontend_src_app_icons_helper.tsx-rev6.diff:5-10` 只新增这两行（`@@ -104,6 +104,8 @@`），其余三段逐字未动，改动面最小。

### 主代理点名复核项（逐句对照实现）

**`makeThin` 的两条新增断言：**

1. **「默认 1.5」→ 成立。** `helper.tsx:41` `export const makeThin = (path: React.ReactNode, strokeWidthValue: number = 1.5): IconComponent`——形参默认值就是 1.5，字面一致。
2. **「与 make() 同为 24 24 viewBox」→ 成立，且是同一份实现而非巧合。** `makeThin` 与 `make` 都走 `iconProps`（`:45` `iconProps(size, restWithoutStrokeWidth)` vs `:38` `iconProps(size, rest)`），而 `iconProps` 在 `:24` 硬编码 `viewBox: '0 0 24 24'`；`makeThin` 只剥离 `strokeWidth`（`:43`），未触碰 viewBox。
3. **「仅把 `strokeWidth` 降到 1.5」→ 成立。** 两者行为差异只有 strokeWidth：`make` 继承 `iconProps` 的 `strokeWidth: 2`（`:27`），`makeThin` 在 spread 之后显式传入 `strokeWidth={strokeWidthValue}`（`:45`，位置在 `{...iconProps(...)}` 之后，故可靠胜出）。其余 `fill: none` / `stroke: currentColor` / round caps / `className` / a11y 完全相同。
4. **「可按图标调」→ 成立且有实例。** 定义处第二个实参即可覆盖：`IconBookmarkStar` = `1`（`actions.tsx:122-129`，第 128 行 `1,`）、`IconResetDefaults` = `1.5`（`:227-238`，第 237 行）、`IconKeyboard` = `1.5`（`:244-256`，第 255 行）。故「默认 1.5」与「可调」两句同时为真，不矛盾。
   - 附带核实：消费者**不能**在渲染时覆盖（`makeThin` 显式剥掉 `rest.strokeWidth`），所以「可按图标调」指的是定义处可调——措辞与实现相符。

**其余三段（本轮未改，顺带复核以免新指针把它升格为真源后仍有错）：**

5. **「标准 stroke 图标使用 make()，viewBox 固定为 '0 0 24 24'」→ 成立。** `make` 只透传 `iconProps`，`iconProps:24` 写死该值。
6. **「填充图标使用 makeFilled()，viewBox 由 SVG 源文件决定」→ 成立。** `:51` 形参 `viewBox: string`、`:58` `viewBox={viewBox}`；实际取值覆盖 `0 0 24 24` / `0 0 16 16` / `0 0 25 24` / `0 0 256 256` / `0 0 15 15` / `0 0 600 600`，确非固定。
7. **「填充 + 描边图标使用 makeFilledStroked()…`strokeWidth` 以 viewBox 单位给出、随 `size` 等比缩放」→ 成立。** `:78-82` 形参 `(viewBox, strokeWidth, path)`，`:92` `strokeWidth={strokeWidth}` 直接作用于 svg；`terminal-pane.tsx:7-11` 用 `'0 0 256 256'` + `4`（256 单位下的 4 ≈ 24 单位下的 0.375→ 视觉加粗），`:70-76` 的注释亦自述「线宽按 viewBox 单位换算」。

**唯一残留（记录不修，非本轮引入，不计需修复）：** 第 1 段的「固定」在语法上可被 `iconProps` 末尾的 `...other` 覆盖（`IconProps` 继承 `React.SVGProps`，`viewBox` 是合法 prop）；但全仓 `<IconX … viewBox=…>` 零命中，故「固定」在使用面为真。属既有措辞，本轮未改该行。

## 新增发现

- 无。

本轮唯一内容改动是 `helper.tsx:107-108` 的两行注释，逐句核对全部通过，且使 `index.ts:7` 的指针从「指向 3/4 清单」变为「指向 4/4 清单」。其余 24 个 scope 文件与 rev5 逐字节相同，其 finding 状态延续 rev5 结论（详见「记录不修」）。

## 记录不修

- **`helper.tsx:106` 的「viewBox 固定」可被 `...other` 覆盖（既有措辞，非本轮引入）**：`iconProps` 把 `...other` 展开在 `viewBox` 之后（`:24` vs `:32`），理论上 `<IconX viewBox="..." />` 可覆盖；实测全仓零消费者这样做（`<IconX … viewBox=…>` 命中 0），故「固定」在使用面成立。不属本轮 diff，且改它需重新措辞三段约定，收益低于风险；若日后确有按图标覆盖 viewBox 的需求，应在 `iconProps` 里移除 `...other` 对 `viewBox` 的放行而非改注释。
- **`makeThin` 的 `strokeWidth` 在渲染时被剥离（信息性记录）**：`:43` `const { strokeWidth: _, ...restWithoutStrokeWidth } = rest;`——消费者无法按渲染覆盖，只能按图标（定义处第二实参）或改工厂默认值。当前注释「可按图标调」已正确表达这一层级差异，无需修改。
- **`visited` / `nextVisited` 环守卫对合法数据不可达（保留，属系统边界校验）**：穷举 700 种 1–4 分类图形守卫命中 0；删除后「自环 / 孤儿提升 / 空子分类」输出逐字节不变；仅「重复 id」的坏持久化数据会被它终止递归。结论与 rev3–rev5 一致，**继续记录不修**；`pluginTreeModel.test.ts:83-91`「self-parented」用例同样不是它的回归锁（自环分类进不了 `topCategories`），renumber 沿用 rev3。
- **`removedNodes` 单次调用无回归锁**：`pluginTreeModel.test.ts:155-175` 只断言 `pluginCount === 1`，退回两次调用仍为 1。rev2-F2 已修且本轮实测未回退（`removedNodesOf` 调用点 = 1），可选加固，不重复计。
- **`IconWorld` 零产品消费方（仅自测 `icons/__tests__/IconWorld.test.tsx:3/7` 引用）**：已由 `icons/index.ts:4-6` 的「未被任何页面引用的图标留在库内…零引用不等于死代码」明文覆盖，且与 `design-system/icons.ts:10-12` 同一取舍；本轮 `index.ts` 头注释把该政策写清后，它不再是无说明的死导出。
- **`IconFileText` 在 `file.tsx:35` 与 `status.tsx:38` 各定义一份**（几何不同）：桶文件 `index.ts:58` 只从 `./file` 导出，`status` 版本仅经深路径 `@icons/status` 被 `BranchGraph.tsx:22` 消费，两份都在用、无误导出。pre-existing，若要收口建议把 `status` 版改名。
- **`.adl-plugin-tree__category-actions` / `.adl-plugin-flat-sentinel` 零规则（测试锚点与命名一致性）**：结论同 rev2–rev5。
- **`PluginSearchMode` 强制透传 `labels.statusRemoved`、`STATUS_CLASS`/`statusLabelOf` 两处重复、4 个零消费类型导出、`pluginsNeedingAction` 保留恒零口径**：结论同 rev2，本轮无相关改动。
- **i18n 零孤儿、`files-panel-core.css` 零 ZERO-EMIT、诊断日志零残留**：复算与 rev3–rev5 相同（85/85 键、153 类全有发出点、本 scope 产品代码零 `console.*`）；后端 `registry.rs` 的 `tracing::warn!` 是正当失败告警，不在本 scope。
- **文档漂移交 P5**：`docs/operations/ui-manual/rightpanel/tools/plugins.md`、`docs/plugin-spec/SPEC.md`、`GLOSSARY.md`、ADR 0045 的说明文本同步；`check:ui-manual` 只校验选择器存在，门禁不会变红。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
