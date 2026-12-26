# 执行计划 · 2026-12-26 加深候选

> 状态真源：本文件 + [README.md](./README.md) 的状态表 + 进度文件 `docs/architecture/deepening/2026-12/progress-2026-12-26-064713.md`。按用户选定顺序推进，每完成一项跑该层验收并单独提交。
>
> 执行状态：等待用户选择候选。

## 顺序与理由（若全选或按推荐顺序）

| 序 | 候选 | 理由 |
| --- | --- | --- |
| 1 | 01 浏览器事件去重按 tab 收一份（B-22） | 唯一的用户可感知正确性缺陷（重复标签 / 双宿主同页吞地址 / 标题 / 图标事件），同时清无界 favicon 缓存、4 把全局锁收一处；跨平台可测 module，范围集中，先建立回归基线 |
| 2 | 02 插件自动注入先过标签激活闸（B-23） | 独立于 01；默认标签页每次导航省 1 次本地 HTTP + 全插件清单/脚本读盘 + JSON 解析；已有 31,892 B 内置脚本基线，改动集中在宿主适配层 + 端点参数 |
| 3 | 03 工作区搜索收成单趟遍历（B-39） | 独立于前两项；每次 `search_text` 两趟全树遍历 + 每文件一次冗余 stat，融合 `.gitignore` 收集与惰性扫描、早停；约 100 行遍历逻辑收一处，接口不变；需要合成仓库计数 / 计时基线，放最后 |

> 用户选定子集时按其选择顺序执行；上表顺序只作建议，不强制。

## 每项完成定义

1. 行为变化有红绿测试（或删除类改动有门禁 / 引用检查兜底）；性能候选记录改前 / 改后测量（命令、环境、数字），无实测不宣称提升。
2. 受影响测试绿：Rust 改动 `cargo test -p adl-browser` / `-p adl-plugin -p adl-server` / `-p adlo --bins`（按候选）；前端改动 `pnpm --dir adlo/frontend run test:one -- <file>`；脚本改动 `node --test`。
3. 类型与格式：`pnpm --dir adlo/frontend run check:slice`（未提交小改动）或 `check:round`；完整 `check:changed` 只在 P4 退出前与 P6 提交前跑。
4. 文档同步：行为 / 契约 / 术语变化更新 `CONTEXT.md`、`GLOSSARY.md`、`docs/architecture/**`、ADR（按需，P5 统一表态）。
5. 提交：`type(scope): <summary>`，一项一提交（修复与文档分开）；不绕过 pre-commit、不自动 push。
6. 涉及桌面路径时按每项卡片「after 之后，请这样验」走桌面与浏览器模式。

## 各候选落地要点

### 01 浏览器事件去重状态按 tab 收成一个 module（B-22）

- 新增/收拢一个跨平台可测的浏览器事件/元数据状态 module：per-tab 持有 url-changed（4s）、meta（2s，url/title/favicon 三元组）、history（500ms）去重状态（单锁）；有界 favicon 缓存。
- `navigation_handler` 带 tab 身份（`browser_webview_setup.rs:346-362` 传 `tab_id`）；`webview2_postmessage.rs` / `webview2_title.rs` / `webview2_favicon.rs` / `webview2_history.rs` 统一委托该 module，不再各自拼全局静态；`webview2_message::shared` 的去重静态删除。
- 清理：`browser_webview.rs:209-214` 与 `commands/browser.rs:751-755` 的 `cleanup_history_dedup` 升级为清理该 tab 的全部去重状态；favicon 缓存有上限（按条目数或 LRU，与 12-19 站点元数据缓存口径一致）。
- 测试：跨 tab 独立性（A/B 同 URL / 同 title 2s 内各发 1 次）、同 tab 重复抑制、history back/forward 仍可回头、销毁后 per-tab 条目/缓存清除、favicon 缓存上限；现有 `browser_events.rs` 测试保留/迁移。`webview2_message::shared` 从 `cfg(windows)` 拆出可测。
- 验证：`cargo test -p adl-browser`；桌面按卡片步骤双标签复验（用户 / e2e 补证）。
- 注意事项：不改前端事件契约（`tauri-browser.ts` 的 `tabId` 形状）；跨方法去重（postMessage/title/favicon 同 tab）需保持同 tab 去重语义；silent WebView 使用独立 tab id（`silent_<id>`）也要清理。

