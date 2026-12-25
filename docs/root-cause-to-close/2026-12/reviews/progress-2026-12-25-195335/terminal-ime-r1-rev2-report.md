## 范围

- scope：terminal-ime
- phase：r1
- rev：2

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（选区/搜索叠加层未随预编辑右移）：已关闭。`terminalRendererTypes.ts:160-184` 新增 `shiftRangeForPreedit`，把选区区间/搜索匹配/当前匹配/后端 `row.selection` 区间按 `col + columns` 右移并裁剪到行尾；`terminalCanvas2dRenderer.ts:119-173` 与 `terminalWebglRenderer.ts:542-599` 的叠加层绘制（selection / search.matches / search.current / row.selection，两渲染器各 4 处）全部经该函数转换；逐格 `x` 循环改用移位后的 `cells` 与 `cells.length`。新增用例 `terminalRenderer.test.ts:888`「shifts selection and search overlays with the IME preedit row in both renderers」在 Canvas2D（fillRect x=6cw/宽 2cw、且 x=3cw 无叠加）与 WebGL（solid quad x=6cw/宽 2cw、且 x=3cw 无）两侧断言；Canvas 负向断言还能抓到 `row.selection` 未移位时逐格 1cw `#00f` 填充（x=3cw）。
- F2（回归覆盖缺口）：已关闭。（1）`terminalRenderer.test.ts:761` 用非默认背景（绿/红）断言 Canvas `fillRect` 与 WebGL solid quad 随预编辑从 x=2cw/3cw 右移到 5cw/6cw，且原列不存在；（2）同一用例用 `cols=6, col=4, columns=3` 断言尾部裁剪后仅 `abcd` 被绘制、不含 `e/f`，WebGL 额外断言所有 textured quad 起点 `< 6*cellWidth`；（3）`terminalRenderer.test.ts:662` 对 `abXYZ` 预编辑用 `prepareFrameTiles` 后的栅格化记录断言 `abXYZ` 不被整段栅格化、`ab`/`XYZ` 各恰好 1 次（若预打包忽略 preedit，主循环补栅格化会多出记录而变红）。删除性推演：回退背景循环/预打包的 `preedit` 传参或 `resolveRenderRowCells` 的尾部截断，对应用例均会变红，与 `tests-ack-r1-rev2.md` 记录一致。
- 未运行测试套件（依据删除性推演与 rev2 ack 记录）；未修改源码。

## 新增发现

- 无。

## 记录不修

- 可选测试加固（非需修复）：`terminalRenderer.test.ts` 的选区用例中，`hasOverlayQuad` 限定了 `w ≈ 2*cellWidth`，因此 WebGL 侧只靠该 helper 无法抓到 `terminalWebglRenderer.ts:599` 单行 `row.selection` 未移位产生的 1cw 逐格 quad；Canvas 侧负向断言与共用 `shiftRangeForPreedit` 已覆盖该逻辑，本轮不要求补断言。
- 可选简化（非需修复）：`terminalRendererTypes.ts:154-156` 的 `while (shifted.length < cells.length)` 在合法 `col/columns` 下恒不进入（前两段循环总长度已等于 `cells.length`），属防御性填充。
- P5 文档：`docs/root-cause-to-close/2026-12/progress-2026-12-25-195335.md:21` 仍写“真实桌面 WebView2 中文输入法验证待执行”、P4 节仍只记录 rev1、P5 待办台账 `F1` 行未填写；按文档不在 R1/R2 范围留 P5 同步。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0

<!-- 返回前运行：pnpm --dir adlo run review:report -- check <本文件>（退出码 0 才算完成） -->
