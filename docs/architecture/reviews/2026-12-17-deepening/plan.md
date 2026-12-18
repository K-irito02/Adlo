# 执行计划 · 2026-12-17 加深候选

> 状态真源：本文件 + [README.md](./README.md) 的状态表。按用户选定顺序推进，每完成一项跑该层验收并单独提交。
>
> 执行状态：12/12 已落地（见 README 状态表与各候选提交）；Phase 4 双轴审查 R1/R2 已收口（见 README 审查与收口）。

## 顺序与理由（若全选或按推荐顺序）

| 序 | 候选 | 理由 |
| --- | --- | --- |
| 1 | 08 worktree 技能哈希快路径 | 范围最窄（2 个工具脚本 + 测试）、实测收益最大（10.3s / 8.65s → 秒级），先建立绿色基线与实测方法 |
| 2 | 07 `check:changed` 类别门控 | 纯性能 + 门控表单一化，实测约 4.2s/次的无谓全仓扫描；同为工具链，与 08 互不交叠 |
| 3 | 06 脚本 git-scope | 收敛 ~10+ 门禁脚本的 git/base 逻辑；依赖 07 的类别计划与测试形态，放其后避免二次改动 |
| 4 | 05 菜单面 module | 影响面约 10 个菜单组件但规则单一，含 1 个已确认的可见位移 bug；为浏览器/前端收口热身 |
| 5 | 04 浏览器打开入口 | 小范围 store helper，依赖浏览器面板现有测试；与 05 独立 |
| 6 | 12 默认浏览器状态与轮询 | 最近功能热点；改 Rust 命令 async + 前端隐藏暂停 + 桥接字面量收口；需要真实桌面验证 |
| 7 | 01 插件目录 / 列表 / 搜索模型 | 插件簇地基：模型先统一，后续 02 / 03 才能共享同一份视图与状态语义 |
| 8 | 02 插件拖放纯 resolver | 依赖 01 的模型状态形状；纯化后可删掉重复校验与大批 DOM 夹具 |
| 9 | 03 插件沙箱 / 总线 | 依赖 01 / 02 稳定插件与授权语义；涉及能力表 / SPEC / 内核 capability，需 grilling 定案 |
| 10 | 09 环境依赖描述符 | 跨 Rust / TS / 诊断 / mock 的大收敛，收益高但设计面广，放后便于用已落地项验证门禁 |
| 11 | 10 harness 进程托管与脱敏 | Rust 域独立于前端；收敛重复管线并加强日志脱敏，需本地子进程测试 |
| 12 | 11 harness mock 规则对齐 ADR-0042 | 依赖 10 的 harness 边界清晰后再改 mock；需先处理 ADR-0042 漂移与 parity 测试 |

> 用户选定子集时按其选择顺序执行；上表顺序只作建议，不强制。

## 每项完成定义

1. 行为变化有红绿测试（或删除类改动有门禁/引用检查兜底）；性能候选记录改前 / 改后测量（命令、环境、数字）。
2. 受影响测试绿：前端 `pnpm --dir adlo/frontend run test:one -- <相关文件>`；Rust 改动 `cargo test -p <crate>`。
3. 类型与格式：`pnpm --dir adlo/frontend run check:review`（静态 + Rust fmt/clippy）；提交前必要时 `check:slice`；完整 `check:changed` 只在 P4 退出前与 P6 提交前跑。
4. 文档同步：行为/契约/术语变化更新 `CONTEXT.md`、`GLOSSARY.md`、`docs/architecture/**`、`docs/design-system/**`、ADR（按需，P5 统一表态）。
5. 提交：`type(scope): <summary>`，一项一提交（修复与文档分开）；不绕过 pre-commit、不自动 push。

## 各候选落地要点

### 01 插件目录 / 列表 / 搜索模型

- `pluginTreeModel.ts` 成为分类归属、深度优先序、同级顺序、墓碑与状态文案的唯一归属；`PluginList.tsx` 的分组/排序复写删除，改为消费同一视图模型（显式 `includeEmptyGroups` 保留列表跳过空组语义）。
- 状态点 class / label、墓碑摘要构造收进同一呈现模块；`PluginsPanel` 的 `restorableBuiltins` 与回调稳定化，避免无关渲染触发 `useMemo` 重算。
- 测试：模型接口的行为断言覆盖树 / 列表 / 搜索三模式期望与空分类 / 墓碑；旧重复模型测试合并。

### 02 插件拖放纯 resolver

- 新增纯 `resolvePluginDrop(state, payload, anchor, zone, geometry)`，复用 `pluginCategoryOrder` 的父子/环/索引规则；`usePluginTreeDnd` 只保留 DOM 量测、指针捕获、ghost 与 gap 最近行。
- 保留 25% 行带阈值为 adapter 参数（与 `@features/dnd/rowZone` 20% 的有意差异不变）。
- 既有 4 个 DOM 夹具用例迁移为 resolver 行为夹具 + 少量指针/iframe 集成用例。

### 03 插件沙箱 / 总线

- `PluginSandbox` 监听器按帧身份（plugin id + url / mount）稳定；请求处理时经 ref/store 读取当前 grants；仅卸载/换帧丢弃应答。
- 能力表：宿主 `plugin-bus.ts` 与 SDK `manifest.ts` 同一映射；translate 模型管理给显式能力或限内置翻译插件身份；`translate.uninstall` 要求显式 source/target。
- grilling 需定：新增能力 ID（如 `translate.models`，ADR-0044 只增）vs 限内置插件 ID；SPEC 与内核 capability 测试同步。

### 04 浏览器打开入口

