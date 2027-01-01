# adlo-plugin — APS 宿主内核

Adlo Plugin Spec（APS）的**宿主内核**：清单校验、copy-in 安装、登记表、授权记账、
私有存储与生命周期语义。R7 预览阶段只移植内核，不接入服务端路由与 Rune 面板。

本 crate 不依赖 Tauri / WebView / 前端 / `adlo-server`，也不内嵌任何内置插件运行时；
宿主负责引擎侧（面板渲染、内容脚本注入）实现，内核只提供事实与判定。数据根
（登记表路径与副本根目录）全部由调用方传入，测试使用临时目录。

## 使用

```rust
use adlo_plugin::{CapabilityId, PluginRegistry, PluginStatus};
use semver::Version;

let registry = PluginRegistry::open(
    /* 登记表路径 */ std::path::Path::new("plugins.db"),
    /* 副本根目录 */ std::path::Path::new("plugins"),
    Version::parse("1.0.0")?,
)?;
let installed = registry.install_from_dir(std::path::Path::new("path/to/plugin"), &now)?;
registry.record_consent(installed.id.as_str(), &[CapabilityId::PanelUi])?;
registry.set_status(installed.id.as_str(), PluginStatus::Enabled)?;
```

## 错误

内核错误类型为 [`PluginError`]，按语义分为 `NotFound` / `InvalidInput` / `Storage` /
`Io` / `Security` / `ApprovalRequired`，并通过 `kind()` / `code()` 提供给宿主路由层
映射为协议错误；内核本身不依赖 HTTP 或协议 crate。

## 边界

| 内核负责 | 宿主（引擎适配层）负责 |
| --- | --- |
| 清单校验、副本安装、登记表、授权、存储配额、生命周期状态机 | 面板 iframe 渲染与消息总线接线、内容脚本 `eval`、目录选择器、UI |

内核把所有插件按不可信处理：清单是纯数据，能力需显式声明并经用户同意。
