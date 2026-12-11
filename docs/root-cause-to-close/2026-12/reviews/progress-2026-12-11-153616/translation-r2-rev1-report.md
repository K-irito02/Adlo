## 范围

- scope：translation
- phase：r2
- rev：1
- 审阅文件（owner=translation）：`adlo/packages/builtin-plugins/translate/content.mjs`、`adlo/packages/builtin-plugins/translate/content.js`、`adlo/packages/builtin-plugins/translate/content.test.mjs`；只读 `manifest-r2-rev1.md` 中本 rev 的三份 r2-rev1 快照，并只读当前源码做清理复核；未跑测试 / 未启服务 / 未用 git diff-log-show。
- 本轮约束：`containsHan` 行为与 BMP 汉字区间（U+3400–4DBF / U+4E00–9FFF / U+F900–FAFF）已在 R1 作记录不修项，按派发要求不重审；本轮独立做清理扫描（死代码 / 冗余守卫 / 重复注释 / 临时调试日志）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮未关闭 finding：R1 rev2 结论为 0；`containsHan` 注释归位（JSDoc 紧贴 `buildWorkItems`、独立短注释在 `containsHan` 上方）与 verbatim 列表 `"containsHan"` 条目均已确认。r2 rev1 三份 diff 内容与 R1 rev2 相同，未引入回归。

## 新增发现

- 无。清理扫描四个焦点均无「需修复」项，逐项证据见「记录不修」。

## 记录不修（不进主表）

- 死代码：`content.mjs` 的 `export function containsHan` 无外部 import（`content.test.mjs` 未直接 import，verbatim 用例经 `extractFunction` 读源码文本）。但 content.mjs 的纯函数一律 export（`isTranslatableTag` / `hasSkippedAncestor` / `chunkNodes` / `splitIntoBatches` / `splitTextIntoChunks` / `buildWorkItems` / `applyChunkItem`），`containsHan` 沿用同一公开面，且被 `buildWorkItems` 真实调用，属一致模式而非死代码；去掉 export 属风格级可选，不进主表。
- 冗余守卫：`buildWorkItems` 中 `if (!text.trim()) continue;` 与 `if (containsHan(text)) continue;` 判据不同（前者排除纯空白节点，后者排除汉字节点），互不覆盖，非冗余；`chunkNodes` 的空白检查属另一条被单测覆盖的纯 helper，与本改动无关。
- 重复注释：`containsHan` 的 JSDoc 与「en→zh-Hans 单向 / <0xNN> byte piece」两行行内注释在 `content.js` 与 `content.mjs` 逐字重复——这是被 `content.test.mjs` verbatim 用例锁定的「内容脚本不能 import，只能复制」既定模式（content.js 头部注释第 7–8 行明示）；JSDoc 已紧贴 `buildWorkItems`，无 R1 rev1 那种贴错位置的遗留，非失效重复。
- 临时/调试日志：`content.js` 的 `trace()`（第 407–429 行，`[DBG-TR]` 前缀 + `chrome.webview.postMessage` 转发）为既有、被 `apply()` 多处调用的诊断通道，与仓库 debugLogCollector 体系一致；本 rev diff 未新增任何日志语句，非本次引入的临时调试输出。
- `detectSourceLanguage` 仍将含汉字节点计入采样（本 rev 未触碰），R1 rev2 已记录；与 `containsHan` 跳过同属 R1 接受的行为边界，按派发要求不重审。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0
