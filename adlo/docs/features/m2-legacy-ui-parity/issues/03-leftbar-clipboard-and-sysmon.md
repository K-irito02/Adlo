# 03: 左栏真实内容 — 剪贴板历史与系统监控（R1）

**What to build:** 在 R0 左栏真实宿主内完成旧版剪贴板历史与系统监控：剪贴板列表/搜索（大小写、全词、正则）/类型过滤/计数/分页/滚动恢复/清除确认与查看器编辑、复制回、图片缩放平移；系统监控 1s/2s 轮询、隐藏/失焦暂停、折叠状态持久化与 CPU/内存/磁盘/网络/进程详情。后端拥有采集/存储，UI 不直接做系统 I/O。

**Blocked by:** 02: 右侧面板与壳几何（R0b）

**Status:** done

- [x] 剪贴板历史领域/适配器/服务端契约：列表、搜索（大小写/全字/正则，非法正则无结果）、offset/limit 分页、删除、清空、复制回、更新文本、图片/HTML/RTF 资源端点与 WebSocket `clipboard.changed`；领域 `PAGE_SIZE=30`、`MAX_HISTORY_ITEMS=500`、3s 去重窗口；真实 Windows 剪贴板轮询采集口（文本/图片/HTML/RTF，4 次瞬态重试）与写回口，fixture/领域/服务端契约测试通过
- [x] 剪贴板历史 UI：header 搜索/过滤/计数/清除确认、类型计数菜单、搜索 `Aa/ab/.*` 开关、列表 30 条分页与加载更多、空态/错误/加载、图片缩略图/原图（Pixels 解码）、720×620 模态查看器、缩放按钮/滚动浏览、文本/HTML 多行编辑保存/放弃/撤销、复制回按钮、Escape/关闭按钮/遮罩关闭并归还焦点到来源行、滚动位置经 UI-state 持久化（`clipboardScrollY`）
- [x] 系统监控领域/适配器/服务端契约与轮询：真实 `sysinfo` 采集、`rank_processes` Top-25、`GET /api/v1/sysmon/snapshot` 契约；UI 按 `Tx` 逻辑时钟调度 1s（展开）/2s（折叠）轮询，窗口失焦（`App::on_focus`）/左栏折叠时暂停并取消唤醒，恢复后立即刷新；调度/暂停/恢复由 `r1_sysmon_poll_schedule_pauses_when_unfocused_or_leftbar_collapsed` 验证
- [x] 系统监控 UI：折叠状态经 `ShellSnapshot.sysmonCollapsed` 服务端持久化；73px 折叠迷你条（CPU/内存进度与数值）、331px 展开明细（30px header + 300px 内容；CPU/内存/开机时长/磁盘/网络/Top-25 进程）、错误/加载/空态；无服务器时只显示 `0%`/`暂无数据`，不伪造采集数据
- [x] 左栏宽/折叠/resize 与 R0 shell、右侧 overlay/docked 约束保持一致（R0 回归通过；R1 左栏 UI 接入后继续通过同一组几何/场景断言）
- [x] 真实服务临时数据根契约测试与适配器 fixture 测试已覆盖 clipboard/sysmon 后端；Rune 无头场景 `leftbar`（剪贴板 4 条 + sysmon fixture）、`--script` 展开 sysmon/打开文本与图片查看器、亮暗 golden、旧版 CDP 对照（`leftbar-sysmon-expanded-light.png` 331px、`leftbar-viewer-light.png` 720×620）
- [x] 新代码零 `webview2`/旧 `adl` 前缀引用（`rg` 检查新实现目录）；对等账本 F-19/F-20 已从待开始改为部分并记录后端进度

**Evidence (R1 progress):**

