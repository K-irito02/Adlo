# 新增 IPC 域

按功能从后端到界面接线；共享形状和规则归 [桥接规则](../../.agents/rules/bridge-four-implementation-pattern.md)、[壳层边界](../../.agents/rules/tauri-shell.md)与 [工程约束](constraints.md)。本清单用 `env`、`storage`、媒体预览与 `mediaSession` 作不同策略的入口，实际类型以现有代码为准。

## 后端与接口

- [ ] 业务放独立领域包，由 handler 做解析/状态/错误映射。启动服务端时注册模块、路由与所需共享状态（含测试初始化），不把业务塞进 Tauri 壳。加接口前确认是业务 HTTP/WS 还是壳层独有的窗口/系统动作；不是每个 Command 都需要一份独立 HTTP 路由。
- [ ] 独有桌面操作以类型化 `#[tauri::command]` 暴露，更新权限清单与 capability 引用；底层输入、范围与返回类型明确。允许的 `Error` 编码与前端翻译分开。新形状跨 Rust/TS 时维护规范中的序列化镜像和测试。
- [ ] 媒体读取用**按需流/受控 URL 并支持 Range**；不要把整份文件换回 base64 同步 IPC。浏览器无此系统能力时仍给用户可理解的结果，不以“只看旧 UI 路径”忽略可用性。
- [ ] `frontend/src/shared/ipc/<domain>.ts` 声明接口与结果；经 [统一导出](../../adlo/frontend/src/shared/ipc/index.ts)及 [DigitalLifeBridge](../../adlo/frontend/src/shared/ipc/digital-life.ts)接线。现有方法之间可复用 DTO；写失败结构不引入第二个返回标准。

| 策略 | 形状要求 |
| --- | --- |
| Tauri / HTTP | 系统域走 `invoke()`，业务域可继承 `createHttpBridge()` 的 HTTP 实现；有单独错误包装的路径不跳过 |
| Preview | HTTP 可达用真实服务；保留已规约的显式覆盖和失败状态。可以回退 mock 的域，不等于 `app`、终端或存储重启都可假成功 |
| Mock | 覆盖真实形状及可控成功/失败；不依赖后端是测试能力，不冒充已验证其他模式的正确性 |
| 仅桌面能力 | 返回 `supported: false` 并 no-op；例如 SMTC 的控制回到浏览器页面的 `navigator.mediaSession`。原生事件要有相应订阅与无能力端处理，不能只实现按钮函数 |

## 从状态到用户反馈

- [ ] 只有跨组件共享的内容进 [Store](../../adlo/frontend/src/app/stores/slicedStore.ts) 与 [类型](../../adlo/frontend/src/app/stores/StoreState.ts)；局部 UI 留组件。跨切片动作接入现有调度，读取/取消/错误使用所属 store 的状态和代际，持久字段登记 [中心登记表](../../adlo/frontend/src/app/stores/persisted/registry.ts)。按工作区删除同其键控子表一起处理。
- [ ] 在 `features/<domain>/` 实现；特权通过桥接而非直接依赖后端包。`supported` 之外的动态 UI 分支只限规则批准。按钮的进行中/禁用态、空态、键盘、主题和双端表现一起实现。
- [ ] 新增设置组时，同步导航/设置组件注册、重置清单与组级 diff、索引锚点，确保“恢复默认”、只读来源和页内搜索看到的是同一组。组索引位置见 [设置源码](../../adlo/frontend/src/app/components/settings)与对应测试，别只改 nav。
- [ ] 新域用中英成对字典并在两侧入口导出；复用 `useTCopy` 的能力，错误码走后端/桥接，UI 呈现本地化文本。运行仓库的 i18n 检查；增加语言、日期格式时同步 locale 能力。

## 变更现有共享形状与测试

- [ ] 对已有 DTO（如 `AppInfo`）新增字段时，要追踪 Rust 类型和序列化断言、内核构造/壳与服务端填充、TS 镜像、Mock/Preview 快照及测试工厂。测试工厂用 `createAppInfo` 而非复制整份夹具；字段缺失的 case 仍验证真实形状。
- [ ] 后端测试覆盖非法载荷、缺参/权限、成功路径；桥接测试确认同一数据形状，组件通过注入假桥断言行为与失败路径；序列化/跨语言夹具另外验证两端一致。参照 [IPC 契约测试位置](../../adlo/frontend/src/shared/ipc)和 [源码测试模式](../analysis/adlo/patterns/testing.md)。
- [ ] 跑定向测试，再验证受影响的真实应用入口；最终按 [质量门禁](../../.agents/rules/quality-gates.md) 的本地增量要求收口。常见漏项：类型声明了却未汇集/挂载、HTTP 有路由但 Preview 没选择策略、设置可导航却没有组件或重置接线、Rust 改了而 TS/Mock 仍是旧形状。复用时首先查这四处，再查行为回归。
