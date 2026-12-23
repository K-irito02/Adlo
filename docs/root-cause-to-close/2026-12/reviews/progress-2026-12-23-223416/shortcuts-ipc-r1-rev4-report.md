## 范围

- scope：shortcuts-ipc（rev4 完整 diff，15 个归属文件；rev4 实际改动：`keybinds.ts`、`keybinds.test.ts`、`useKeyCapture.test.ts`、`KeybindSettings.tsx`、`KeybindSettings.test.tsx`）
- phase：r1
- rev：4
- 基线：manifest-r1-rev4（`9c700df9aa47f6a8ec9c3bf18a22bad601ad9202`）

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，AltGraph 守卫只在匹配侧生效，录制/搜索捕获仍产生永不触发的绑定）：已关闭。
  - 匹配侧：`keybinds.ts` 的 `isAltGraphEvent` 由 `eventSignatures` 复用，AltGraph 事件返回空签名，`matchesKeybind` / `findMatchingCommand` 均不命中；
  - 录制侧：`recordKeybind` 在 `isModifier(key) || isAltGraphEvent(event)` 时返回 `null`（`MODIFIER_KEYS` 含 `AltGraph`），`useKeyCapture` 经 `kb === null` 提前返回，不调用 `onRecord` / `onReserved`，不再录入 `mod+alt+…`；
  - 搜索捕获侧：`KeybindSettings.tsx` 捕获监听在 Esc/record 前跳过 `isAltGraphEvent || isComposing || keyCode === 229`，不写预览/查询；
  - 删除性推演：删除 `recordKeybind` 的 AltGraph 守卫时 `keybinds.test.ts` 的 `recordKeybind(altGrC)` 断言与 `useKeyCapture.test.ts` 的 `onRecord` 未调用断言变红；删除 `eventSignatures` 守卫时 `mod+alt+c/f` 负例变红；删除搜索捕获 AltGraph 跳过时 `KeybindSettings.test.tsx` 的 `search.value === ''` 断言变红（会落入 `modifierParts` 预览分支）；
  - 注释/标题/断言一致：`isAltGraphEvent` 与 `eventSignatures` 注释限定「不作为应用快捷键匹配或录制」与实现一致；新增三例标题与断言一一对应，无绝对化措辞。

## 新增发现

- 无。录制（`recordKeybind`）、匹配（`eventSignatures`/`matchesKeybind`/`useKeyboardShortcuts`）、搜索捕获三处 AltGraph 契约一致，无新回归。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
