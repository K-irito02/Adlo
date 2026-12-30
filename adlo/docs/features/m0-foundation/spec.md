# M0 基础规格 — 干净骨架、设计系统基座与验证基座

## Problem Statement

Adlo 正在从旧 Tauri + React 桌面切换为 Rust + Rune 原生重写，但当前工作区还没有一套从零起步、可编译、可运行、可验证的新骨架：旧实现的命名、分层与文档会干扰新代码，且缺少统一的协议契约、设计系统基座、无头场景与视觉对比手段。没有这些基座，后续 M1 与各功能切片无法在可重复的验证闭环内推进。

## Solution

从空 workspace 建立 Adlo 的可运行最小骨架：旧源码归档后建立分层后端 crate 与单一 Rune UI crate，落地命名、全新数据根、日志与协议 v1 最小契约，打通 `adlo` UI 到 `adlo-server` 的健康检查与 WebSocket 事件连接；同时交付设计系统基座与组件画廊、无头场景/截图/脚本测试、旧桌面 Oracle 自动像素对比报告与功能对等账本种子。M0 不实现业务功能，只交付可验证的基座。

## User Stories

1. 作为维护者，我想在写任何新实现前把旧 `adlo/` 源码完整归档到备份目录，以便旧实现可回查且不污染新 workspace。
2. 作为维护者，我想让归档保留旧 `adlo/` 的相对路径并包含未提交 WIP，以便需要时能定位旧实现。
3. 作为维护者，我想让归档使用独立子目录且不覆盖已有备份，以便旧资料不会因覆盖丢失。
4. 作为维护者，我想让新 `adlo/` 只包含新文档与新代码骨架，以便 `git status` 能清晰反映重写起点。
5. 作为开发者，我想有 `adlo-protocol`、`adlo-domain`、`adlo-adapters`、`adlo-server` 与 `adlo-rune` 五个可独立构建的成员，以便依赖方向清晰、按层测试。
6. 作为开发者，我想让所有新 crate、二进制、环境变量、协议字段与配置键使用 `adlo` / `ADLO_` 前缀，以便新代码不继承旧 `adl` 命名。
7. 作为桌面用户，我想启动 `adlo` 时得到 1280×800 初始窗口且最小可缩到 640×480，以便基础窗口行为可用。
8. 作为桌面用户，我想 `adlo` 连接本机 loopback 的 `adlo-server`（随机端口或 `ADLO_SERVER_URL` / `ADLO_SERVER_PORT`），以便 UI 与后端解耦且可并行启动。
9. 作为 API 消费者，我想健康检查返回协议版本、应用版本、端口与数据目录，以便确认服务就绪。
10. 作为 API 消费者，我想通过 WebSocket `/api/v1/events` 收到带 `protocolVersion` 的统一事件信封以及 `server.status` 或 ping/pong 事件，以便客户端有稳定的实时通道。
11. 作为 API 消费者，我想错误响应使用统一错误码（至少 `invalid_request` / `not_found` / `internal` / `unavailable`）与 `message`，且与 HTTP 状态码一致，以便客户端可靠映射错误。
12. 作为桌面用户，我想在 `base` 无头场景中看到连接状态从断开变为已连接，以便验证真实 `adlo-server` 联调。
13. 作为桌面用户，我想主题遵循 `ADLO_THEME` 或系统亮暗，语言默认检测 `zh-CN` / `en-US`，以便首启即有正确外观与语言基线。
14. 作为开发者，我想服务端支持 `--port 0|N`、`--data-dir`、`--log-dir` 与 `ADLO_*` 环境变量，并将日志写入数据根下的日志目录或指定目录、具备级别控制与脱敏约定，以便本地与测试运行可控。
15. 作为开发者，我想全新数据根默认解析到系统应用数据目录下的 `Adlo/`（`ADLO_DATA_DIR` 可覆盖，测试使用临时目录），且不读取旧 `adl` 数据，以便数据边界清晰。
16. 作为设计者，我想设计层提供亮暗主题 token 与布局常量（标题栏 36、左栏 180/min 180/max 260、右栏 380/min 280、按钮 30/36 等），以便界面只消费 token 而不写魔法值。
17. 作为设计者，我想组件 facade 提供 Button、IconButton、Input、Select、Checkbox、Radio、Switch、Badge、Card、Divider、Dialog、Menu、Tooltip、Toast、Tree、Table 等基础组件，以便业务界面复用统一组件。
18. 作为设计者，我想 `gallery` 无头场景在亮暗主题下展示全部基础组件及 default/hover/press/focus/disabled 等状态，以便做组件验收。
19. 作为无障碍测试者，我想组件画廊通过 accessibility tree 暴露正确的 role、label、checked 与 focusable，以便自动化断言无障碍基线。
20. 作为测试者，我想 `adlo-rune` 支持 `--scene`、`--tree`、`--snap`、`--script`、`--size`、`--theme` 参数，以便用无头场景做交互与截图测试。
21. 作为测试者，我想组件画廊的亮暗截图有 golden 回归且变更需显式更新与说明，以便视觉漂移可见。
22. 作为测试者，我想协议契约测试真实启动 `adlo-server --port 0 --data-dir <temp>`，覆盖 health、WebSocket、错误码与重启后数据根稳定，以便不依赖 mock 验证契约。
23. 作为评审者，我想运行视觉对比脚本对 `base` 与 `gallery` 场景生成 `old.png`、`new.png`、`diff.png` 与 `report.json`（含像素差异比例、尺寸、布局/文本摘要），以便比较旧 Oracle 与新界面。
24. 作为评审者，我想旧 Oracle 不可自动运行时脚本给出明确降级或手动截图输入路径而不是静默成功，且默认不阻断，以便报告可信而务实。
25. 作为评审者，我想有意视觉差异记录在功能对等账本，M0 验收时更新账本 M0 行与验证证据，以便后续切片知道哪些差异已获批准。
26. 作为开发者，我想有快速检查脚本串起格式检查、lint、测试与场景 smoke，以便本地收口前一条命令跑完门禁。
27. 作为开发者，我想 wasm32 目标保持可编译（或记录明确阻塞原因与安装命令），以便 Web 端骨架不被桌面依赖破坏。

