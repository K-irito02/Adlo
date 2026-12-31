# 14: R3b 单文件差异预览

**What to build:** 选中变更文件后从真实 HEAD 与工作区内容读取 `WorkspaceChangePreview`，在 Rune 中渲染内联/并排只读差异预览，并补齐 Changes 工具栏预览切换、复制路径与编辑器显示选项。

**Blocked by:** 13: R3a Git 状态与变更导航

**Status:** done

- [x] 服务端 `/api/v1/workspace/change-preview` 与适配器（新增/修改/删除/重命名、空文件、二进制/超限错误）
- [x] Rune 预览状态、generation 陈旧响应防护与选中文件与工作区切换
- [x] 内联/并排切换、行号、旧/新标题、变更类型与只读内容渲染
- [x] Changes 工具栏预览切换与更多菜单（复制相对/完整路径、行号/自动换行、字体缩放）
- [x] 真实仓库契约（提交→修改→预览、删除文件、非仓库/未变更错误）与场景/golden
- [x] 账本 F-13 更新

## 说明

- 对齐旧版 `DiffToolbar.tsx`、`useChangesPanelStateUtils.ts` 中预览/复制/显示选项行为；不复制 React 组件。
- 暂存/放弃/提交与 patch review 在 15，不在本票伪造。
- 收口：`adlo-adapters::workspace_git::read_change_preview` 返回 HEAD 与工作区文本，覆盖新增/修改/删除、嵌套子目录、非仓库/干净文件/越界/二进制；服务端契约在同一真实仓库测试中增加预览断言（14 项契约仍全绿）。Rune 67 项测试；golden 39→43（新增 `changes-diff-{light,dark}.png`、`changes-side-by-side-light.png`、`changes-preview-light.png`）；真实端到端见 `docs/parity/evidence/r3b-changes-live-diff.*`。
- 共享预览渲染从 `features/files/preview.rs` 迁至 `kit/preview.rs`，Files 与 Changes 共用只读文本/Markdown 渲染，不跨 feature 直接引用；R2 既有 golden 不变。Changes 的预览切换语义为“差异 ↔ 只读当前文件预览”（Markdown 已渲染），不提供内联编辑；自动折叠在菜单中禁用并说明由 15 接入。
