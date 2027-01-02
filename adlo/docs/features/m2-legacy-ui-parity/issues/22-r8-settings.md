# 22 — R8 设置 12 组与剩余壳层

- [x] R8-settings-shell：跨行/快捷键/块搜索索引与历史、定位跳转、每组重置按钮/聚合禁用、重置确认与 Reset All 计划对话框、General（system 语言、主题、日志级别/模式、字体/重置）、Group 重置语义
- [x] R8-workspace：最大并发、priority/deferred/natural 列表、拖拽/移除/自然同步、防抖持久化与重置
- [x] R8-network：下载源 auto/manual/custom、代理模式/字段/NO_PROXY、探测与测试连接、重置（与 R6a 共用）
- [x] R8-shortcuts：22 条命令目录、键位解析/格式化/录制/冲突/保留键、持久化、核心命令真实派发
- [x] R8-terminal：WSL 组重置接入与残留对齐（页面主体已有）
- [x] R8-browser/openMethod：偏好字段与 UI/重置；默认浏览器状态/注册；下载模式/目录/迁移偏好与运行期双向同步（Round 28，启动/reset 同步修复）；非活动标签挂起/白名单真实调度与恢复、`browserDefaultOpenLocation`/`--adlo-open` 与 `linkOpenMethod` 默认链接路由接入（Round 29）
- [ ] R8-browser/openMethod 残差：共享/独立 per-tab profile 运行期切换（当前 CEF 单一共享 profile，`browserShareProfile` 控件已禁用并显示不可用说明）；Agent link intercept/站点规则实际 hook（CEF 无点击前拦截钩子，控件已禁用并说明）
- [x] R8-dsh/opencode：接入 R6 设置页
- [x] R8-storage 真实只读状态/工具路径：先真实只读状态/工具路径，新架构不存在的旧分类如实登记
- [ ] R8-storage 迁移/树缓存残差：迁移 locator/preflight/迁移/重启标记与树缓存未实现（不做假迁移）
- [x] R8-environment：诊断/runbook/复制给 Agent/块刷新/重置/向导重试报告与恢复；旧 WebView2 与 CEF 模型差异登记 ADR/ledger
- [x] R8-about/update/notifications/shell：`/api/v1/app/info`、About 与许可/致谢/第三方声明（按新依赖生成）、更新检查（仅检查，安装能力未实现时如实禁用不伪造）、通知中心/标题栏菜单（新建/添加工作区、Help 快捷键/许可）
- [ ] R8-about/update/notifications/shell 残差：更新下载/安装能力与缩放菜单等旧版扩展未实现（保持禁用/登记）
- [x] 设置组场景/golden/契约/live 证据与 ledger F-02~F-06/F-21/F-23 登记（Round 28：settings-workspace/shortcuts/storage/browser/open-method/dsh/opencode/network/about/dsh-port-conflict/notifications 场景与 golden；Round 29：挂起/路由/下载控制/favicon 证据）
- [ ] 旧版设置组 CDP 基线（可选未采集；沿用既有 R0/R1/R4 基线）

详见 R6–R8 审计记录与 `spec.md`。

- Round 28（2026-01-02）：新增 11 个设置/通知场景与 22 张 golden（总计 55 scene/120 golden）；download 偏好与运行期双向同步并有契约测试；Agent link intercept 控件禁用并显示不可用说明；settings-open-method golden 刷新。残差：挂起调度、共享/独立 profile、linkOpenMethod/browserDefaultOpenLocation 默认路由仍只持久化，见 ledger Round 28。

- Round 29（2026-01-02）：非活动标签挂起/白名单真实调度、`browserDefaultOpenLocation`/外部打开与 `linkOpenMethod` 默认路由已接线；`downloadMode`/`downloadDefaultDir`/`migrateTrackedOnChange` 启动与 reset 同步修复；共享 profile 控件因 CEF 单一共享 profile 改为禁用并显示不可用说明，`settings-browser-{light,dark}.png` golden 刷新；Agent link intercept 仍为显式禁用控件。残差：per-tab 共享/独立 profile 运行期切换与 Agent 站点规则实际 hook 未实现（控件如实禁用）；跨会话 Range/ETag 续传见 issues/19；旧版设置 CDP 基线可选未补采。
