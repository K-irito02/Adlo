# 技术选型

当前基线由 [实现工作区说明](../../../adlo/AGENTS.md) 与仓库清单持有。本页只记选择理由和适用边界，不复制版本号。

| 选择 | 理由与约束 | 适用边界 |
| --- | --- | --- |
| Tauri 2.x + 系统 WebView2 + Rust | OS WebView 承载 DOM，Rust 统一文件、进程、SQL 边界；capability/permission 提供细粒度权限，通用 IPC 仍须检查 | 桌面专属能力需有浏览器路径；嵌入身份不等于网页登录获批 |
| Rust 类型、`serde`、TypeScript | 错误和契约显式；跨语言镜像与序列化需契约测试，不能认为一端类型保证另一端一致 | 结构化校验由既有生成流程和契约维护 |
| `tokio` + `reqwest` | 异步网络与调度；阻塞 I/O 应 `spawn_blocking`，后台负载有界 | 路由、渠道与权限由领域层负责，不能仅靠异步运行时阻止阻塞 |
| `rusqlite` + 版本化迁移 | 本地数据库事务、可控依赖和存储路径；无须给每张表引入异步映射 | 参数绑定、恢复与迁移仍需实现，Client 永远不持任意 SQL |
| React 19 + Vite + TypeScript + Zustand | 多面板共享交互状态，切片、细粒度选择器及中心持久化接入；实现入口见[前端源码](../../analysis/adlo/frontend.md#状态与桥接) | UI 状态不等于业务真相、数据库或凭据 |
| CodeMirror 6、markdown-it、starry-night | 编辑/差异与 Markdown 预览各自独立，使用相同主题与语言约定 | 组件和第三方对象均不能自建无约束外观状态 |
| `tracing`、`notify` | 结构化日志与事件驱动文件变化，不以轮询模拟推送 | 推送后仍需策略校验与处置 |
| `keyring` + 加密文件降级 | 优先 OS 凭据库；在无可用 keyring 环境提供受控替代 | 回退文件不是默认共享凭据库，权限和清理范围见[约束](../../development/constraints.md) |
| `@wdio/tauri-service` + embedded WebDriver | 真窗口/原生交互的窄化冒烟，按需用 debug + `e2e` feature | 不进入默认打包能力，不替代真实双端对照；[入口](../../../.agents/skills/desktop-e2e-wdio/SKILL.md) |
| 浏览器预览与 Playwright | 快速迭代与网页调试；语义/视觉回归按场景选 | 与桌面子 WebView 原生路径不同，不能互相充数 |

环境获取与桌面启动见 [环境依赖](env-dependencies.md)；依赖升级和门禁见 [开发手册](../../development/README.md)。这些选择可在具体场景被替代，必须保留行为契约与证据。
