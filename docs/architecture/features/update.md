# 应用更新子系统

一句话：桌面端自己检查更新、下载并暂存安装包，重启或安装失败后仍可恢复「更新就绪」并直接重试安装；发布走本地脚本推到 GitHub + Gitee 双源。

## 文件地图

| 关注点 | 落点 |
| --- | --- |
| 多源结论合并、说明按界面语言取段、版本择优（纯逻辑 + 单测） | `adlo/crates/update/src/lib.rs` |
| 检查 / 暂存恢复 / 下载 / 安装四条命令，进度事件，代理接入，启动安装器与收尾 | `adlo/src-tauri/src/commands/update.rs`（`app_update_check` / `app_update_staged` / `app_update_download` / `app_update_install`） |
| 暂存包落盘、minisign 签名与签名内版本校验、重启恢复、过期与遗留临时目录清理（含单测） | `adlo/src-tauri/src/update_stage.rs` |
| updater 插件注册、公钥与 endpoints、NSIS 钩子声明 | `adlo/src-tauri/tauri.conf.json` |
| 安装/卸载前结束 sidecar、等待文件解锁（失败明确提示并退出）、超时追加失败诊断 | `adlo/src-tauri/installer-hooks.nsh` + `adl_server.rs::terminate`（Job Object 终止派生树）；探针统一用 `adlo/scripts/nsis-hook-probe.mjs` |
| 前端桥接（Tauri / HTTP stub / mock / unsupported） | `frontend/src/shared/ipc/update.ts`、`tauri-bridge/tauri-update.ts`、`shared/ipc/unsupported.ts`、`mock/mock-update.ts` |
| 状态机（启动恢复、跳过版本、下载/安装、错误分流、安装失败恢复） | `frontend/src/app/stores/slices/appUpdateSlice.ts` |
| 启动恢复与 45 秒/24 小时后台检查、语言就绪门控 | `frontend/src/app/hooks/useAppUpdateWatcher.ts` |
| 通知卡片与铃铛绿点 | `frontend/src/app/features/update/UpdateNotificationCard.tsx`、`regions/TitleBarNotifications.tsx` |
| 关于页入口与失败文案 | `frontend/src/app/features/about/AboutSettings.tsx` |
| 发布脚本（bump / build / publish / verify） | `adlo/scripts/release.mjs`、`adlo/scripts/release/manifest.mjs` |
| 决策记录 | `docs/adr/0026`（双源 + 官方 updater）、`0027`（不设确认弹窗）、`0028`（只走本地脚本） |
| 发版技能 | `.agents/skills/adlo-release/SKILL.md` |

## 快速判断

- 客户端「收不到更新」：先看两个清单 URL 是否 200、版本号是否与 `tauri.conf.json` 一致（`pnpm --dir adlo run release:verify -- --tag vX.Y.Z`）。
- 仓库里那份 `release/latest.json` 是 Gitee 更新源的内容：它由 publish 提交到 Gitee，本地 main 通常落后一版。带旧清单推送会把 `raw/main` 降级，而 verify 只读线上，所以 `release:preflight` 会拦「本地清单版本 ≠ 应用版本」，处置是 `git fetch gitee main --no-tags && git merge gitee/main`。
- 单源故障不应导致失败：`adl_update::decide` 的语义是「有更新取最高 / 任一源说已是最新即已是最新 / 全不可用才失败」。
- 更新说明是中英双语（中文在前、`## English` 分界）：`app_update_check` 与 `app_update_staged` 接收 `language`（`zh` / `en`），`summarize_notes` 只取对应语言并保留完整段落；没有英文分界时退回全文（旧版单语说明）。卡片两行截断 + 折叠展开，不渲染 Markdown。
- 已下载包重启后丢失/卡片消失：暂存包在应用数据根 `updates/`（`installer.exe` + `meta.json`，含签名、sha256、原始说明与来源）；启动时 `app_update_staged` 在界面配置语言就绪后恢复「更新就绪」并补卡，`app_update_check` 返回 `downloaded` 表示该版本已有校验通过的暂存包。旧插件留下的 `%TEMP%/{AppName}-*-updater-*` 由暂存层清理。
- 安装报文件锁/卡在安装进度：`installer-hooks.nsh` 必须被注入（`release:build` 会在构建后断言 `installer.nsi` 含该 include）；`PREINSTALL` 结束 sidecar 后对全部已装文件（主程序、sidecar、根 DLL、卸载器与全部 resources）逐个等待可写，超时弹明确路径错误后退出；`PREUNINSTALL` 同样等待 sidecar/DLL/resources。不得在宿主环境直接用真实钩子进程名跑探针；统一用 `node adlo/scripts/nsis-hook-probe.mjs`（自动以假 `ADL_SIDECAR_IMAGE` 编译并隔离诊断路径），说明见 [nsis-installer-hook-probe-2026-12-27.md](../../knowledge-base/tauri-backend/nsis-installer-hook-probe-2026-12-27.md)。
- 安装失败现场：钩子超时（`stage=preinstall`/`preuninstall` + `lockedFile`）与应用启动安装器失败（`stage=launch` + `error`）都会追加写入 `<应用日志目录>/update-install-failure.log`（含 `fromVersion`/`toVersion`/`installDir`）；钩子无环境变量时回退 `%LOCALAPPDATA%\Adlo\logs\update-install-failure.log`。该文件不被下次启动覆盖，用于回溯具体锁文件。
- 安装启动失败或安装器被中止：后端保留暂存包并返回错误；前端探测暂存仍有效则恢复 `downloaded` 状态可直接重试「安装」，无效才回 `error`。
- 安装 / 升级冒烟已由用户实测通过（v0.1.5，代理开 / 关两种网络都能下载并安装）；本轮更新安装钩子/暂存改动需在下一个发版包上复测；收尾口径以技能 `adlo-release` 第 10 步为准。
