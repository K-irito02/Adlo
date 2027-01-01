//! Feature domains. Each domain has model/state/ops/view files and never
//! imports another feature directly.

pub mod browser;
pub mod changes;
pub mod clipboard;
pub mod environment;
pub mod files;
pub mod plugins;
pub mod settings;
pub mod sysmon;
pub mod terminal;
