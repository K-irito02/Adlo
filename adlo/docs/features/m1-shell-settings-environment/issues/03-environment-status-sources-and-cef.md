# 03: 环境依赖状态、来源选择与 CEF 四来源垂直切片

**What to build:** 端到端交付六项环境依赖（`node`、`git`、`bash`、`cef`、`dsh`、`opencode`）的状态检测、四来源选择与校验，以及真实可用的 Environment 设置页：领域层定义来源解析与不静默回退规则，适配层实现检测与 CEF 探测/托管/自定义路径校验，服务端提供 `/api/v1/env/*` 契约与事件，界面逐行展示状态并调用真实后端；全链路不出现 `webview2`。

**Blocked by:** 02: 设置导航、General 与偏好持久化垂直切片

**Status:** ready-for-agent

- [ ] 领域层定义固定六项依赖描述符、来源模式 `auto` / `system` / `host` / `custom`、`auto` 解析优先级（宿主优先、其次系统、再指定路径）、缺失或无效时不静默回退规则、CEF 来源探测端口与校验纯逻辑；纯测覆盖各模式与不静默回退
- [ ] 适配层实现 node、git、bash、dsh、opencode 的检测；CEF `system` 探测 `ADLO_CEF_PATH` / `CEF_PATH` 与各平台常见 CEF 分发目录，校验可执行文件、必需文件与版本基线（当前 158.1.0）；找不到返回未安装与原因；不把系统 Chrome、Chromium、Edge 当作 CEF 来源
- [ ] CEF `host` 使用数据根下 `env-hosted/cef/<version>/`；`custom` 选择或输入 CEF 分发目录并校验；来源配置持久化到新数据根；CEF fixture 测试覆盖有效、无效与缺失
- [ ] 服务端落地 `GET /api/v1/env/status`（六项 key/version/baseline/status/effective/mode/supportedModes/path/error? 与任务摘要）、`POST /api/v1/env/select-source`、`POST /api/v1/env/set-custom-path`、`POST /api/v1/env/recheck` 与 `env.status.changed` WebSocket 事件；无效依赖、不支持来源、无效路径与未找到返回结构化错误
- [ ] 真实 `adlo-server` 临时数据根契约测试覆盖状态六项、来源选择、自定义路径成功/无效、刷新、CEF system fixture 成功/无效/缺失与错误码
- [ ] Environment 设置页展示六项依赖行：名称、状态/版本/基线、当前有效来源、四模式来源下拉、路径/错误提示与按能力可用性显示的刷新/检测、安装/更新、卸载、保存路径/重置默认按钮；CEF 行与 Node.js、Git 同构；不显示 `webview2`
- [ ] 按钮动作真实调用后端并产生状态变化或错误反馈；失败在行内展示并保留重试，不静默吞错；首次加载显示加载或空态
- [ ] `--scene settings-environment` 的 key 与交互测试通过，覆盖 CEF 来源选择与自定义路径错误反馈；亮暗截图生成 golden
- [ ] 协议、领域、适配器、UI、场景与 grep 断言中 `webview2` 零新引用（备份与说明除外）
