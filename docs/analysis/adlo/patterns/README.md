# 源码模式

这些文件只保存能够从实现核对的模式线索：为什么这样做、在哪里看、什么情况下不适用。新增规范进入对应规则，模式页不复述；通用分层和前端/后端约定见 [开发约束](../../../development/constraints.md)。

| 线索 | 查哪里 | 先核对的例外 |
| --- | --- | --- |
| React 组件、状态边界、DOM 事件 | [react](react.md) | 中心标签的动态组合、非受控原生 video/canvas 和第三方编辑器有独立生命周期 |
| Rust 进程、路径、错误和 SQL | [rust](rust.md) | 异步/阻塞边界、安全路径与可恢复的跨资源写操作不能只凭抽象判断 |
| Zustand 与持久化 | [zustand](zustand.md) | 临时派生、异步竞态与按工作区清理有具体所有权，不用一个 selector 包办 |
| 单元、组件、契约和 E2E | [testing](testing.md) | 行为/承载环境决定层次；native Tauri、浏览器和 HTTP Mock 的通过条件不同 |

定位具体目录或函数看 [源码地图](../README.md)；找规则全称看 [RULES](../../../../RULES.md)与 `.agents/rules/` 的对应条款。
