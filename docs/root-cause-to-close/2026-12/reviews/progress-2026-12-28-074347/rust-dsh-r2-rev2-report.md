## 范围

- scope：rust-dsh
- phase：r2
- rev：2
- 审查文件：`adlo/crates/webapp-host/src/lib.rs`、`adlo/crates/harness-version/src/lib.rs`（完整快照复审；本轮增量仅 harness-version 注释与 localAuthPorts 注释，webapp-host 与 rev1 相同）

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 已关闭：`adlo/crates/harness-version/src/lib.rs:859-862` 的 `is_dsh_http_response` 注释已改为如实措辞——2xx 以正文子串匹配 `DeepSeek Harness`（不校验 `<title>` 位置、非精确相等），并明确「正文含该串的普通页面会被误判」；不再出现「精确标题串」「误判已消除」。实现（`:863-866`）未改动，注释与行为逐句一致。
- F2 已关闭：`adlo/frontend/src/app/features/browser/browser-landing/localAuthPorts.ts:15-16` 扩展步骤已改为「在 `webapp-host` 新增 marker 常量并扩展 `is_auth_required_body`（当前仅匹配 dsh 0.2.3+ host gate 标题 + token 提示）」，不再提「匹配表」；全仓代码 grep 确认无「匹配表 / 精确标题串 / 误判普通页面」残留。该文件属 frontend-dsh scope，此处仅只读核对。

## 新增发现

- 无。本轮增量仅两处注释修改，未引入回归或契约错误。复核记录：
  - `webapp-host`：`DSH_AUTH_REQUIRED_TITLE` / `DSH_AUTH_REQUIRED_TOKEN_HINT` 为私有常量，`is_auth_required_body` 仍由 `harness-version` 跨 crate 消费；旧 `DSH_AUTH_REQUIRED_BODY` 已无代码引用（仅 P5 文档与两处负例测试字符串保留）。注释（`lib.rs:25-35`）准确描述「标题 + token 提示同时出现」的双条件；单测 `is_auth_required_body_matches_known_fingerprints` 的标题-only 负例与旧文案负例在删改修复后会变红。
  - `harness-version`：`dsh_response_fingerprint` 单测覆盖 401 新指纹正例（锁住委托 `is_auth_required_body`）、旧 401 文案负例（锁住不兼容旧版）、200 正/负例与 404 负例；无新增 `pub` / 死代码 / 冗余守卫 / 新增诊断日志 / 错误帧变更。
  - `localAuthPorts.ts` 注释其余描述（端口查表启发式分流、后端 401 指纹与 stdout marker）与实现及 `webapp-host` 一致。

## 记录不修

- P5 台账：docs/superpowers/specs/2026-10-20-dsh-version-source-design.md:72（仍写旧 401 指纹 `dsh web authentication required`）→ P5 同步为当前 DSH 0.2.3+ host gate 指纹（已在进度文件 P5 待办台账）
- P5 台账：docs/superpowers/plans/2026-10-20-dsh-version-source.md:214（旧 401 指纹断言 `is_dsh_http_response(401, "dsh web authentication required; reopen the URL")`）→ P5 同步为当前 host gate 指纹或标注为历史计划文本（已在进度文件 P5 待办台账）
- P5 台账：docs/knowledge-base/tauri-backend/dsh-authenticated-url-and-version-catalog-2026-10-19.md:4,16（旧 401 指纹描述）→ P5 同步为当前 host gate 指纹并删除旧版兼容描述（已在进度文件 P5 待办台账）

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0。
