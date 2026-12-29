## 范围

- scope：migration
- phase：r1
- rev：8
- 基线：merge-base `5537c38`..HEAD；仅静态阅读源码与测试，未运行测试套件、未启动 dev/浏览器进程，未使用端口。
- 说明：对比 `state-r1-rev7.json` 与 `state-r1-rev8.json`，本 rev 相对 rev7 的代码改动仅涉及 `adlo/browser-engine/src/cef_runtime.rs` 与 `adlo/rune-app/src/i18n.rs`（另含进度文档，不在审查范围）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- rev7 F1（`translate_status` 完整状态被短前缀抢先命中，en-US 输出中英混杂且用例未测 `translate_status`）：**已关闭**。`translate_status` 的前缀列表把完整串 `引擎未连接，无法导航` 排在 `引擎未连接，无法` 之前（`adlo/rune-app/src/i18n.rs:285-286`），命中后只翻译该前缀且剩余为空，经 `EN_REPLACE` 长串优先得到 `Engine not connected; cannot navigate`；新增确定性用例直接调用 `translate_status(Lang::EnUs, "引擎未连接，无法导航")` 与 `translate_status(Lang::EnUs, "引擎未连接，无法")`（`i18n.rs:358-365`）。删掉长前缀条目会回落到短前缀并残留中文 `导航`，断言必红；`translate` 侧两条断言与 `browser.rs:504`、`lib.rs:1041` 渲染路径一致。
- rev7 F2（OpenTab 元数据准备未从 `CefSession::handle_line` 公共入口验证，旧 tab 关闭分支与 generation 清理缺断言）：**已关闭**。生产分支 `handle_line` 的 `HostMsg::OpenTab` 先调用 `prepare_open_tab_meta`（`adlo/browser-engine/src/cef_runtime.rs:1376-1390`），helper 删除旧 generation、调用 `tabs.close_tab(tab_id)` 清旧 tab/viewport 后再写新 viewport（`1178-1188`）；用例经 `CefSession::handle_line` 发送 open_tab，断言 `viewport_bounds == (1024,768,1.5)`、`close_tab_calls == 1` 且 `tab_generations` 不含旧 generation（`1821-1829`）。删除 `handle_line` 的 helper 调用或 helper 内任一 delete/close 步骤都会分别让 generation 残留、viewport 缺失或 `close_tab_calls` 为 0 而变红；`create_offscreen_browser_with_downloads` 的 `CEF_ACTIVE` 守卫（`640-642`，仅在 `CefRuntime::initialize` 成功后置真、`Drop` 置假，`225-238`）确保 runtime 未激活时测试中的 `open_tab` 不会调用 CEF（`create_offscreen_browser_sync`），同时 helper 的元数据准备仍被真实执行。旧 tab 处理已改为无条件 `close_tab`（不再有无法触发的 `contains_tab` 分支），计数断言可直接锁住该调用。

## 新增发现

- 无。本 rev 两处增量改动未引入正确性回归或契约错误：`translate_status` 在 zh-CN 下前缀命中后返回原文，en-US 下完整串与短前缀均有确定性断言；`prepare_open_tab_meta` 先清 generation 再关旧 tab 再设 viewport，避免旧 Closed 事件与 `open_tab` 内部 `close_tab` 清除新 viewport。

## 记录不修

- 本轮未运行测试套件或 dev server，未启动任何进程/端口，仅静态阅读与删改推演。
- `cef_runtime.rs:995-997` 的 `close_tab_calls()` 目前只被本文件测试消费；它位于 binary crate 的测试可观测接缝，且 `cef_runtime.rs` 已带 `#![allow(dead_code)]`，不构成行为缺陷，保留为测试观测入口。
- 文档/治理文件（进度、CONTEXT、GLOSSARY、ADR 等）按审查范围留给 P5 同步，无新增 P5 台账项。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0。
