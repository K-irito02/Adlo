## 范围

- scope：terminal-ui
- phase：r2
- rev：2
- 审查对象：manifest `Scope ownership` 归属 terminal-ui 的 16 个文件（TerminalView、terminalInput、terminalCursor、terminalGlyphWidth、terminalGlyphGeometry、terminalBlockGlyphs、terminalBoxDrawingGlyphs、terminalCursorGeometry、terminalFont、terminalRendererTypes、terminalCanvas2dRenderer、terminalWebglRenderer、terminalRenderer.test.ts、TerminalView.test.tsx、terminalInput.test.ts、terminalCursor.test.ts）；其他 scope（rust / shortcuts-ipc / docs）仅作只读上下文。
- 约束遵守：只读当前源码与 `.review-diffs/*-r2-rev2.diff`（并对照 rev1 快照确认本轮改动范围）；未运行 `git diff/log/show`，未修改源码/配置/测试；未运行测试套件，未启动 dev server/浏览器（端口：无）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（未使用 `GeometricGlyphRect` 类型导出与测试 `FakeWebgl2.LINEAR`）— 已关闭：`terminalGlyphGeometry.ts:1-24` 已删除类型重导出，全 `adlo/frontend/src` 检索 `GeometricGlyphRect` 零命中；`terminalRenderer.test.ts` 的 `FakeWebgl2` 已改为 `NEAREST = 0x2600` 且测试内不再出现 `LINEAR`，图集过滤断言读取 `gl.NEAREST`。`terminalWebglRenderer.ts:828-829` 保留的 `LINEAR` 用于图片纹理而非字形图集，属原有正确行为。
- F2（`terminalInput` 不可达 `NumLock`/`ControlRight`/`AltRight` 分支与 `hasUnicodeChar` 冗余条件）— 已关闭：`terminalInput.ts:62-81` 的 `EXTENDED_KEY_NAMES` 已移除 `NumLock`，`isExtendedKey` 已移除 `ControlRight`/`AltRight`；剩余分支均可达（方向键/编辑键经 `SPECIAL_KEY_NAMES`，`NumpadEnter` 经 `key='Enter'`，`NumpadDivide` 经 `key='/'`）。`terminalInput.ts:92` 简化为 `printable && !event.altKey`，唯一调用点 `:138` 传入的 `isPrintable` 已保证 `key.length === 1`，行为不变；现有 `terminalInput.test.ts` 的无 keyCode 门控与可打印/修饰键断言继续覆盖。
- F3（两渲染器重复 `isGeometricGlyphText` 闸门、三处 `glyphScaleX` 兜底、`masks` 每次重建与不可达 `mask === undefined`）— 已关闭：Canvas2D `:178-184` 与 WebGL 主循环 `:605-611` 已直接调用 `geometricGlyphRects`（Canvas2D 移除了不再使用的 `isGeometricGlyphText` import；WebGL 仅在 `prepareFrameTiles:174` 保留用于跳过几何字符预栅格化，属必要用途）；`normalizeGlyphScaleX` 收敛于 `terminalFont.ts:130-132`，由 Canvas2D `:92`、`:382` 与 WebGL `:91` 共用，渲染器内已无内联兜底；`terminalBlockGlyphs.ts:27-38` 将象限掩码提升为模块常量 `QUADRANT_MASKS`，`default` 分支删除了不可达的 `mask === undefined` 返回，`switch` 已覆盖 0x2580..0x2595、`isBlockElementText` 限定 0x2580..0x259F，剩余码位 0x2596..0x259F 与 10 项掩码一一对应，行为无变化。

## 新增发现

- 无。本轮为纯清理/去重（死导出与常量、不可达分支、重复守卫收敛、模块常量提升），逐文件核对无行为回归：`normalizeGlyphScaleX` 与原内联判定对 number 输入等价；`geometricGlyphRects` 的分发谓词与 `isGeometricGlyphText` 同源且两渲染器所需判断一致；新增/调整的注释与实现相符，未引入新的失效文案或死代码。R2 rev1 的「记录不修」项保持不变，本轮改动不改变其成立条件。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