- 协议/DTO：`adlo/crates/adlo-protocol/src/lib.rs` 的 `ClipboardKind`/`ClipboardItem`/`ClipboardListQuery`/`ClipboardListResponse`/`ClipboardChanged`、`SystemSnapshot`/`DiskStat`/`NetStat`/`ProcessStat`
- 领域：`adlo/crates/adlo-domain/src/clipboard.rs`（过滤/类型计数/编辑校验/去重/分页常量）、`sysmon.rs`（Top-25 CPU/memory 排序）；纯测 `cargo test -p adlo-domain clipboard`、`sysmon`
- 适配器：`adlo/crates/adlo-adapters/src/clipboard.rs`（JSON 历史 + 每类资源目录、重复合并、裁剪、CRUD/搜索）、`clipboard_windows.rs`（Windows `clipboard-win` 轮询监听、富文本/图片读取、PNG/BMP 写回）、`clipboard_stub.rs`（非 Windows 明确不支持）、`sysmon.rs`（`sysinfo` 快照）；测试 `cargo test -p adlo-adapters clipboard`、`sysmon`
- 服务端：`GET /api/v1/clipboard/list`（limit/offset/kind/query/matchCase/wholeWord/useRegex）、`POST /api/v1/clipboard/{remove,clear,write,update}`、`GET /api/v1/clipboard/items/:id/{image,thumb,html,rtf}`、`GET /api/v1/sysmon/snapshot`；`clipboard.changed` 事件由监听/删除/清空/更新广播；原始文件 `history.json` + 资源目录位于数据根 `clipboard/`
- 真实契约：`cargo test -p adlo-server --test contract clipboard_` 与 `sysmon_` 通过；日志 `docs/parity/evidence/r1-contract-clipboard.log`、`r1-contract-sysmon.log`
- UI 落地：`rune-app/src/features/clipboard/{mod,view}.rs`（客户端大小写/全字/正则过滤、类型计数、搜索面板、30 条分页、清除确认、内联编辑/复制查看器）、`features/sysmon/{mod,view}.rs`（迷你/明细、CPU/内存进度条、磁盘/网络/进程）、`shell/leftbar.rs` 接入两个 feature；`ShellState.sysmon_collapsed` 进入 UI state 快照和旧数据默认 `true`
- 轮询接线：`rune-app/src/lib.rs` 的 `poll_state` 用 `Tx::wake_at_key` + `App::on_focus` 实现 1s/2s 可见性轮询；`Cx.window_focused`/左栏折叠是暂停条件
- 查看器收口：`rune-app/src/features/clipboard/view.rs` 的 720×620 模态层（旧版 viewer panel 实测 720×620 居中在 280,90）；`close_viewer` + shell Escape 归还焦点到来源行并由 `legacy_leftbar_clipboard_filters_opens_viewer_and_starts_editing` 断言；上传 PNG 经 `image` 解码为 `Pixels`，缩略图/原图分别走 `/thumb`、`/image`；TextEdit undo 由 `r1_clipboard_viewer_edit_undo_restores_the_previous_draft` 验证
- 新场景/脚本/golden：`scene leftbar`；`scripts/r1-leftbar-sysmon.json`、`r1-leftbar-viewer.json`、`r1-leftbar-image-viewer.json`；`leftbar-{light,dark}.png`、`leftbar-sysmon-expanded-light.png`、`leftbar-viewer-light.png`、`leftbar-image-viewer-light.png`（golden 现共 24 张，shell/base/settings/wizard 因左栏真实 UI 替换占位重新生成）
- 自动化结果：`cargo test -p adlo-rune --lib` 38 通过；`node scripts/scene-smoke.mjs` 7 场景通过；`node scripts/check.mjs` 全步通过（`docs/parity/evidence/r1-check.log`）；R1 服务/领域/适配器测试见前文
- 真实服务联调：临时 `adlo-server` 注入 `clipboard/history.json`（text + image 两条），无 `--scene` 运行 Rune 并读取 `/api/v1/clipboard/list` 与 `/api/v1/sysmon/snapshot`，树中显示 `clipboard-item-srv-1`、`clipboard-item-srv-2`、计数 2、`leftbar-sysmon-mini`；树与截图见 `docs/parity/evidence/r1-live-leftbar-tree.json`、`r1-live-leftbar.png`

R1 范围已完成。旧版查看器更丰富的扩展项（前后导航、统计文本、预览/导出按钮、复制图标与拖拽平移）未纳入 R1 工单，继续记录在 F-19 账本作为后续收口/有意取舍。
