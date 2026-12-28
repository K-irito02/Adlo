//! Extension wire snapshot types (ported from OpenCode `extensions/mod.rs`, MIT).
//! The MV3 extension host itself is ported with the CEF OSR slice.
#![allow(dead_code)]

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtensionActionSnapshot {
    pub ext_id: String,
    pub name: String,
    pub version: String,
    pub title: String,
    pub popup: Option<String>,
    pub options: Option<String>,
    pub icon: Option<String>,
    pub badge_text: String,
    pub badge_color: Option<String>,
    pub badge_text_color: Option<String>,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ShimMetrics {
    pub sw_boots: u64,
    pub sw_attach_to_resume_us: Vec<u64>,
    pub sw_shim_eval_us: Vec<u64>,
    pub page_boots: u64,
    pub page_attach_to_resume_us: Vec<u64>,
    pub page_shim_eval_us: Vec<u64>,
    pub rpc_calls: u64,
    pub sw_restarts: u64,
    #[serde(default)]
    pub sw_uncaught_exceptions: u64,
    #[serde(default)]
    pub sw_exception_samples: Vec<String>,
    #[serde(default)]
    pub sw_wakes: u64,
}