## Implementation Decisions

- **归档先行**：在写任何新实现前，把旧 Rune/后端实现（workspace 配置、crate 源码、Rune 应用、浏览器引擎、前端包、资源、工具链与编辑器配置，含未提交 WIP）整体移入备份目录的独立子目录，保留旧相对路径且不覆盖已有备份；构建产物（构建目录、`node_modules`、缓存与日志）不搬运；新实现保留文档与新 workspace 骨架。
- **Workspace 与模块职责**：后端四个 crate 分别为协议契约、纯领域模型与用例、端口适配实现、薄服务进程；领域层不直接执行文件/网络/系统 I/O，适配层实现领域端口，服务端只做配置、依赖装配、路由、认证、日志、生命周期与错误映射。UI 保持单一 `adlo-rune` 应用 crate，内部按 `app` / `shell` / `design` / `kit` / `features` / `platform` / `transport` / `i18n` / `assets` 分模块，模块职责与依赖方向以架构文档的目录与依赖约定为准。
- **命名与配置**：所有新标识使用 `adlo` / `ADLO_` 完整前缀，新代码禁止 `adl` 前缀；服务端支持 `--port 0|N`、`--data-dir`、`--log-dir` 与 `ADLO_*` 环境变量；数据根解析写成纯函数并测试，默认系统应用数据目录下 `Adlo/`，允许 `ADLO_DATA_DIR` 覆盖，测试用临时目录，不读取旧 `adl` 数据；日志写入数据根下日志目录或指定目录，支持日志级别，包含启动、请求与错误记录及脱敏约定。
- **协议 v1 最小契约**：`protocolVersion` 为 1；`GET /api/v1/health` 返回 `{ ok, protocolVersion, version, port, dataDir }`；WebSocket `/api/v1/events` 连接后可选发送 `hello`，服务端推送统一事件信封 `{ protocolVersion, type, requestId?, payload }`，M0 至少支持 `server.status` 或 ping/pong 与测试事件，约定 20 秒 ping 心跳与重连；错误使用统一错误码枚举与 `message`，HTTP 状态码与响应信封一致。
- **Rune UI 状态与 Effect**：入口只做装配；根 `AppState` 在 M0 只保留连接、主题与偏好占位；状态转换用纯更新函数；`Effect` 与 executor 使用 Rune task / `Latest` 或等价机制；`transport` 实现 HTTP/WebSocket 客户端与错误映射；视图内不做 I/O，所有请求通过 Effect。主题遵循 `ADLO_THEME` 与系统亮暗；语言默认系统检测 `zh-CN` / `en-US`；wasm32 目标保持可编译，Web 端仅做基础壳与明确降级，不引入桌面原生依赖。
- **设计系统基座**：设计层提供 Adlo `Kit` 亮暗主题与 `KitExt` token，初始视觉基线沿用旧版中性灰与品牌色并可在实现中迭代；布局常量覆盖标题栏 36、左栏默认 180（min 180 / max 260）、右栏默认 380（min 280）、按钮 30/36、4px 间距网格与圆角梯度，具体数值由测试锁定；组件 facade 封装 Button、IconButton、Input、Select、Checkbox、Radio、Switch、Badge、Card、Divider、Dialog、Menu、Tooltip、Toast、Tree、Table，上游 `rune-kit` / `rune-kit-core` 钉版 Rune rev `2327e704` 且只启用所需 features；组件画廊场景展示组件 × 亮暗 × 状态，带稳定 key，输出截图与 accessibility tree。
- **验证基座**：无头测试支持 `--scene`、`--tree`、`--snap`、`--script`（至少点击与断言）、`--size`、`--theme`；画廊亮暗截图建立 golden 回归；领域纯函数单测、适配器临时目录测试、真实服务进程契约测试；视觉对比脚本以旧 Oracle 来源（默认旧桌面预览或截图来源，可用 `--oracle-url` 覆盖）与新版无头场景为输入，输出每个场景/主题的 `old.png`、`new.png`、`diff.png`、`report.json`（像素差异比例、尺寸、布局/文本摘要）；默认只报告不阻断，旧环境不可用时给出明确降级或手动截图输入路径，不得静默成功；有意差异登记到功能对等账本；快速检查脚本依次执行格式检查、lint、测试与场景 smoke。
- **文档与治理**：设计、架构、ADR、对等账本、功能规格与工单集中在该文档区；术语使用 `GLOSSARY.md` 的规范词；模块级约定就近写在模块说明中；不新增历史型文档堆。

