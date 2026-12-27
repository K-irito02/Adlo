# 应用更新

桌面自行检查、下载并暂存安装包，重启或安装失败后可恢复与重试。发布产物、签名和清单由 [发布技能](../../../.agents/skills/adlo-release/SKILL.md)维护；本页记录客户端约定。

## 模块与状态

| 关注点 | 实现入口 |
| --- | --- |
| 多源决策、版本与说明处理 | `adlo/crates/update/src/lib.rs` |
| 检查、暂存恢复、下载和安装启动 | `adlo/src-tauri/src/commands/update.rs` |
| 暂存包写入、签名和过期清理 | `adlo/src-tauri/src/update_stage.rs` |
| updater、公钥、endpoints 和安装钩子 | `adlo/src-tauri/tauri.conf.json`、`installer-hooks.nsh`、`adl_server.rs` |
| 桥接和状态 | `frontend/src/shared/ipc/update.ts`、`tauri-bridge/tauri-update.ts`、`mock/mock-update.ts`、`appUpdateSlice.ts`、`useAppUpdateWatcher.ts` |
| 通知、设置与发版 | About 页入口与标题栏通知；`adlo/scripts/release.mjs`  |

- 任一源返回有效“无更新”即可决定，多个“有更新”取最高；全部不可用时报错。Gitee 的更新源清单由发布流程提交，本地旧清单不能直接推回覆盖线上，发布前检查版本对齐。
- 说明按 `language` 取中文或英文段（`## English` 分界），保留整段；无英文分界时把旧单语说明作为全文。卡片两行截断、可展开，不渲染 Markdown。
- 签名包、元数据和哈希在 `<data_root>/updates/`；启动且语言就绪后恢复卡片并检查有效暂存，不让定时器成为唯一载体。`downloaded` 表示有可用暂存，安装启动/中断后以实际有效性判定重试或报错。旧插件临时目录由暂存层清理。决策见 [ADR 0026](../../adr/0026-app-update-via-official-updater-dual-source.md)、[ADR 0027](../../adr/0027-update-install-without-confirmation-dialog.md)和 [ADR 0028](../../adr/0028-local-release-scripts-only.md)。

## 安装与排障

安装钩子确保打包文件解锁并结束 sidecar，超时记路径；钩子失败与启动器失败写入应用日志目录的 `update-install-failure.log`，有 `stage` 与 `lockedFile` 等诊断字段。不要在宿主用真实进程名称跑钩子；用 [`nsis-hook-probe.mjs`](../../../adlo/scripts/nsis-hook-probe.mjs) 在假 sidecar 与隔离临时目录下复现。

收不到更新先核对两个线上清单、应用版本与端点，再看 [发布技能](../../../.agents/skills/adlo-release/SKILL.md)的前置检查；安装实例待复测以技能收尾步骤为准。安装锁诊断与回归边界见 [安装探针说明](../../knowledge-base/tauri-backend/nsis-installer-hook-probe-2026-12-27.md)。应用更新与下载 harness 的流程不同，后者见 [环境依赖](env-dependencies.md)。
