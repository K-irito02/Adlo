## 范围

- scope：harness-version-ui
- phase：r1
- rev：5
- 本轮清单：`.review-diffs/manifest-r1-rev5.md`（base `9c7f8d6f351e6db0b1086a8b92271ef54db6a4eb`），只审本 scope 归属的 6 个文件：`HarnessVersionCard.structure.test.tsx`、`harnessVersionBridge.ts`、`useHarnessVersionChannelMenu.ts`、`RowErrorNote.tsx`、`harness-version.test.ts`、`harness-version.css`。
- rev5 相对 rev4 的唯一改动在测试文件注释：`structure.test.tsx:286-287` 把「撤销锚点回退 / 删掉 observe(anchor) 时本断言变红」拆成「删掉 observe(anchor) 时本断言变红」+「『撤销锚点回退』由下一个用例保护——本用例 fixture 含稳定尺子，退回 stable-only 仍绿」。其余 5 个文件的 rev4/rev5 diff 内容逐字节相同（SHA256 一致），无代码/断言改动。
- 只读上下文（非本 scope 归属）：`useHarnessVersionChannelMenu.ts:157-170` 的锚点链（stable 两个 ref → prerelease 两个 ref → `closest('.adl-settings-panel')` → `documentElement`）、`sub-components/ChannelRow.tsx:459-465`、`HarnessVersionCard.tsx:447-451`（尺子挂在面板内）。
- 未实跑测试与门禁（仅静态 + 删除性推演）。未启动 dev server / 浏览器 / headless Chrome，未占用端口，未留下后台进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（rev4 low：注释与本断言的删除性推演不符）→ 已关闭。** `structure.test.tsx:286` 现为「观测锚点必须是设置面板本身：删掉 observe(anchor) 时本断言变红。」`structure.test.tsx:287` 另起一行说明「『撤销锚点回退』由下一个用例保护——本用例 fixture 含稳定尺子，退回 stable-only 仍绿。」
  - 断言敏感面核对（与注释逐句一致）：
    - 「删掉 observe(anchor) 时本断言变红」成立：`structure.test.tsx:288-291` 的 `observedPanel` 汇总 `CapturingResizeObserver.all` 中任一所观察目标等于新建 `panel`；删除 `useHarnessVersionChannelMenu.ts:168` 的 `observer.observe(anchor)` 后所有实例 `observed` 为空，`observedPanel` 为 `false` → 断言变红。`panel` 是 `document.body` 下新挂的 `div.adl-settings-panel`（`:48-53`），不会与 `documentElement` 混同。
    - 「本用例 fixture 含稳定尺子，退回 stable-only 仍绿」成立：本用例用默认 `dshBridge()`，即 `CATALOG.stable` 三个版本（`:40-52`）且 `installed` 非空（`:29-31`），`stableInfos` 非空 → `ChannelRow` 渲染 stable picker sizer → 退回 stable-only 链仍命中面板，`observedPanel` 保持 `true`、宽度断言仍写入 `208px`（`:312-314`），即退回该分支本用例不会变红。
    - 「由下一个用例保护」成立：紧随其后的用例是「只有预发布版本时，重测锚点仍落在设置面板上」（`:320-358`），其 fixture 置 `stable: []` / `installed: []` / `currentSelected: null` / `latestStable: null`（`:331-344`），稳定尺子不存在，退回 stable-only 链只能落 `documentElement` → `:351-354` 变红，确为该回退的唯一保护。
  - 结论：注释不再把「意图」写成「事实」，也不再把 stable-only 回退的删除性推演错记到本断言上；措辞与断言实际敏感面一致，未引入新的绝对断言。

## 新增发现

- 无。rev5 仅改注释措辞；同 scope 其余 5 个文件 diff 与 rev4 完全一致（无回归面）。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
