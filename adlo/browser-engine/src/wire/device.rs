//! Browser device viewport wire types for `HostMsg::Emulate` and pane layout.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    #[default]
    Desktop,
    Phone,
    Tablet,
    WindowsTablet,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub width: u16,
    pub height: u16,
    pub preset: Option<String>,
    pub profile: Profile,
    /// None fits the available area; a manual scale may overflow it.
    pub scale: Option<f32>,
}
