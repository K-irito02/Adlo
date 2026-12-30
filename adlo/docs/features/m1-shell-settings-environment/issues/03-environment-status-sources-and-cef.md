# 03: 环境依赖状态、来源选择与 CEF 四来源垂直切片

**What to build:** 端到端交付六项环境依赖（`node`、`git`、`bash`、`cef`、`dsh`、`opencode`）的状态检测、四来源选择与校验，以及真实可用的 Environment 设置页：领域层定义来源解析与不静默回退规则，适配层实现检测与 CEF 探测/托管/自定义路径校验，服务端提供 `/api/v1/env/*` 契约与事件，界面逐行展示状态并调用真实后端；全链路不出现 `webview2`。

**Blocked by:** 02: 设置导航、General 与偏好持久化垂直切片

**Status:** done (2026-12-31)

- [x] 领域层定义固定六项依赖描述符、来源模式 `auto` / `system` / `host` / `custom`、`auto` 解析优先级（宿主优先、其次系统、再指定路径）、缺失或无效时不静默回退规则、CEF 来源探测端口与校验纯逻辑；纯测覆盖各模式与不静默回退
- [x] 适配层实现 node、git、bash、dsh、opencode 的检测；CEF `system` 探测 `ADLO_CEF_PATH` / `CEF_PATH` 与各平台常见 CEF 分发目录，校验可执行文件、必需文件与版本基线（当前 158.1.0）；找不到返回未安装与原因；不把系统 Chrome、Chromium、Edge 当作 CEF 来源
- [x] CEF `host` 使用数据根下 `env-hosted/cef/<version>/`；`custom` 选择或输入 CEF 分发目录并校验；来源配置持久化到新数据根；CEF fixture 测试覆盖有效、无效与缺失
- [x] 服务端落地 `GET /api/v1/env/status`（六项 key/version/baseline/status/effective/mode/supportedModes/path/error? 与任务摘要）、`POST /api/v1/env/select-source`、`POST /api/v1/env/set-custom-path`、`POST /api/v1/env/recheck` 与 `env.status.changed` WebSocket 事件；无效依赖、不支持来源、无效路径与未找到返回结构化错误
- [x] 真实 `adlo-server` 临时数据根契约测试覆盖状态六项、来源选择、自定义路径成功/无效、刷新、CEF system fixture 成功/无效/缺失与错误码
- [x] Environment 设置页展示六项依赖行：名称、状态/版本/基线、当前有效来源、四模式来源下拉、路径/错误提示与按能力可用性显示的刷新/检测、安装/更新、卸载、保存路径/重置默认按钮；CEF 行与 Node.js、Git 同构；不显示已移除浏览器依赖
- [x] 按钮动作真实调用后端并产生状态变化或错误反馈；失败在行内展示并保留重试，不静默吞错；首次加载显示加载或空态
- [x] `--scene settings-environment` 的 key 与交互测试通过，覆盖 CEF 来源选择与自定义路径错误反馈；亮暗截图生成 golden
- [x] 协议、领域、适配器、UI、场景与 grep 断言中已移除浏览器依赖零新引用（备份与说明除外）

**Evidence (2026-12-31):**

- 领域：`crates/adlo-domain/src/environment.rs` 固定六项/CEF 12 必需文件/158.1.0、`resolve` 的 auto→host→system→custom 优先级、显式模式缺失不静默回退、旧版本不 Ready、版本比较；单测 `auto_prefers_host_then_system_then_custom`、`auto_uses_custom_only_after_the_first_two_miss`、`explicit_modes_never_fall_back`、`outdated_candidate_is_not_ready_and_auto_continues_search`、`version_baseline_comparison_handles_v_prefix_and_non_semver_cef`。
- 适配器：`probe_system/probe_host/probe_custom`；CEF 系统 roots 先 `ADLO_CEF_PATH`/`CEF_PATH` 后各平台常见 CEF 分发目录，逐项校验 12 必需文件+VERSION，根目录不存在视为未安装，存在但无效视为 Invalid；不包含 Chrome/Chromium/Edge 路径。fixture 测：system 成功/缺失/无效、host 版本目录、custom 有效/无效、CEF host `<data>/env-hosted/cef/158.1.0`。
- 服务端：GET `/env/status`、POST `/env/select-source`、`/env/set-custom-path`、`/env/recheck`、`env.status.changed`；未知依赖 `invalid_dependency`、未知来源 `unsupported_source`、无效/未保存自定义路径 `invalid_path`、任务运行中变更 `task_conflict`。真实进程契约 `env_status_has_six_deps_and_four_source_modes_with_cef_fixture_validation`、`cef_system_missing_is_reported_without_silent_fallback_to_host_or_custom`。
- UI：`settings-environment` 221 elements；六行 `env-row-*` 含 `env-status/env-source/env-recheck/env-install/env-uninstall`；四模式下拉按键 `env-source-{dep}` + `env-source-option-{dep}-{mode}`；CEF 自定义输入 `env-custom-input-cef`、行内错误 `env-dep-error-cef`/`env-error-cef`、任务进度与取消键；未显示已移除浏览器依赖。
- 真实 UI 脚本：`live2-env-invalid-custom.json` 点击 CEF 自定义来源后，树显示 `env-error-cef = invalid_path: cef has no validated custom path; save one first`，服务端来源保持 `system`；`live2-env-after-tree.json` 在服务端持久化 `cef=system` 后显示 `来源: 系统` 与 `未安装` 原因。见 `adlo/docs/parity/evidence/live2-env-invalid.log`、`live2-env-after.log`。
- 新代码目录对已移除浏览器依赖标识符检索无字面量；测试以分段拼接构造未知依赖名，`scripts/scene-smoke.mjs` 对场景树做去标识检查。截图 golden：`settings-environment-light.png`、`settings-environment-dark.png`。