### 02 插件自动注入先过标签激活闸（B-23）

- `inject_for_page` 在 `claim_injection_slot` / HTTP 之前取 `active_plugins_for_tab(tab_id)`：空则直接返回；非空时把 ids 传给 `/plugin/content-scripts`。
- `ContentScriptBody` 增加可选 `ids`（或等价字段）：提供 ids 时服务端只对每个 id 调 `content_scripts_for(id, &url)`（保持内核 tab 无关、排序稳定）；单 `id` 路径不变。`content_scripts_for_all` 若无调用方则删除（未发布阶段不做兼容层）。
- 宿主收到响应后只对返回的激活插件 `apply_evals`；保留 `plugin_inject_content` / `plugin_toggle_activation` 的显式单 id 行为与错误映射。
- 测试：`crates/server/src/handlers/plugin.rs` / `crates/plugin` 端点与内核用例（ids 列表、未知 id、空列表、预算仍生效）；`plugin_content.rs` 自动注入闸：未激活 fetch 调用 0 次、激活集合只请求对应 ids；`plugin_activation.rs` 既有测试保持绿。
- 验证：`cargo test -p adl-plugin -p adl-server`、`cargo test -p adlo --bins`；桌面按卡片步骤看日志/计数（无激活 0 次请求；激活后仅该插件注入）。
- 注意事项：2026-12-05 设计 §6.2「内核不知道标签页」保持；`inject_for_page` 的 `skipped` 仅 debug 日志，改后不再记录未激活原因；对外无行为变化（激活插件仍注入、新标签不继承）。

### 03 工作区搜索收成单趟遍历（B-39）

- `search_text` / `search_text_async` 改为单趟 DFS：进入目录时读该目录 `.gitignore` 并累积规则（保持根在前、深层在后的前缀语义），按手动忽略 + `.gitignore` 剪枝目录，遇候选文本文件即流式扫描，收满 `limit + 1` 条即停；不再先 `load_gitignore_chain` 全树 walk 再 `collect_text_files` 第二次 walk，也不预先具体化 50k 候选 `Vec<PathBuf>`。
- 遍历用 `DirEntry::file_type` 判断文件/目录，避免 `is_text_file(root, relative, u64::MAX)` 再 `fs::metadata` 一次；只在需要大小上限（retrieval）时 stat；`is_text_file` 的扩展名过滤语义保持一致。
- `search_in_files` 每次只加载相关路径的祖先 `.gitignore`（保持祖先排除语义），不再整树重读；`load_gitignore_chain` 如仍有调用则保留为薄 helper，否则删除/收编；保持 `search_text` / `search_text_async` / `search_in_files` 公共签名与 `SearchWindow` / `SearchFilter` 契约不变（`handlers/workspace.rs` 无需改）。
- 测试：`cargo test -p adl-workspace` 既有 search / gitignore / prune 测试保持绿；新增用例：被忽略目录内的 `.gitignore` 不被读取/不影响结果、首文件命中后不再遍历剩余目录（注入计数或 fixture 断言）、`search_in_files` 祖先规则一致、无命中仍返回空页。
- 性能测量：生成合成仓库（2k 目录 / 20k 文件 + 被忽略的大目录），对 `search_text` 记录 `read_dir` / `metadata` 调用次数（测试计数缝）与墙钟（改前 / 改后），「首文件命中」与「无命中」两种查询各跑多次；记录到进度文件与轮次 README。
- 验证：`cargo test -p adl-workspace`、`cargo test -p adl-server`（search handler 既有测试）；桌面与浏览器预览检索行为一致（结果、分页、忽略规则）。
- 注意事项：ADR-0056 忽略分层语义保持；预览 dev 服务 TS 检索不在本项范围（留 B-46）；P5 同步 `workspace-and-retrieval.md` 检索实现说明。
