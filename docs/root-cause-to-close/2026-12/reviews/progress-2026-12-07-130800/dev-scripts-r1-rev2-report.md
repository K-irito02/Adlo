## 范围

- scope：dev-scripts
- phase：r1
- rev：2
- 文件：`adlo/scripts/cdp-eval.mjs`（rev2 快照唯一 diff）
- 审查方式：主代理自查（rev1 由子代理审查，本轮为 rev1 finding 的定向确认，未再派子代理）
- 实跑：`node scripts/cdp-eval.mjs --port 9334 --expr "1+1"` → 打印 `2` 并正常退出（连到本工作树 dev Tauri，标题 `Adlo — http://127.0.0.1:5174/`）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1 high 已关闭。** `finally` 里的释放点改为 `dragEnd[0]` / `dragEnd[1]`（`cdp-eval.mjs:282-291`），不再有 `const [, tx]` / `const [, ty]` 那种「都取第二个分量」的写法；`parsePoint`（`:93-103`）统一解析两处坐标，`dragTo` 也改用返回值。
- **F2 medium 已关闭。** `--port` 在 `parseArgs` 里必填（`:77-81`），缺省直接抛错；`main` 连接前 `console.error` 打印目标窗口标题与 URL（`:253`），本轮实跑输出即为证。
- **F3 medium 已关闭。** 成对参数校验在 `:236-241`（`--drag-from` / `--drag-to` 必须同时给、`--eval-after-hover` 依赖 `--hover`）；坐标在进主流程前 `parsePoint`（`:242-244`），`NaN` / 非有限数直接抛错。
- **F4 medium 已关闭。** `connect()` 的 `close` / `error` 都走 `failAll`（`:121-126`、`:147-156`），挂起请求全部拒绝，`finally` 得以执行。
- **F5 low 已关闭。** 注释与实现对齐：`hoverElement` 的 JSDoc 挂在自己的函数上（`:207-213`），无 `--drag-drop end` 之类不存在的参数，「跨过 4px 阈值」措辞已删。

## 新增发现

- **F1 [severity: low] [category: 副作用]（本轮修复引入，已修）**
  - 位置：`adlo/scripts/cdp-eval.mjs:139`
  - 描述：rev1 修复改动 `connect()` 时把 `socket.addEventListener("open", …)` 的收尾 `});` 与 `socket.addEventListener("message", …)` 挤在同一行（`});    socket.addEventListener("message", ...`），语句能跑但破坏格式、也让后续 diff 噪声变大。
  - 证据：diff 快照 `adlo_scripts_cdp-eval.mjs-rev2.diff` 该行；`prettier` 对此文件的既有格式是每条 `addEventListener` 独占一行。
  - 修复：已拆成两行，并实跑确认脚本仍正常工作。

## 记录不修

- `parsePoint` 只接受恰好两个分量；若将来需要 `x,y,modifiers` 之类的扩展再改，当前调用面只有两个参数，无需提前泛化。
- `hoverElement` 用 `DOM.getBoxModel` 取 border 四角均值定位；对旋转 / 变形的元素会偏，但本仓用途是常规树行与按钮，属合理边界。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