## Testing Decisions

- **好测试的标准**：只测试模块接口与外部可观察行为，不绑定实现细节；状态转换通过纯函数测试，协议通过真实进程契约测试，界面通过无头场景的 accessibility tree、交互脚本与截图 golden 测试，脚本通过成功路径与错误/降级路径测试。
- **测试模块**：
  - 协议与领域：序列化/信封、错误码、数据根解析、来源与配置解析等纯函数单测。
  - 服务端：真实进程（随机端口 + 临时数据根）的 health、WebSocket、错误响应、重启后数据根稳定与优雅退出集成测试。
  - 适配器：配置、数据根与日志的临时目录测试。
  - Rune UI：根 State/更新/Effect/transport 单测；`base` 与 `gallery` 无头场景、accessibility key 断言、亮暗截图 golden；主题 token 与布局常量单测。
  - 视觉对比脚本：对 `base` / `gallery` 产物生成测试，以及旧 Oracle 不可用与手动输入路径的错误/降级测试。
- **既有先例**：仓库尚无新实现测试；M0 建立后续切片复用的测试范式，包括真实服务契约测试、无头场景/脚本/截图测试、golden 回归与只报告不阻断的视觉对比报告。

## Out of Scope

- M1 的壳区域、设置基础与环境首启业务。
- 工作区、编辑器、终端、浏览器、Harness、Git 可视化、剪贴板历史、系统监控等功能切片。
- 旧数据迁移或兼容层；恢复旧 Tauri + React 源码。
- 旧桌面像素 1:1 硬门禁。
- 远程/移动端连接、TLS 与云中继实现。
- 完整诊断单与 runbook。

## Further Notes

- 当前工作树现状：旧 Rune/后端源码已移入备份并从实现目录删除（待按工单核对备份完整性）；下一步是从空目录建立新 workspace 骨架。
- 每个工单完成必须有验证证据（命令、输出摘要、场景 key 或截图路径）；未验证不算完成。
- M0 收口时停下等待用户确认进入 M1；不自动提交或推送，除非用户明确批准。
- 验收标准（Exit）：
  1. 旧实现归档完成且备份可读，新 workspace 可独立构建与测试。
  2. `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 通过。
  3. wasm32 check 通过，或记录明确阻塞原因与安装命令。
  4. 真实 `adlo-server --port 0 --data-dir <temp>` 与 `adlo` 联调：health 200、WebSocket 可连、客户端状态显示连接成功；`base` / `gallery` 场景截图与树断言成功。
  5. 组件画廊亮暗截图与无障碍 key 断言通过；视觉对比脚本生成旧/新/差异报告，或记录旧 Oracle 不可自动化的明确阻塞与手动截图流程。
  6. 对等账本、ADR 与模块说明已更新。
