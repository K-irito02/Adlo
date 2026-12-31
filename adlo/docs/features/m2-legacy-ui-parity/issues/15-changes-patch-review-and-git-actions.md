# 15: R3c Git 暂存、放弃与提交

**What to build:** 在真实 Git 状态下补齐文件/全部暂存与取消暂存、放弃确认、提交表单与真实结果回写，完成 R3 变更面板的日常 Git 写操作闭环；补丁审阅与高级 Git 交互移入 `issues/16`。

**Blocked by:** 14: R3b 单文件差异预览

**Status:** done

- [x] 文件/全部暂存、取消暂存、放弃（确认、错误/冲突不丢用户内容）
- [x] 提交表单：提交信息校验、空暂存区/无 HEAD/无变更处理、真实提交结果刷新
- [x] 真实仓库契约（无 HEAD、部分暂存、恢复、未跟踪清理、冲突解析暂存）与场景/golden/证据
- [x] R3 核心对等账本 F-18/F-13 与主规格更新；残差移入 `issues/16`

## 说明

- 写操作必须由用户显式触发；测试用临时仓库，不触碰当前开发仓库，不自动 commit/push。
- 与单文件预览共享同一 Git 快照/选中状态；失败保留快照并在 UI 明确展示。
- 已交付首段：适配器 `stage_git_file`/`unstage_git_file`/`discard_git_file`/`stage_git_all`/`unstage_git_all`/`discard_git_all`/`commit_git_changes`（固定 argv、无 shell、返回权威快照；支持无 HEAD 仓库的索引清理）；服务端新增 `/workspace/git/{stage,unstage,discard,stage-all,unstage-all,discard-all,commit}`，全量与提交显式要求 `workspacePath`；真实仓库契约新增完整往返测试（契约 15 项）。
- Rune：工作区菜单提供暂存全部/取消暂存全部/提交/放弃全部，文件行右键提供暂存/取消暂存/复制路径/放弃；破坏性操作需确认模态，提交表单校验空消息/空暂存区/无变更并支持“暂存全部并提交”；忙碌时禁止重入、刷新暂停、generation 防陈旧响应；失败保留快照并显示错误横幅/对话框错误，成功更新快照、toast，并在仍选中文件时刷新真实 diff。
- 单据/场景：新增 `changes-commit`、`changes-discard-file` 场景与亮色 golden；既有 changes/差异/预览 golden 因启用工作区“更多”按钮重新生成（golden 43→45）。Rune 70 项测试、适配器 Git 11 项（含真实冲突合并、解决后暂存清除冲突）、15 项真实服务契约、WASM/场景/全量 `node scripts/check.mjs` 通过。
- 明确延后：hunk 级 patch review、自动折叠、多工作区变更树、Git 可视化、分支/worktree 与推送/拉取移入 `issues/16`；菜单中对应入口禁用以明确提示后续切片。Rune 真实写操作点击脚本未作为本票验收证据，真实后端由契约测试覆盖、UI 由 Rune 交互测试与对话框 golden 覆盖（已在账本登记）。
