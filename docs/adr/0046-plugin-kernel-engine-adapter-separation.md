# 0046 插件内核与引擎适配层分离

- Status: Accepted
- Date: 2026-12-03
- Domain: 插件系统 / 架构

## Context

插件系统既包含与引擎无关的事实（清单校验、副本管理、登记表、授权与生命周期），也包含与具体引擎强绑定的执行细节（WebView `eval_js` / `init_script`、`plugin://` 协议、浏览器模式的 HTTP 路由）。若两者混写，内核无法独立测试或复用，规范也无从与实现对齐，环境差异会散落到前端各处。

## Decision

拆成两层：

1. **内核**（独立 crate `adl-plugin`）只管事实：清单怎么校验、副本放哪、登记表记什么、授权与生命周期如何持久化、内容脚本按 origin 如何判定。不依赖 Tauri / WebView / 前端 / adl-server（crate `adl-server`），可脱离 Adlo 单独复用与测试（自有 SQLite、内联单测）。
2. **引擎适配层**只做执行：桌面壳用 WebView `eval` 注入插件内容脚本、`plugin://` 协议供资源；浏览器模式由 ad-server 路由 + 前端四端桥接提供同等语义，注入类能力明确 `NOT_SUPPORTED`。
3. 环境差异用「能力可用性」声明式表达（桌面后端 / 浏览器端各自实现 `capabilityUnsupportedReason`），消费端据此展示，不靠 `isTauriShell()` 自行推断。

## Alternatives considered

- **把业务逻辑直接写进 Tauri 命令/handler**：内核与引擎耦合，无法独立测试或复用，规范无从与实现对齐。
- **让前端各自判环境**：环境知识散落，注定出现“界面说可用、调用却 NOT_SUPPORTED”的静默失败。

## Consequences

- 内核可被其它同技术栈项目作为规范参考实现复用；引擎替换不影响信任/授权/生命周期语义。
- 规范（[SPEC.md](../plugin-spec/SPEC.md)）与实现解耦，第三方宿主按规范即可接入。
- 四端桥接需保持接口形状一致（`check-bridge-parity` 门禁）。
