# React 模式线索（历史）

> **历史文档**：React/Tauri 前端已随全面 Rune 迁移删除；当前界面模式见 [Rust 模式线索](./rust.md) 与 `adlo/rune-app/src/`。

实现入口见 [历史 Frontend](../frontend.md)。以下仅用于历史取证，不替代 [Rust 模式](./rust.md) 或现行规则。

- **组合优先于 prop 展开**：多个域复用组件接口，面板把数据与动作拆由不同 Context 或 props 供给（见浏览器面板），避免把大量字段逐层传递为公共约定。局部 UI 留在拥有者，不强行收进 Context。
- **延迟加载与稳定槽位**：大域经 `LazyComponents` 按需加载，右面板或区域在初启时定位显隐；观察者、定时器以实际可见性/归属驱动。锁存、卸载与 RAF 清理优先于重复订阅，见 `features/terminal/`、`features/editor/` 和区域 shell。
- **动作与控制器分层**：纯函数先算选择集/状态，Controller/Hook 调度 DOM、事件或 Store，组件只画。可查找 `useKeyCapture.ts`、`useKeyboardShortcuts.ts`、`normalize` 类逻辑与 `*Controller`；业务判断勿潜入 JSX，详细目录结构以当前源为准。
- **跨端保持语义**：平台差异限于窗口/标题栏/图标与目录选择等获准范围；动态形状从共享接口和类型化返回值取，Mock 测试不证明真实 Tauri/浏览器路径都得到实现。
- **样式、焦点与文案**：颜色通过 [主题约束](../../../architecture/current/theming.md)，可访问性和菜单状态用原语义，文案经 [i18n 接缝](../../../architecture/current/internationalization.md)。布局细节先查 [设计系统](../../../design-system/README.md)而非复制此模式。

读架构时优先看实际调用的父组件与事件所有权；现有模式中明显属于历史兼容、重复订阅或硬编码颜色的部分，不当作可照抄的规范。
