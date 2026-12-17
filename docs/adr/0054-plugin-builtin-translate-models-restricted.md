# 插件翻译模型管理仅限内置翻译插件身份，安装/卸载要求显式语言对

## 状态

已采纳（2026-12-18，architecture-deepening 2026-12-17 轮候选 03）

## 背景

插件消息总线的 `translate.status` / `translate.install` / `translate.uninstall` 让面板内插件触发翻译模型下载、状态查询与卸载，会改动宿主共享的模型数据。此前这三个方法只要求 `panel.ui` 能力授权，任何能显示面板的插件都能调用，超出「每个能力显式声明、最小权限」的信任模型；同时宿主与插件 SDK 的必要能力映射不一致，安装/卸载参数缺失时还会静默回落默认语言对。

## 决定

1. **保持现有能力 ID 集合**：不为翻译模型管理新增清单能力 ID（`panel.ui` / `plugin.storage` / `browser.contentScript` 不变），避免未发布阶段扩大清单与授权面的一次全量迁移。
2. **身份限制在宿主运行时强制**：`translate.*` 除要求 `panel.ui` 授权外，还仅允许内置翻译插件身份 `adlo.builtin.translate` 调用；其它插件返回 `PLUGIN_CAPABILITY_DENIED`。宿主 `plugin-bus.ts` 与插件 SDK 的能力表及内置身份限制表保持同一映射，并由 parity 测试锁定。
3. **显式语言对**：`translate.install` 与 `translate.uninstall` 必须收到显式、精确、非空、≤64 字符且不含空白/控制字符的 `{ source, target }`；缺失或畸形一律 `PLUGIN_BAD_PARAMS`，不再回落 `en → zh-Hans`。`translate.status` 无参数。
4. **规格与作者文档同源**：`docs/plugin-spec/SPEC.md` §6 方法表记录三个翻译方法与上述限制；SDK 导出 `BUILTIN_TRANSLATE_PLUGIN_ID` 与 `PLUGIN_BUS_PLUGIN_ID_RESTRICTIONS` 供插件作者校验。

## 备选方案

- 新增 `translate.models` 能力 ID：语义更显式，但需要同步清单校验、授权 UI、内核能力枚举与规范版本；本轮选较小方案，未来若第三方需要翻译模型管理再引入。
- 仅靠 SDK 文档约定：无法阻止恶意/误配置插件，且与 ADR-0045 的显式授权模型冲突。

## 影响

- 第三方面板插件不再能下载或删除共享翻译模型；内置翻译插件在既有授权流程下行为不变。
- 依赖旧默认语言对的自定义面板需要显式传 `source`/`target`。
- 安全边界只在宿主运行时强制；SDK 与规范仅作作者侧对齐与文档。若未来允许第三方插件声明 `adlo.builtin.translate` 身份，需要补内置来源标记或回退到显式能力 ID 方案。
- 规范：[SPEC.md](../plugin-spec/SPEC.md) §6；实现：`adlo/frontend/src/shared/ipc/plugin-bus.ts`、`adlo/packages/plugin-sdk/src/manifest.ts`。
- 关联：[ADR 0044](./0044-self-hosted-plugin-system-not-webextension.md)、[ADR 0045](./0045-plugins-always-untrusted.md)、[ADR 0046](./0046-plugin-kernel-engine-adapter-separation.md)
