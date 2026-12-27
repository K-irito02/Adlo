# Adlo 源码地图

源码根是 [`adlo/`](../../../adlo/README.md)。本目录是面向查阅的分层导航，不追抄版本、数模块、依赖全表或每个符号；找到职责入口后按需展开。现行设计以 [架构说明](../../architecture/current/README.md)为准，规范以 [规则](../../../RULES.md)为准。

| 我要找 | 入口 |
| --- | --- |
| 一个功能或文件的落点 | [Renderer](./frontend.md) · [Rust 入口](./rust-references.md) |
| Store、三种桥接口、i18n、布局 | [状态与桥接](./frontend.md#状态与桥接) · [UI 与文案](./frontend.md#界面与文案) |
| 工作区、Git、预览、编辑与导航 | [工作区与编辑器](./frontend.md#工作区与编辑器) · [工作区补充](./workspace.md) · [导航和 diff](./features/workspace-navigation-reference.md) |
| 终端、浏览器、系统工具 | [Renderer 功能域](./frontend.md#功能簇) · [终端补充](./features/terminal-reference.md) · [浏览器补充](./features/browser-reference.md) |
| 共享机制与测试写法 | [源码模式](./patterns/README.md) |
| 如何验证、怎样核对证据 | [验证与边界](./operations.md) |

## 查阅约定

- 先按产品层或功能域定位，之后才进入文件、导出符号与调用路径。符号、调用链、影响面优先用 CodeGraph；字面量如 i18n key 或 CSS selector 用 grep；单文件才直接读源码。
- 工具链、许可、兼容范围和入口版本以 [实现工作区说明](../../../adlo/AGENTS.md)与各包清单为准。JSON 描述符、生成类型和数据结构由源文件拥有，不复制到导航中。
- [编码模式](./patterns/README.md)保存少量可复查的非平凡做法；“推荐”不是额外规则。终端的 xterm 历史来源见 [旧版终端版本](https://github.com/K-irito02/Adlo)，现行入口仍从本页定位，运行入口与持久化边界分别在 [终端设计](../../architecture/current/terminal.md) 与 [开发手册](../../development/guide.md)。
