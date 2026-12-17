# @adlo/plugin-sdk

Adlo Plugin Spec（APS）的**插件侧 SDK**：清单类型与校验、消息总线客户端。
只依赖标准 Web 平台类型，不引用 Adlo 应用代码。

> 规范真源是 [`docs/plugin-spec/SPEC.md`](../../docs/plugin-spec/SPEC.md)；本包与它冲突时以规范为准。

## 用法

```ts
import { validateManifest, createPluginBusClient } from "@adlo/plugin-sdk";

// 1) 校验清单（纯函数，无 IO；文件存在性/图标体积由宿主安装时校验）
const result = validateManifest(JSON.parse(await readText("adlo-plugin.json")));
if (!result.ok) {
  throw new Error(result.error.message);
}

// 2) 面板 UI 里与宿主通信（沙箱 iframe 内）
const bus = createPluginBusClient();
const info = await bus.hostInfo(); // { busVersion, pluginId, version, grants }
const saved = await bus.call("plugin.storage.get", { key: "note" });
await bus.call("plugin.storage.set", { key: "note", value: "hi" });
```

## API

| 导出                                                                                           | 作用                                                                                                                                                                                                |
| ---------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `SUPPORTED_SPEC` / `PLUGIN_BUS_VERSION` / `CAPABILITY_IDS`                                     | 稳定常量：规范标识、总线协议版本、能力 ID                                                                                                                                                           |
| `validateManifest(raw)`                                                                        | 按规范 §3–§4 校验清单；未知字段/能力、配对关系、配额范围都在这里拦下                                                                                                                                |
| `isSafeRelativePath(value)`                                                                    | 规范 §3.2 的相对路径判定（`entry` / `icon` / `js` / `css`）                                                                                                                                         |
| `PLUGIN_BUS_CAPABILITIES` / `PLUGIN_BUS_PLUGIN_ID_RESTRICTIONS` / `requiredCapability(method)` | 总线方法 → 必需能力与插件身份限制的显式映射；两边由 parity 测试逐项锁定。`translate.*` 除 `panel.ui` 外仅内置翻译插件 `adlo.builtin.translate` 可调用，其它插件即使声明了 `panel.ui` 也会被宿主拒绝 |
| `createPluginBusClient(options)`                                                               | 总线客户端：来源校验（`origin === 'null'` 且 `source === parent`）、超时、释放                                                                                                                      |
| `PluginBusError`                                                                               | 带稳定 `code` 的总线错误（宿主拒绝 / 参数错误 / 超时 / 已释放）                                                                                                                                     |

## 边界

- **不碰宿主存储**：所有数据访问经总线，`plugin_id` 由宿主从沙箱上下文填入。
- **不接受动态代码**：`browser.inject` 注入的内容来自清单声明，插件不能在运行时传代码。
- **错误不静默**：宿主拒绝时抛出带 `code` 的 `PluginBusError`，调用方按码分支处理。

## 验收

```powershell
# SDK 自测（清单校验 + 总线客户端）
node --test packages/plugin-sdk/test/*.test.mjs

# 第三方接入演练：一个只依赖规范与 SDK 的示例插件工程
node packages/plugin-sdk/examples/local-page-notes/check.mjs
```

两条例行都挂在 `check:repo`（`test:plugin-sdk`）上，任一失败即门禁红。

## 范围

本包只做「按规范接入」所需的最小表面。对外发布（npm 包、版本策略）与端到端
接入验收等插件系统稳定后再评估，当前不实施。
