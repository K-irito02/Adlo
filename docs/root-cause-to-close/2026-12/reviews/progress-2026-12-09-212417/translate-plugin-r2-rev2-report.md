## 范围

- scope：translate-plugin
- phase：r2
- rev：2
- 审查文件（本 scope owner）：
  - `adlo/packages/builtin-plugins/translate/content.js`
  - `adlo/packages/builtin-plugins/translate/content.mjs`
  - `adlo/packages/builtin-plugins/translate/content.test.mjs`
  - `adlo/packages/builtin-plugins/translate/panel/index.html`
- 只读上下文（核对宿主协议/错误文案，不在本 scope 产出 finding）：`adlo/crates/browser/src/webview2_postmessage.rs`、`adlo/src-tauri/src/webview_event_bridge.rs`
- 收敛范围：只核对 rev1 主表 F1（`"unavailable"` 三态注释与 `break` 注释的可达路径）是否关闭，以及本次修复是否引入回归 / 契约错误；不新增清理建议。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 已关闭。
  - 三态注释（`content.js:527-532`）现写 `"unavailable"`（宿主传输层在调用期间变为不可用，调用方可转端侧回退）。与实现相符：`hostTranslate` 仅在 `canUseHost()` 为假时返回 `null`（`content.js:496-497`），`applyViaHost` 据此返回 `"unavailable"`（`:553`）；宿主调用失败（含缺模型）走 `catch` 返回 `"error"`（`:540-551`），不会变成 `null`。不再声称「宿主明确没有引擎」。
  - 错误来源核对：`translate_via_server` 对 `/translate/run` 的非 ok 响应返回服务端文案（`webview_event_bridge.rs:203-209`），经 `reply_script` 以 `ok: false` + `error` 回填（`webview2_postmessage.rs:320-337`），页面 `onHostReply` reject 后进入 `catch`，与「失败 → `"error"`」一致。
  - `break` 注释（`content.js:596-597`）已删去「浏览器预览」这一伪可达路径，改为「防御分支；浏览器预览在外层就已跳过宿主路径」。`apply()` 外层 `if (canUseHost())`（`:584`）在浏览器预览下为假，整段宿主分支被跳过，与注释相符。
  - 「跳出，走下面的端侧 API 路径」：该分支唯一可设想入口是首批（`index === 0`），`break` 后确实落到端侧路径（`:612`）；若在后续批次触发（`index > 0`）会先报「完成」返回（`:606-609`），但 `chrome.webview` 是页面生命周期内的注入对象、不会在运行中消失，该分支实际不可达且注释已标注「防御分支」，不构成可达路径的事实错误。
  - `"ok"`（已回填）与 `"error"`（调用方停止后续批次、避免偏移错位）与 `apply` 的 `handled === "error" → return`（`:601`）、成功 `index += batch.length`（`:602`）一致；token 失效时返回 `"ok"` 的分支由调用方紧随的 `if (token !== runId) return;`（`:595`）丢弃，不落回填。
  - `content.test.mjs:279-287` 仍以文本断言锁住 `return "unavailable"` 与 `if (handled === "error") return;`，与 rev1「本轮只改注释、不删状态」的处理一致。

## 新增发现

- 无。本轮 rev2 只改注释、不改行为；被改注释与 `canUseHost` / `hostTranslate` / `apply` 的实际分支逐句相符，未发现本次修复引入的回归或契约错误。`content.mjs` / `panel/index.html` 本轮无 rev2 改动，R2 rev1 已零问题，不重复开项。

## 记录不修

- `"unavailable"` 第三态与对应 `break` 仍是不可达的防御分支（rev1 已给出「收敛死代码」备选，主代理选择只修注释）；`content.test.mjs:285` 的文本断言随之保留，属预期。
- `panel/index.html` 中 `--adl-compat-fg` 的混合推导注释（暗色 62% + 38% ≈ `#6691c6`）为既有内容，本轮未改，R2 rev1 亦未列问题。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
