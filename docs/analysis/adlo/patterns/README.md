# 源码模式

这些文件只保存能够从实现核对的模式线索：为什么这样做、在哪里看、什么情况下不适用。新增规范进入对应规则，模式页不复述；通用分层和前后端约定见 [开发约束](../../../development/constraints.md)。

| 线索 | 查哪里 | 先核对的例外 |
| --- | --- | --- |
| Rust 进程、路径、错误和 SQL | [rust](rust.md) | 异步/阻塞边界、安全路径与可恢复的跨资源写操作不能只凭抽象判断 |
| 单元、集成和无头场景 | [testing](testing.md) | 行为/承载环境决定层次；Rust 单测、Node 脚本测试、`e2e:rune` 与真实窗口的通过条件不同 |
| 历史 React 组件与 Zustand | [react](react.md) · [zustand](zustand.md) | **历史**：React/Tauri 前端已删除，仅保留给历史审查取证 |

定位具体目录或函数看 [源码地图](../README.md)；找规则全称看 [RULES](../../../../RULES.md)与 `.agents/rules/` 的对应条款。
