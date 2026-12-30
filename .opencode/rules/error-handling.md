---
description: 错误处理、加载状态与前后端统一动作模式（AppError 体系）
alwaysApply: true
---

# 错误处理与加载状态规范

## 服务端错误

- 每个 crate 的错误通过 `adl-errors::AppError` 枚举统一；禁止在跨边界 `Result<_, String>` 中使用裸字符串，使用 `AppError` 变体
- 错误消息对用户友好，包含足够的上下文供调试；编码与界面翻译分离（Rune 侧按错误码/结构化字段本地化）
- HTTP/WS 端点返回 `Result<T, AppError>`；禁止在后端 panic 而不返回结构化错误
- 关键错误记录在后端日志：`tracing::error!` 或 `tracing::warn!`

## Rune 客户端错误

- 经 `transport.rs` 统一解析服务端错误并转为结构化结果；动态错误文本走 `dynamic_text`，静态提示走 i18n 词表
- 禁止静默吞下请求错误（无错误记录或用户反馈）；错误提示只在活跃错误状态下可见
- 不在视图层直接暴露密钥、原始 SQL 或未脱敏的内部路径/令牌

## 加载状态与异步操作

- 每个请求/后台操作必须有显式的进行中、成功与失败状态；`Latest`/队列结果写回前验证请求代际，取消或过期的响应不得覆盖新状态
- 声明了 loading/busy 字段的必须在所有出口（成功/失败/取消）复位，禁止声明却从不置位的死状态
- 动态数据走 `dynamic_text`；静态文案与按钮标签走 i18n 词表与模板

## 端点与线协议契约一致性

- 新增/修改端点时必须同步：Rust 类型（`serde`）→ `adl-server` handler/路由 → `rune-app/src/transport.rs`（或领域客户端）→ `model.rs` 解析 → Rune 消费 → 测试
- CEF 浏览器引擎线协议变化须同步 `browser-engine/src/wire/`、`engine_state.rs`/`cef_runtime.rs` 与 `rune-app/src/browser.rs`，并更新协议测试
- 返回形状、错误结构与能力位保持单一真源，不引入第二套平行协议

## 禁止项

- 禁止 Promise/异步链中缺少错误处理；禁止空 `catch {}` 静默吞错
- 禁止把可恢复失败伪装成成功（Web 降级路径必须返回可理解结果）
- 禁止在测试中通过裁剪真实形状掩盖断链
