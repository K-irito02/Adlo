# 第三方接入演练（APS 0.1）

本目录是一个**只依赖 [APS 规范](../../docs/plugin-spec/SPEC.md) 与
[`@adlo/plugin-sdk`](../../packages/plugin-sdk) 的插件工程**，不引用 Adlo 应用代码。

它同时充当活文档：如果你能照它写完一个插件并通过 `node --test`，说明规范与 SDK
已经足够自洽，不需要读 Adlo 源码。

> 范围：只覆盖静态正确性（清单合法、声明文件存在、无越权面）。真实宿主的端到端
> 验收等插件系统稳定后再评估，当前不实施。

## 文件

| 文件               | 作用                                                          |
| ------------------ | ------------------------------------------------------------- |
| `adlo-plugin.json` | 清单：`panel.ui` + `plugin.storage` + `browser.contentScript` |
| `content.js`       | 网页内容脚本（按 origin 注入）                                |
| `panel/index.html` | 面板 UI；用 SDK 的总线客户端与宿主通信                        |
| `check.mjs`        | 不依赖任何宿主环境的自检：清单合法性 + 面板脚本的静态断言     |

## 验收

```powershell
# 只跑规范 + SDK 校验（CI 友好，无宿主）
node --test packages/plugin-sdk/test/*.test.mjs
node packages/plugin-sdk/examples/local-page-notes/check.mjs
```

`check.mjs` 会做三件事：

1. 用 SDK 的 `validateManifest` 校验本目录的 `adlo-plugin.json`；
2. 断言面板脚本只通过 SDK 暴露的总线 API 取宿主能力（不出现 `window.parent` 手写协议、
   不出现 `eval`/`fetch`/`localStorage` 等越权面）；
3. 断言内容脚本只读页面 DOM，不尝试拿宿主能力。

## 与参考宿主的差异

- 面板文档运行在 `sandbox="allow-scripts"` 的 opaque origin iframe 里，`window.parent`
  是唯一出口；SDK 的 `createPluginBusClient` 已封装来源校验与超时。
- 插件**不能**在运行时传代码给 `browser.inject`：注入内容来自清单声明的 `js`/`css`。
- 宿主只给「已声明 + 已授权 + 已启用」的插件派发能力；失败一律返回稳定错误码。
