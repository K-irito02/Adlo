# 02: 协议 v1 与 Rune 连接状态垂直切片

**What to build:** 打通从真实 `adlo-server` 到 `adlo-rune` 的最小端到端链路：服务端按配置、数据根与日志约定启动并提供健康检查与 WebSocket 事件流，Rune 应用通过 transport 连接服务端并在 `base` 无头场景中显示连接状态；同时覆盖错误契约、窗口、主题、语言基础与 wasm32 编译检查。

**Blocked by:** 01: 归档旧实现并建立空 workspace

**Status:** ready-for-agent

- [ ] 协议 v1：`GET /api/v1/health` 返回 `{ ok, protocolVersion, version, port, dataDir }`，`protocolVersion` 为 1
- [ ] WebSocket `/api/v1/events` 使用 `{ protocolVersion, type, requestId?, payload }` 信封，支持 `server.status` 或 ping/pong 与测试事件、20 秒心跳与重连约定
- [ ] 错误响应使用统一错误码（`invalid_request` / `not_found` / `internal` / `unavailable`）与 `message`，HTTP 状态码与信封一致
- [ ] `adlo-server` 支持 `--port 0|N`、`--data-dir`、`--log-dir` 与 `ADLO_*` 覆盖；启动时上报地址，日志落盘并具备级别控制与脱敏约定
- [ ] 全新数据根解析为纯函数并测试：默认系统应用数据目录下 `Adlo/`、`ADLO_DATA_DIR` 覆盖、测试临时目录；不读取旧 `adl` 数据
- [ ] 领域层端口接口不直接执行 I/O；适配层实现配置、数据根与日志，依赖方向符合模块布局约定
- [ ] Rune 应用具备单一根 State、纯更新与 Effect executor；transport 完成 HTTP/WebSocket 客户端与错误映射；视图不直接做 I/O
- [ ] 窗口 1280×800、最小 640×480；主题遵循 `ADLO_THEME` 或系统亮暗；语言默认检测 `zh-CN` / `en-US`
- [ ] `--scene base --tree/--snap` 在真实服务联调下显示连接成功，亮暗主题与 `--size` 可用
- [ ] 真实进程契约测试（随机端口 + 临时数据根）覆盖 health、WebSocket、错误码与重启后数据根稳定；domain 纯测与 adapters 临时目录测试通过
- [ ] wasm32 目标编译检查通过，或记录明确阻塞原因与安装命令
