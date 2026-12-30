# Frontend 源码（历史）

> **历史文档**：`adlo/frontend/`（React + Vite + Zustand）已随全面 Rune 迁移（ADR 0071/0074）删除。当前 Rune 桌面/Web 同源壳源码见 [`adlo/rune-app/src/`](../../../adlo/rune-app/src/lib.rs) 与 [rune-app/README.md](../../../adlo/rune-app/README.md)；本页仅保留给历史提交/审查取证，不代表当前实现。

路径相对 `adlo/frontend/`；功能名是源码目录的分组提示，具体子文件按调用点阅读。

## 入口与组织

`src/main.tsx` 启动，`src/app/App.tsx` 组装全局 Provider、错误边界与延迟加载；`vite.config.ts` 和 `package.json` 持有别名、插件与构建配置。功能实现放 `src/app/features/<domain>/`，只被多个域复用的交互放 `components/`，跨组件外观规则见 [设计系统](../../design-system/README.md)。

`src/app/regions/` 是区域壳：[TitleBar](../../../adlo/frontend/src/app/regions/TitleBar.tsx) 组合菜单/中心标签/窗口控制，[CenterPane](../../../adlo/frontend/src/app/regions/CenterPane.tsx) 承载普通中心标签及入口页，[LeftSidebar](../../../adlo/frontend/src/app/regions/LeftSidebar.tsx) 承载剪贴板与系统监视，[RightPanel](../../../adlo/frontend/src/app/regions/RightPanel.tsx) 切工具，保留不同面板导航模式的挂载状态。窗口控制、dirty 文件/提示等状态由对应区域消费，不造全局代替，接口可见性见 [宿主设计](../../architecture/current/terminal.md)与[浏览器设计](../../architecture/current/builtin-browser.md)。

## 功能簇

| 需求 | 源码根（`src/app/` 下） | 取用提示 |
| --- | --- | --- |
| 工作区、树与编辑 | `features/{multi-workspace,workspace-file-tree,workspace-changes-tree,file-tree,tree,outline,file-tree?,editor,preview,workspace-settings}/` | `features/workspace-browser/` 是嵌入式浏览视图；功能命名不是唯一架构判断，具体见[工作区与编辑器](#工作区与编辑器) |
| 变更与 Git | `features/{diff-viewer,patch-review,git-visualization}/` · `commands/` | Patch 状态另外在 Store；编辑器/差异共用的小工具见 `features/diff-viewer` |
| 中心与终端 | `features/{center,terminal,workspace-terminal}/` · `components/terminal/` | 渲染器、模型、协议、布局和输入各有目录，优先[终端补充](./features/terminal-reference.md)与[架构](../../architecture/current/terminal.md) |
| 浏览器 | `features/{browser,browser-tree,browser-settings,bookmarks}/` | 宿主集成与目录复用分开，见[浏览器补充](./features/browser-reference.md) |
| 剪贴板与系统 | `features/{clipboard-history,system-monitor}/` · `lib`-级通用工具按调用定位 | [剪贴板架构](../../architecture/current/clipboard-history.md)；监控/系统入口从使用点找 |
| 宿主与环境 | `features/{dsh,harness,opencode,environment,network,update}` | 更新目录以源码中的 `update/` 为准，harness 共享卡片、工具适配器、环境模型分开，见 [环境设计](../../architecture/current/env-dependencies.md) · [更新设计](../../architecture/current/update.md) |
| 设置与管理 | `features/{storage-settings,about,plugins}/` · `regions/right-panel/panels/` | 插件、更新和部分能力按源码目录真实名称定位，命名可能更新；Storage 见[存储](../../architecture/current/storage.md) |
| 命令/快捷键 | `commands/defaultCommands.ts` · `src/shared/keybinds.ts` · `hooks/useKeyboardShortcuts.ts` | 注册表是分发和快捷键展示来源，平台/输入法边界见对应规则 |

插件相关组件位于 `features/plugins/`；按调用点确认具体文件。表中分组的重点不是把每个目录重复列全；完整目录只在 `features/`，按业务所在位置的 `index.ts` 和注册引用决定文件。

## 状态与桥接

- **单 Store**：[slicedStore.ts](../../../adlo/frontend/src/app/stores/slicedStore.ts) 合并切片和动作；[StoreState](../../../adlo/frontend/src/app/stores/StoreState.ts) 是类型，`selectors.ts` 派生状态，`slices/` 在本地拥有状态与生命周期，`actions/` 负责跨切片调用。对象选择器按需 `useShallow`，真实计数从合并入口查，不用文档数作约定。本地持久化经 `stores/persisted/registry.ts`；读取保持 storage schema 和 fallback，清理按所有者剪枝。
- **持久化剪枝（中心标签）**：`stores/persisted/pruneWiring.ts` 在 `browserCloseTab` 等标签集合变化后执行 `runPrune`，调用 `prune.ts` 的 `pruneCenterTabs`；中心标签动作要先解除或迁移中心标签引用再关闭底层标签，否则有工作区时悬空中心标签会被剪掉并另建入口页。
- **接口与三个运行桥**：`src/shared/ipc/` 是类型化接口，`tauri-bridge/` 实现桌面策略，`preview-bridge/` 处理浏览器与真实后端可回退，`httpBridge.ts` 提供语义化 HTTP 调用，`mock-bridge.ts`+`mock/` 提供测试内存实现。共享的桥接方法形状不是所有后端能力，具体接线见 [开发清单](../../development/adding-an-ipc-domain.md)。
- **IPC 返回/错误**：成功与失败用类型化结果，错误在边界消费成用户消息；Action 更新 loading/error 时避免遗漏 finally 或让错误覆盖成功。`typedErrors.ts` 与 `cacheHelpers.ts` 分别持有映射和写 Store 的工具；不要把异常吞成默认成功。

## 工作区与编辑器

工作区状态包含 active workspace、树缓存/展开状态和选择，文件和变更树使用 `FileNavigatorShell` 所在区域外壳；编辑器与差异的底层面板分别有自己的状态守卫，拒绝一次编辑不会自动清掉另一个文档。存盘链在 `stores/editorSavePipeline.ts`，新读盘与旧保存结果按代际排除回声，见 [任务治理/恢复](../../architecture/current/workspace-and-retrieval.md)与 [导航和 diff](./features/workspace-navigation-reference.md)。Markdown、Office、媒体预览在 `features/preview/`，图标、控件与外层外壳在 `components/`。资源 URL 与 Range、文件转换/权限边界由 [工作区设计](../../architecture/current/workspace-and-retrieval.md)持有，显示失败不能回退成绕过服务端读盘。

## 界面与文案

`src/app/i18n/{zh-CN,en-US}/` 的领域模块通过入口展开，`TCopyContext` 与格式化工具供组件消费；`resolveLanguage.ts` 解析用户/OS 语言，新增文案需同域成对声明，见 [i18n 架构](../../architecture/current/internationalization.md)。主题消费由 CSS 变量与 [设计系统](../../design-system/README.md)持有；共享控件样式在 `src/styles/components/`，区域样式在 `src/styles/regions/`，功能自有样式随 feature 同目录。菜单及 Tooltip、拖拽、卡片滚动、焦点与键盘交互统一在可复用组件；功能自己的 DOM 只负责语义和内容，并用公共模式避免模式间冲突。
