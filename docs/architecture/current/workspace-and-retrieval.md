# 工作区与检索

工作区身份、文件访问、忽略语义和预览由不同层负责。实现位置见 Rune 壳 `adlo/rune-app/src/workspace.rs` / `workspace_ui.rs` / `editor.rs` 与 [Rust 源码](../../analysis/adlo/rust-references.md#工作区与变更引擎)。

## 工作区、Git 与预览

workspace crate 负责检测/打开、文件 CRUD、watcher、Git 快照、分支与搜索；Rune 客户端只走类型化 HTTP 调用。快照是分支、变更和安全摘要，不是独立恢复库。显式批处理路径不能缺失回退活动工作区；提交须非空，推送优先 upstream，无时用 origin/单远程；拉取仅快进。本地操作无网络超时，推送/拉取有网络超时并终止进程树。放弃前区分无提交仓库与损坏 HEAD，后者不能当作干净仓库处理。界面控制、字段与接口见 [Git 与变更源码](../../analysis/adlo/workspace.md)。

多工作区 root watcher 负责文件变化，refs/index 的单独变化走 Git 元数据 watcher；分支切换或跨基准创建会丢弃改动时先确认、受控 stash、切后刷新树、快照、预览和检索；见 [ADR 0018](../../adr/0018-multi-root-workspace-watchers.md)、[ADR 0019](../../adr/0019-git-metadata-watchers.md)。Git 可视化最早年取可达根提交中最早年份，非仓库、空仓库或不可解析时返回空值；桌面/Web 同义并清除继承的 `GIT_*`，见 [ADR 0060](../../root-cause-to-close/2026-12/progress-2026-12-27-024608.md)。

文本预览流式读取，媒体/办公走相应渲染器；两者共用请求代际，取消后的迟到响应不能覆盖激活项。浏览本地扩展的桌面能力不能映射成 iframe 特权。导航树、编辑器与回写接线见 [导航与编辑器源码](../../analysis/adlo/features/workspace-navigation-reference.md)。

## 文件树、搜索与限制

- **按目录展开**：`list_tree_children` 及预览镜像列全部直接子项，不用全局节点预算；保留 `.git`、依赖和构建目录。符号链接/junction 解析目标并用祖先循环防护；pnpm 依赖链接仅展示节点。兼容整树接口不截断，单行缓存 64 MiB 只决定能否落盘。目录展开、展开全部一层、刷新定位与检索各自有明确语义。
- **忽略顺序**：内置保护（`.git`、Adlo 日志/缓存及 debug 日志）→ 手动排除 → 启用且继承的 `.gitignore` 链。内容与文件名后端检索同义，预览镜像；手动规则按工作区。文件树显示真实目录。见 [ADR 0056](../../adr/0056-full-file-tree-and-layered-search-ignore.md)。
- **窗口**：`SearchWindow` 用 offset/limit、多探一条得到精确 `hasMore`，有服务端上限；跨语言常量和夹具约束同语义。结果打开遵守绑定工作区，watcher/激活复验处理失效。索引/快照只保留可见状态与元数据，见 [检索窗口](../../../CONTEXT.md#检索结果分页窗口search-window)。
- **遍历**：Rust 内容检索用活动忽略链剪枝，规则文件有界读取，候选按流读数到窗口或取消；显式内容路径只加载需要的祖先，保留路径规范化和 symlink 防护。证据见 [加深轮记录](../reviews/progress-2026-12-26-230650-deepening/progress-2026-12-26-230650.md)。

watcher 为 best-effort、深增量核对尚在演进；检索是文本匹配，未引入向量或 AST 索引。审批/补丁事务见 [任务治理](task-governance.md)，界面细规则见 [设计系统](../../design-system/README.md)。
