# HTTP/JSON + WebSocket 协议；移动端 LAN 直连与配对 token

`adlo-rune` 与 `adlo-server` 之间使用 HTTP/JSON 资源接口加 WebSocket `/api/v1/events` 事件流，共享强类型 `adlo-protocol`；事件统一采用 `{ protocolVersion, type, requestId?, payload }` 信封。本地桌面连接 loopback `adlo-server`，Web/wasm 由预览注入 `ADLO_SERVER_URL`。移动端定位为 Rune 原生加响应式 Web 的轻量远程客户端，先支持局域网直连桌面 `adlo-server` 加配对 token，协议预留 TLS/WSS 与远程中继扩展，M0/M1 不实现云中继。

## Considered Options

- WebSocket 单通道 RPC：调试、缓存与上传需自建。
- gRPC：对 Web 与移动链路过重。
- 先做云中继：需要服务端基础设施与账号体系。

## Consequences

- 协议需要版本化、错误码规范与统一事件信封。
- 远程认证与局域网发现留在后续切片细化。
