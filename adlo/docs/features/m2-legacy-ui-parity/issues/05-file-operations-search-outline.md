# 05: R2b 文件操作、搜索与大纲

**What to build:** 在 R2a 工作区/文件树之上交付真实文件读写与目录操作、文件名/内容搜索、大纲和文件变更通知，并把文件面板入口接到这些后端能力。完整编辑器/预览由 R2c 消费，不在本票伪造。

**Blocked by:** 04: R2a 工作区注册与真实文件树

**Status:** done

- [x] 读取文本文件（UTF-8/4MB 上限/二进制检测/错误原因）与带修改时间冲突检测的安全写入
- [x] 创建文件/文件夹、重命名、删除、复制、同工作区与跨工作区移动/复制；越界/冲突/存在/缺失/参数错误结构化返回
- [x] 文件名搜索与内容搜索（大小写/全字/正则、offset/limit、has_more 截断）；Markdown 标题与 Rust/Python/JS 声明的轻量大纲
- [x] 文件变更事件：`workspace.file.changed` 覆盖创建/更新/重命名/删除/复制/移动；Rune 收到事件后刷新当前工作区；写入请求保留修改时间冲突错误
- [x] Files 面板接入真实搜索/结果、只读文件预览、大纲入口与新建/重命名/移动/复制/删除表单，错误/空态不伪造成功
- [x] 真实服务临时数据根契约测试、Rune 无头交互/场景、32 张 golden、旧版 CDP 基线沿用；F-10/F-11 更新

## 验证与证据

- 后端契约：`cargo test -p adlo-adapters workspace_files` 通过（读写/冲突/创建/重命名/复制/移动/删除/搜索/大纲）；`cargo test -p adlo-server --test contract workspace_` 2 项通过，覆盖读取、更新、过期修改时间 409、创建、搜索、大纲、重命名、复制、移动、删除、跨工作区复制/移动、越界 400 与 `workspace.file.changed` WebSocket 事件；日志 `docs/parity/evidence/r2b-contract-workspace.log`、`r2b-adapter-workspace-files-tests.log`。
- Rune：`cargo test -p adlo-rune --lib` 43 项通过；`node scripts/scene-smoke.mjs` 11 场景通过；`node scripts/golden.mjs` 32 张 golden 通过；日志 `r2b-rune-tests.log`、`r2b-scene-smoke.log`、`r2b-golden-update.log`。
- Rune 新增场景 `files-search` / `files-preview` / `files-outline` 与 golden `files-search-{light,dark}.png`、`files-preview-light.png`、`files-outline-light.png`；`files-{light,dark,expanded-light}.png` 因 Files 工具栏加入搜索/操作入口重新生成，另增 `files-operation-light.png`（脚本 `r2b-files-operation.json`）。
- 真实服务端到端（临时数据根与临时工作区）：搜索 `main` 返回 `src/main.rs` 命中；展开 `src` 后选中 `main.rs` 显示真实文件内容；点击“新建文件”表单确认后磁盘生成 `untitled.txt`，文件树经事件刷新出现该行。证据 `r2b-live-search-tree.json/.png`、`r2b-live-preview-tree.json/.png`、`r2b-live-operation-tree.json/.png` 与 `r2b-live-*.log`；联调脚本先关闭首启向导以露出 Files 面板。
- 旧版视觉基线仍为 `docs/parity/oracle/shell-{light,dark}.png`；R2b 的搜索/操作条是过渡 UI，完整旧版 Files 工具栏与编辑器/预览双栏在 R2c 对齐。

## 残差（移交 07，不在本票声称完成）

- 文件系统 watcher/外部磁盘修改事件；当前 `workspace.file.changed` 仅由工作区 API 写操作发出，R2c 需补 watcher 与外部修改提示。
- 搜索显式取消、排除过滤与 UI 加载更多页；当前支持 offset/limit 与 `has_more` 截断说明。
- 跨工作区复制/移动后端已支持 `targetWorkspacePath`；多工作区侧栏与 UI 入口随 R2c/R3 工作区体验补齐。
