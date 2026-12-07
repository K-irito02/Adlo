# Adlo Plugin Spec (APS)

Adlo 自研插件系统的规范与文档索引。规范与实现解耦：第三方宿主按 [SPEC.md](./SPEC.md) 即可接入。

## 文档

| 文档 | 内容 |
| --- | --- |
| [SPEC.md](./SPEC.md) | APS 0.1 规范：清单字段、能力 ID、信任与授权、消息总线、存储、生命周期、双端可用性、错误码、稳定化边界 |

## 相关

- 内核实现：`adlo/crates/plugin`（crate `adl-plugin`，含独立构建说明）
- 插件侧 SDK：`adlo/packages/plugin-sdk`（`@adlo/plugin-sdk`：清单校验 + 总线客户端）
- 第三方接入演练：`adlo/packages/plugin-sdk/examples/local-page-notes/`
- IPC 契约：`adlo/frontend/src/shared/ipc/plugin.ts`、`plugin-bus.ts`
- 界面手册：[plugins.md](../operations/ui-manual/rightpanel/tools/plugins.md)
- 术语：[GLOSSARY.md](../../GLOSSARY.md)（插件、能力、授权记录、私有存储、配额、卸载、版本变更、能力可用性）
- 决策记录：
  - [0044 不做 Chrome/Edge 扩展兼容](../adr/0044-self-hosted-plugin-system-not-webextension.md)
  - [0045 所有插件一律不可信](../adr/0045-plugins-always-untrusted.md)
  - [0046 内核与引擎适配分离](../adr/0046-plugin-kernel-engine-adapter-separation.md)
  - [0047 双端一致性例外：导入仅桌面、注入不支持](../adr/0047-plugin-dual-end-consistency-exceptions.md)

## 范围说明

- v1 只实现三种能力（`panel.ui`、`plugin.storage`、`browser.contentScript`）；插件不按「域」分类，分类是纯界面偏好（用户自建，见 GLOSSARY「插件分类」）。
- 插件侧 SDK 与接入演练已落地（`adlo/packages/plugin-sdk`）：内核可脱离 Adlo workspace
  独立构建，按本规范与 SDK 可接入。
- 对外发布（crates.io / npm）与端到端接入验收不在当前范围内，等插件系统稳定后再评估。
