---
description: Hint color usage spec for drag handles and dividers, neutral gray instead of accent blue
globs: adlo/rune-app/**
alwaysApply: false
---

# 提示色（Hint Color）使用规范

## 定义

提示色用于表达"位置 / 交互可能性"的悬停提示（拖拽手柄、分界线 hover/active），**不承载选中、品牌、焦点语义**。

## 核心规则

| 用途 | 必须使用 | 禁止使用 |
|------|----------|----------|
| 拖拽手柄 / 分界线 hover、active | 中性次要文字/边线 token（`text_secondary` 等） | `accent` 系蓝色（避免与选中/焦点混淆） |
| 主操作、选中态、焦点环、链接 | `accent` 系语义 token | 中性提示色 |

## 取值（亮暗主题均可见）

- 当前 token 值由 `adlo/rune-app/src/theme.rs` 维护；亮/暗两套均需满足非文本指示器对比度 ≥3:1、正文 ≥4.5:1。
- 需更强对比时可升级为 `text_primary` 级 token，不得降级为 `text_muted` 以下。
- 明度变化只走中性灰阶（白 → 灰 → 黑方向），不得引入彩色（蓝/绿/红）与语义色混淆。

## 适用场景

- 工具切换器/右侧面板/左侧栏/设置导航的 resize handle
- 编辑器/差异视图折叠或分隔拖柄
- 终端均分模式分割边界线与自由模式移动手柄
- 新增可拖拽分界线/手柄时直接复用本规范，不得重新发明悬停色

## 特殊提示警醒色 / 填充色通用规则（用户指令）

- 特殊提示、警醒、填充等场景**一律使用白 / 灰 / 黑中性色**；明度、纯度、配比由实现方自行设计，但必须同时兼顾亮、暗两个主题下的可见性（非文本指示器对比度 ≥3:1，正文 ≥4.5:1）。
- **未经用户允许，不得擅自使用蓝色（含 `accent` 系）或其他彩色**作为上述场景的颜色；需其它颜色时先与用户确认。
- 选中态、焦点环、主操作、链接等承载语义的场景仍走 `accent` 系，不与本条中性提示色混用。

## 相关文件

- [design-system.md](./design-system.md) — 设计系统入口
- [tokens.md](../../docs/design-system/foundations/tokens.md) — 文档侧规范
- [theme.rs](../../adlo/rune-app/src/theme.rs) — Rune 主题与 token 定义
