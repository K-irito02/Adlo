---
description: 跨进程/跨模块常量契约：重复定义的产品数值必须各自钉值测试 + 交叉引用注释，任一侧单独改动即失败
globs: adlo/crates/**,adlo/rune-app/**,adlo/browser-engine/**
alwaysApply: false
---

# 跨进程常量契约（Cross-Process Constant Contract）

## 规则

当同一个“产品决策数值”或线协议字段必须同时存在于服务端、Rune 客户端、浏览器引擎或脚本两侧（例如服务端钳制常量与客户端分页/展示常量）时，**禁止**只靠口头约定或单侧测试。必须同时满足：

1. **交叉引用注释**：两侧常量的文档注释互相注明对方文件路径与符号名，并写明“任一侧单独改动都会失败”。
2. **两侧钉值测试**：两侧各自有单测把字面值钉死（例如 `assert_eq!(MAX_SEARCH_RESULTS, 5000)` 与另一侧 `assert_eq!(SEARCH_MAX_RESULTS, 5000)`），断言的是**字面值**而非另一侧常量；跨语言/跨进程夹具另设 JSON 形状断言。
3. **单一语义来源**：钳制区间、默认值、wire 字段名等只实现一次并复用；确需各端各一份实现时，行为必须逐边界对齐并有测试覆盖（恰好取尽、越界、钳制上下界）。

## 已有实例

- 检索结果分页窗口：`adlo/crates/workspace/src/search.rs` 的 `MAX_SEARCH_RESULTS` / `MAX_SEARCH_RESULTS_UNLIMITED` 与 Rune 客户端（`adlo/rune-app/src/` 中对应窗口常量/请求）两侧钉值，夹具锁定 `offset`/`limit`/`hasMore` 形状。
- CEF 线协议常量：`adlo/browser-engine/src/protocol.rs` 与 `adlo/browser-engine/src/wire/` 的协议版本/字段，Rune 消费端 `adlo/rune-app/src/browser.rs` 的解析与测试同步。
- 环境基线：`adlo/resources/env-baseline.json` 的版本/哈希与 `adlo/browser-engine/src/main.rs`、`adl-env` 的常量/引脚测试互相锁定。

## 为什么

双写常量在服务端 + 客户端 / sidecar 架构中是固有代价；没有钉值测试时，单侧改动会**静默漂移**（例如客户端把安全阀调到 10000，服务端仍钳到 5000，用户看到“显示全部”却只拿到 5000 且无任何报错）。钉值断言把“产品决策变更”变成“必须双侧同改的显式动作”。

## 反例（禁止）

- 在一侧断言 `assert_eq!(SEARCH_PAGE_SIZE, SEARCH_PAGE_SIZE)`（恒真，无约束力）。
- 只在一侧写注释说“与另一侧保持一致”但无测试。
- 为规避双写而把常量放进生成文件或运行时下发配置（引入启动顺序耦合，得不偿失）。
