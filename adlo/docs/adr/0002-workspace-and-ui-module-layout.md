# 分层后端 crate 与单 Rune 应用模块布局

后端按 `adlo-protocol`（契约）、`adlo-domain`（纯领域模型与用例）、`adlo-adapters`（端口适配）、`adlo-server`（薄进程）四个 crate 分层，依赖方向固定为 `server → adapters → domain`，且 `server` / `adapters` / `domain` 仅在三者需要共享类型时依赖 `protocol`。UI 保持单一 `adlo-rune` 应用 crate，内部按 `app`、`shell`、`design`、`kit`、`features/<domain>`、`platform`、`transport`、`i18n`、`assets` 分模块；`features` 之间禁止互相依赖，跨域协作经 `app` 的 Action/Effect 或共享端口，`kit` / `design` 不依赖业务。域规模增长后再从 `adlo-domain` / `adlo-adapters` 抽独立 crate，而不是第一天拆成十几个小 crate。

## Considered Options

- 每域独立 crate：边界强，但样板与协调成本高。
- 单 crate 多模块：最快，但边界弱。
- 旧式平铺 `*_ui.rs`：已否决。

## Consequences

- 需要用自动检查或审查守住依赖方向与文件大小。
- 目录与文件命名统一，Agent 可按领域定位。