- 在 store/actions 侧新增 `openBrowserUrl({ url, title, workspaceId, location })`：建标签、center 则 `centerShowBrowserTab`、panel 则 `navigateRightTool('browser')`，返回 tab id。
- 迁移 `openIncomingTarget` / `openUrlByMethod` / `openLocalFileInBrowser` / `openUrlInCenter`；`browserDownloadsSlice` 用返回 id 替代回读 `browserActiveTabId`。
- 保留 ADR-0053 落点规则与 ADR-0031 新窗口跟随发起标签语义；现有断言两次 store 调用的用例迁到 helper 接口。

### 05 菜单面 module

- 一个菜单面 hook/组件拥有 ref、layout 阶段 8px 钳制、outside-click/Escape（可选关闭滚动）、与 `MenuScrollArea` 组合。
- 迁移 `ContextMenu`、`treeEntryMenus` 消费方、`BrowserDownloadContextMenu`（去掉 useEffect 改 style 的事后钳制与 setTimeout 监听）、`WorkspaceChangesMenu` 等。
- 保留 `ContextMenu` 提示卡 / autoFocus、`data-menu-id`、`data-menu-btn-id` 豁免。

### 06 脚本 git-scope

- 新增 `adlo/scripts/lib/git-scope.mjs`：`createGit`（清 `GIT_*`、`core.quotepath=false`、`maxBuffer`）、`resolveRepoRoot`、`resolveBase`（单一默认策略）、`changedFiles`、`parseAddedLines`。
- 迁移 `check-changed` 与 diff 门禁脚本；`--base` 传播到全部 diff 检查（`check-css-architecture` / `check-css-vars` / `check-dead-code` / `check-no-cjk-source` / `check-i18n-orphans` 等）。
- 同步 `check-gate-composition.test.mjs` 与 `quality-gates.md` / `commands.md` 的规则描述（P5）。

### 07 `check:changed` 类别门控

- 导出 `planForChanged({ changed, options })` 纯函数：按 ts/css/docs/rust/mjs 类别产出步骤与测试计划；`check:changed` CLI 只执行计划。
- 全仓零基线检查留在 `check:repo` / pre-commit；pre-commit 的 `HAS_*` 与同一张表对齐或委派。
- 测量：docs-only 与 TS-only 改动的步骤清单与墙钟（改前 / 改后）；`check-gate-composition.test.mjs` 改行为断言。

### 08 worktree 技能哈希快路径

- 先给 `planWorktreeSkills` / hashing / git 调用加临时计时确认拆分；再实现单次遍历（文件表 + 最新 mtime）、`(path,size,mtime)` digest 缓存、`planTreeWrite` 复用 desired digest、每工作树 git 结果复用。
- 语义不变量：最近修改副本胜出、±1s 同窗内容不同为冲突、linked 目录不动、单工作树跳过、`--check` 确定性。
- 测量：`node adlo/scripts/worktree-env.mjs --all` 与 `node adlo/scripts/skills-worktrees-sync.mjs --check` 改前 / 改后（对照 10,342 ms / 8,651 ms）。

### 09 环境依赖描述符

- 一份依赖描述符表（key、宿主名/marker、基线字段、支持来源/自定义路径、wire 形状校验、文案 key、可安装性）驱动 Rust 常量/校验/provider 选择、TS 行元数据、诊断顺序、mock fixture 与 `isWellFormedEnvStatus`。
- provider 特有检测仍留 provider（带能力声明，不藏进另一处 `match`）；跨语言先做同源表 + parity 测试，必要时再生成 TS 常量。
- 测试：表驱动一致性 + 新增 key 缺项检测；既有 provider 测试保留。

### 10 harness 进程托管与脱敏

- 删除 `webapp-host` 本地 `strip_ansi`/`redact_*`/`extract_launch_url`/`is_loopback_url`/`spawn_capturing`/`drain_and_watch`/`spawn_and_wait_ready`/`check_port_fast` 重复实现，改调 `adl_hosted::proc_host` 参数化接口。
- 保留系统 dsh 的端口探测顺序 `[DSH_DEFAULT_PORT, pick_free_port]`；强脱敏覆盖 `token/key/secret/password/authorization` 的 URL/参数形式。
- 测试：脱敏用例（含 `key=`/`secret=`/`password=`）、marker/loopback/URL 提取、端口顺序、`.cmd` 回退。

### 11 harness mock 规则对齐 ADR-0042

- mock 缩成 fixtures + 共享纯规则层：删除重复 semver/catalog/source-resolution 或改为调用同一纯 TS port；`latestPrerelease` 取预发布桶首（不依赖 `dist-tags.beta`），补 `prereleaseUnknown` 语义；mock-env 托管路径 fixture 更新到 `env-hosted/node/installed/<v>/node.exe`。
- 测试：Rust↔TS 固定 fixture 对照（dist-tags 滞后 / 缺时间戳 / pre 桶）；更新 mock 测试与 `mock-opencode.ts` 相关断言。

### 12 默认浏览器状态与轮询

- `commands/default_browser.rs` 四个命令改 `async` + `spawn_blocking`（核对 `ShellExecuteW` 等可 off-thread）；`BrowserDefaultSettings` 轮询仅在 `visibilityState==='visible'` 时运行（focus/visible 触发刷新）；隐藏时零轮询。
- `shared/ipc/unsupported.ts`（或 window.ts）导出唯一 `UNAVAILABLE_DEFAULT_BROWSER_STATUS` 工厂；httpBridge/mock/preview/tauri fallback/组件共用；删除 preview 冗余覆盖；常量收一处。
- 验证：`bridge.test.ts`、轮询 fake timers 测试、registry/shell 注入 port 的 Rust 测试；桌面真实设置切换与 `default_browser_get_status` 调用次数 / 耗时测量（改前 / 改后）。
