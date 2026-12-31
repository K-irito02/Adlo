# 04: R2a 工作区注册与真实文件树

**What to build:** 在 `adlo-server` 落地工作区注册/当前工作区持久化与只读惰性目录树；在 Rune Files 工具中接入当前工作区、原生文件夹选择器、树展开/折叠/选择、刷新与明确的编辑器待接入提示。只读取目录项，不读取文件内容，不伪造文件。

**Blocked by:** R1（03，已完成）

**Status:** done

- [x] 协议与领域：`WorkspaceMeta`/`WorkspacePathRequest`/`WorkspaceTreeNode`/`WorkspaceTreeQuery`/`WorkspaceTreeResponse`；相对路径拒绝 `..`/绝对路径/NUL；目录优先、名称大小写不敏感排序
- [x] 适配器：`workspaces.json` 注册表，`open_workspace`/`register_workspace`/`list_tree_children`；canonical containment 防 symlink/父目录逃逸；隐藏文件保留；单层惰性扫描
- [x] 服务端：`GET /current`、`POST /open`、`POST /add`、`POST /clear-current`、`GET /tree?relativePath=`；当前工作区持久化跨重启；无效/缺失路径结构化错误
- [x] Rune Files 工具：工具栏（工作区名/刷新/打开文件夹）、空工作区态、错误/加载态、24px 树行、展开/折叠、文件选中、编辑器占位说明（R2c1 起替换为真实编辑器与 `files-editor-footer`）；`Tx::open_folder` 原生文件夹选择器
- [x] Transport/Effects：bootstrap 拉当前工作区并加载根树；open/add/refresh/tree 全部走真实 HTTP；失败不伪造状态
- [x] 场景/golden/契约：`scene files`（files-light/dark、files-expanded-light）、scene-smoke `files`、真实服务契约 `workspace_open_add_tree_persist_and_reject_traversal`、真实服务 Rune 联调
- [ ] 旧版 Files 工具栏完整视觉/导航器/editor-preview 双栏由 R2c/R2b 继续（R2a 只交付树与过渡工具栏）

**Evidence:**

- 协议/领域：`adlo/crates/adlo-protocol/src/lib.rs`、`adlo/crates/adlo-domain/src/workspace.rs`
- 适配器：`adlo/crates/adlo-adapters/src/workspace.rs`（`workspace_registry_round_trips_and_tree_is_sorted_and_confined`）
- 服务端：`adlo/crates/adlo-server/src/lib.rs`；契约测试 `cargo test -p adlo-server --test contract workspace_open_add_tree_persist_and_reject_traversal` 通过，日志 `docs/parity/evidence/r2-contract-workspace.log`
- Rune：`adlo/rune-app/src/features/files/{mod,view}.rs`、`shell/right_panel.rs`、`app/{state,update,ops}.rs`、`transport/mod.rs`；`cargo test -p adlo-rune --lib` 40 通过（含 `r2_files_tree_expands_locally_selects_files_and_keeps_editor_pending_visible`、`r2_workspace_actions_emit_real_backend_effects_with_server_and_require_it`）
- 场景/golden：`scene files`；`scripts/r2-files-expand.json`；`files-{light,dark}.png`、`files-expanded-light.png`（golden 现共 27 张；shell/base/settings/wizard 因 Files 工具从占位替换为真实空态 UI 重新生成）
- 真实服务联调：临时数据根经 `POST /api/v1/workspace/open` 打开真实目录，Rune bootstrap 显示 `r2-live-workspace` 及 `src`/`src:main.rs`/`README.md`；证据 `docs/parity/evidence/r2-live-files-tree.json`、`r2-live-files.png`
- 全量门禁：`node scripts/check.mjs` 全步通过，日志 `docs/parity/evidence/r2-check.log`
