//! Settings vocabulary shared with the reducer.

pub use crate::app::state::SettingsGroup;

/// Whether a settings group is implemented in M1 (General and Environment) or
/// is a truthful placeholder page.
pub fn is_placeholder(group: SettingsGroup) -> bool {
    !matches!(group, SettingsGroup::General | SettingsGroup::Environment)
}
