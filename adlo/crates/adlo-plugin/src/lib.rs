//! Adlo 插件系统内核（APS 0.x）。
//!
//! 职责边界：
//! - **只管事实**：清单怎么校验、插件副本放在哪、登记表记什么、授权与状态如何持久化。
//! - **不管引擎**：不依赖 Tauri / WebView / 前端 / adlo-server；内容注入与沙箱由宿主适配层实现。
//!
//! 信任模型：当前实现把所有插件视为不可信（含用户自写）。清单按纯数据解析，
//! 字段只做校验、不执行；能力需显式声明，授权按插件身份记账，本 crate 只接受
//! 清单里声明过的能力。

mod assets;
mod builtin;
mod capability;
mod content;
mod copy;
mod error;
mod ids;
mod manifest;
mod registry;
mod storage;

#[cfg(test)]
mod test_support;

pub use assets::*;
pub use builtin::*;
pub use capability::*;
pub use content::*;
pub use error::*;
pub use ids::*;
pub use manifest::*;
pub use registry::*;
