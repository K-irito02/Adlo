# adl-plugin — APS 宿主内核

Adlo Plugin Spec（APS）的**宿主内核**：清单校验、copy-in 安装、登记表、授权记账、
私有存储与生命周期语义。

本 crate 设计为可脱离 Adlo 应用独立构建：它不依赖 Tauri / WebView / 前端 / adl-server，
宿主负责引擎侧（面板渲染、内容脚本注入）实现，内核只提供事实与判定。

## 独立构建

```toml
# 第三方宿主的 Cargo.toml
[dependencies]
adl-plugin = { version = "0.1", path = "../adlo/crates/plugin" }
```

```rust
use adl_plugin::{DomainRegistry, PluginRegistry, PluginStatus};
use semver::Version;

let registry = PluginRegistry::open(
    /* 登记表路径 */ std::path::Path::new("plugins.db"),
    /* 副本根目录 */ std::path::Path::new("plugins"),
    Version::parse("1.0.0")?,
)?;
let installed = registry.install_from_dir(std::path::Path::new("path/to/plugin"), &now)?;
registry.record_consent(installed.id.as_str(), &[adl_plugin::CapabilityId::PanelUi])?;
registry.set_status(installed.id.as_str(), PluginStatus::Enabled)?;
```

- 清单与授权语义见 [`docs/plugin-spec/SPEC.md`](../../../docs/plugin-spec/SPEC.md)。
- 插件侧 SDK 见 [`adlo/packages/plugin-sdk`](../../packages/plugin-sdk)。
- 本地验收：`pnpm run check:plugin-kernel`（静态）与 `check:plugin-kernel:build`
  （把本 crate 复制进空 workspace 真实编译）。

## 边界

| 内核负责 | 宿主（引擎适配层）负责 |
| --- | --- |
| 清单校验、副本安装、登记表、授权、存储配额、生命周期状态机 | 面板 iframe 渲染与消息总线接线、内容脚本 `eval`、目录选择器、UI |

内核把所有插件按不可信处理：清单是纯数据，能力需显式声明并经用户同意。
