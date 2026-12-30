//! Pure Adlo domain rules.
//!
//! No filesystem, network, process or UI access is allowed here. Adapters turn
//! these rules into observable behaviour while the server only wires routes.

pub mod config;
pub mod environment;
pub mod settings;
pub mod task;
