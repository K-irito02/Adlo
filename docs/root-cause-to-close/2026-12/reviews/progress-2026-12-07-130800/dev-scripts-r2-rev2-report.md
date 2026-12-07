## 范围

- scope：dev-scripts
- phase：r2
- rev：2
- 文件：`adlo/scripts/cdp-eval.mjs`
- 实跑：`--expr "1+1"` → `2` 正常退出；`--drag-to "800,"` / `--drag-from ",10"` → 明确报「component must not be empty」；`--expr` + `--file` 同给 → 报「give either … not both」；`--timeout abc` → 报「must be a positive integer」。无后台进程残留。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **R1 F1（释放坐标 `(y,y)`）：已关闭。** `dragEnd[0]` / `dragEnd[1]`，`parsePoint` 只解析一次。
- **R1 F2（端口必填 + owner 校验）：已关闭。** `--port` 必填；`findPage` 改为优先匹配 dev server 页面（`127.0.0.1` / `localhost` 的 http 页面），找不到才回落首个 page 并打印 `warning:`；连接前仍打印目标窗口标题与 URL。
- **R1 F3（成对参数与 NaN 校验）：已关闭。** 成对参数校验保留；`parsePoint` 新增空分量拒绝；`--timeout` 改为 `Number.isInteger && > 0` 校验；`--file` 与 `--expr` 互斥。
- **R1 F4（close/error 拒绝挂起请求）：已关闭。** `close` / `error` → `failAll` 保留，并新增 `send()` 的请求超时（`setTimeout` + `clearTimeout`，默认 30000ms，可用 `--timeout` 调整）——页面卡死时 `await` 必落定、`finally` 必执行、`mouseReleased` 会补发。
- **R1 F5（注释与实现对齐）：已关闭。** `hoverElement` JSDoc 在自己函数上；两处 `addEventListener` 已拆行（`prettier --check` 通过）；`dragTo` 注释改为「正常与抛错路径由 `finally` 兜底；挂起路径靠 `send` 超时」。

## 新增发现

### F1 [severity: medium] [category: 副作用]（已修）

- 位置：`adlo/scripts/cdp-eval.mjs` 的 `connect()` / `send()`
- 描述：`send()` 返回的 Promise 只在收到同 id 回包或 socket close/error 时落定。渲染进程卡死（`Runtime.evaluate` 永不回包）时 `await` 永挂，`finally` 不执行，`client.close()` 与 `mouseReleased` 都不跑。
- 证据：假 CDP 端点在收到 `Runtime.evaluate` 后不回包，进程 4 秒后仍在运行；服务端只收到 `mousePressed` + 6×`mouseMoved`，无 `mouseReleased`。
- **已修复**：`send()` 每个请求都挂 `setTimeout` 超时（默认取 `options.timeout`），超时即 reject，`finally` 得以执行。

### F2 [severity: medium] [category: 正确性]（已修）

- 位置：`adlo/scripts/cdp-eval.mjs` 的 `parsePoint`
- 描述：注释声明「空串当 0 会被拦下」，但实现只校验 `parts.length === 2` 与 `Number.isFinite`；`Number('')` 是 0 且 finite，`--drag-to "800,"` 会静默得到 `[800, 0]`。
- **已修复**：每个分量先判空再转数，空分量抛「point component must not be empty」；实跑两条空分量用例均已报错。

### F3 [severity: medium] [category: 正确性]（已修）

- 位置：`adlo/scripts/cdp-eval.mjs` 的 `findPage`
- 描述：只排除 `chrome-extension:` 并取首个 page；插件面板 / PDF 预览同为 `type: "page"`，谁先出现选谁，表达式于是在子 webview 里执行（表现为「插件清单为空」）。
- **已修复**：优先匹配 dev server 页面（`127.0.0.1` / `localhost` 的 http URL），找不到才回落首个 page 并打印 fallback 警告。

### F4 [severity: medium] [category: 正确性]（已修）

- 位置：`adlo/scripts/cdp-eval.mjs` 的 `parseArgs` / `main`
- 描述：`--file` + `--expr` 同给时后者被静默丢弃；`--timeout abc` 得到 `NaN`，`Date.now() < NaN` 恒假，`--wait-for` 一轮都不等。
- **已修复**：`--file` 与 `--expr` 互斥（显式报错）；`--timeout` 用 `Number.isInteger && > 0` 校验并回显非法值。两条均实跑确认。

## 记录不修

- `finally` 在 `dragEnd` 存在但 `dragTo` 未执行时仍补一次 `mouseReleased`：多发一个无配对 release，WebView2 当落空释放，不改变状态。
- `--hover` + `--eval-after-hover` 仍要求额外给 `--expr`/`--file`：报错明确、不产生错误结果，属易用性。
- 无 `cdp-eval.test.mjs`：脚本未导出函数；若后续导出 `parseArgs` / `parsePoint` / `findPage` 可顺带补用例。
- 顶部「`ui-probe.mjs` 只能验证静态页面」措辞偏强但方向正确。

## 结论

- 需修复项：0（F1–F4 已于本轮修复）
- critical/high/medium/low：各 0 / 0 / 0 / 0
