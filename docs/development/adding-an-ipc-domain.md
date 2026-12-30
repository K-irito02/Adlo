# 新增 IPC / 领域端点

按功能从后端到界面接线；共享形状和规则归 [规则表](../../RULES.md)（`rust-server-handler-recipe-pattern.md`、`serde-default-rename-all-convention.md`、`tagged-enum-camelcase-serde-pattern.md` 等）与 [工程约束](constraints.md)。本清单用 `env`、`storage`、媒体预览与媒体会话作不同策略的入口，实际类型以现有代码为准。

## 后端与接口

- [ ] 业务放独立领域 crate，由 handler 做解析/状态/错误映射。启动服务端时注册模块、路由与所需共享状态（含测试初始化），不把业务塞进壳层。加接口前确认是共享业务 HTTP/WS 还是桌面独有系统动作；桌面独有动作也必须收口为类型化端点或辅助进程边界。
- [ ] 在 `crates/kernel` 或对应域 crate 定义请求/响应类型（`#[derive(Serialize, Deserialize)]`，跨 IPC 类型带 `#[serde(default)]` / `rename_all`）；错误经 `AppError` 编码，与界面翻译分开。跨 Rust 边界保持同一套类型/JSON 形状。
- [ ] 在 `crates/server/src/handlers/<domain>.rs` 实现，返回 `Result<T, AppError>`；在 `crates/server/src/router.rs` 注册路由。媒体读取用**按需流/受控 URL 并支持 Range**，不要把整份文件换回 base64 同步 IPC。
- [ ] 在 `adlo/rune-app/src/transport.rs`（或对应域客户端）增加类型化调用；桌面与 wasm32 共用调用形状，Web 端无能力时返回可理解的降级结果，不以“只看旧 UI 路径”忽略可用性。浏览器引擎等独立 sidecar 的线协议变化须同步 `browser-engine/src/wire/` 与 Rune 消费端。

| 策略 | 形状要求 |
| --- | --- |
| 桌面 / Web 共用 HTTP | 业务域统一走 `adl-server` 真实端点；两端共用同一形状，不另设平行私有路径 |
| 桌面专属能力 | 返回 `supported: false` 或明确错误并降级；例如系统媒体会话、CEF 浏览器、PDF 光栅化在 Web 端明确提示不可用，不伪造成功 |
| 本地 sidecar | 本地 socket / stdin-stdout 线协议有版本化握手与能力位；能力位不得宣称不存在的帧/权限路径 |

## 从状态到用户反馈

- [ ] 只有跨视图共享的内容进 `rune-app/src/lib.rs` 的 `State` 与对应域模块；局部 UI 状态留模块内。后台请求经 `Latest`/队列驱动，更新后触发重渲染；读取/取消/错误使用所属域状态与代际。会话文件/偏好经服务端数据根或 `/app/preferences` 持久化，不引入独立前端存储层。
- [ ] 在 `rune-app/src/<domain>.rs` / `<domain>_ui.rs` 实现；特权通过 `transport.rs` 而非直接依赖后端 crate。动态平台分支只限规则批准的降级点。按钮的进行中/禁用态、空态、键盘、主题和双端表现一起实现。
- [ ] 新增设置组时，在 `settings_ui.rs` 同步导航/设置视图注册、重置清单与索引锚点，确保“恢复默认”、只读来源和页内搜索看到的是同一组；环境/浏览器/终端等组沿用现有 `SETTINGS_GROUPS` 与搜索索引。
- [ ] 新域用中英成对词典（`rune-app/i18n/catalog.json`）并用 `gen-rune-i18n.mjs` 重新生成 `i18n_catalog.rs`；静态文案用 `text`/`raw_text`，动态数据用 `dynamic_text`。运行 `check-rune-i18n` 与 `gen-rune-i18n --check`；增加语言时同步 `Lang` 与格式化能力。

## 变更现有共享形状与测试

- [ ] 对已有 DTO（如 `AppInfo`）新增字段时，要追踪 Rust 类型和序列化断言、内核构造/服务端填充、Rune `model.rs` 解析、桌面与 Web 消费及测试夹具。字段缺失的 case 仍验证真实形状。
- [ ] 后端测试覆盖非法载荷、缺参/权限、成功路径；Rune 模型解析测试确认同一 JSON 形状；组件/无头场景测试断言行为与失败路径。参照 [Rust 测试模式](../analysis/adlo/patterns/testing.md)。
- [ ] 跑定向测试，再验证受影响的真实应用入口（必要时 `pnpm --dir adlo run e2e:rune`）；最终按 [质量门禁](../../.agents/rules/quality-gates.md) 收口。常见漏项：类型声明了却未汇集/挂载、路由有端点但 Rune transport 未接线、设置可导航却没有视图或重置接线、Rust 改了而 `model.rs` 仍是旧形状。
