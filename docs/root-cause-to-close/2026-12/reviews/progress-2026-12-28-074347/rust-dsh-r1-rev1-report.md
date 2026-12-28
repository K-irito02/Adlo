## 范围

- scope：rust-dsh
- phase：r1
- rev：1
- 审查文件：`adlo/crates/webapp-host/src/lib.rs`、`adlo/crates/harness-version/src/lib.rs`

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

- 无。
- 核对记录（Spec）：需求真源要求 `webapp-host::is_auth_required_body` 只匹配 DSH 0.2.3+ host gate（标题 `Connect to this Host` + 登录提示 `Enter a login token or link`），不再兼容旧版文案。实现改为两个私有常量 + 与条件；`harness-version::is_dsh_http_response` 经 `adl_webapp_host::is_auth_required_body` 委托，语义一致；两处用例均覆盖新正文命中、仅标题不命中、旧文案不命中，删改任一处修复都会变红。`DSH_AUTH_REQUIRED_BODY` 已无代码引用，移除符合未发布阶段不留旧导出。
- 核对记录（Standards）：无新增 `pub`；改动注释与实现一致；本轮两文件无 i18n / 双端 / IPC / 异步状态 / session-keyed 容器相关变更。

## 记录不修

- P5 台账：docs/knowledge-base/tauri-backend/dsh-authenticated-url-and-version-catalog-2026-10-19.md（仍记载旧 401 指纹 `dsh web authentication required`）→ 同步为 DSH 0.2.3+ host gate（标题 + token 登录提示）并删除旧版兼容描述
- P5 台账：docs/superpowers/specs/2026-10-20-dsh-version-source-design.md（第 72 行旧 401 指纹）→ 同步为当前 401 指纹（如属历史冻结文档则在 P5 标注）
- 既有非本轮问题：`adlo/crates/harness-version/src/lib.rs:860` 注释称「2xx 要求精确标题串」，实际实现为 `body.contains("DeepSeek Harness")`（子串匹配）；该注释本轮未改动，是否顺手修正由主代理决定，不计入本轮需修复项。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
