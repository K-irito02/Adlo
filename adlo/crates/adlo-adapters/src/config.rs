//! Persistence inside the fresh Adlo data root.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use adlo_protocol::{Preferences, UiState, WizardState};

const PREFERENCES_FILE: &str = "preferences.json";
const ENV_CONFIG_FILE: &str = "env-config.json";
const WIZARD_FILE: &str = "wizard.json";
const UI_STATE_FILE: &str = "ui-state.json";

/// Saved custom source paths, keyed by dependency.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvConfigFile {
    #[serde(default)]
    pub custom_paths: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
struct WizardFile {
    #[serde(default)]
    completed: bool,
    #[serde(default)]
    dismissed: bool,
}

pub(crate) fn read_json<T: serde::de::DeserializeOwned + Default>(
    path: &Path,
) -> Result<T, String> {
    match fs::read_to_string(path) {
        Ok(text) => {
            serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

pub(crate) fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("create {}: {error}", parent.display()))?;
    }
    let body = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, &body).map_err(|error| format!("write {}: {error}", temp.display()))?;
    if path.exists() {
        // Windows cannot rename over an existing file.
        fs::remove_file(path).map_err(|error| format!("replace {}: {error}", path.display()))?;
    }
    fs::rename(&temp, path).map_err(|error| format!("rename {}: {error}", path.display()))
}

/// Load preferences from `<data_dir>/preferences.json`, defaulting when absent.
pub fn load_preferences(data_dir: &Path) -> Result<Preferences, String> {
    read_json(&data_dir.join(PREFERENCES_FILE))
}

/// Persist complete preferences inside the new data root.
pub fn save_preferences(data_dir: &Path, preferences: &Preferences) -> Result<(), String> {
    write_json(&data_dir.join(PREFERENCES_FILE), preferences)
}

/// Load environment config; absent file means no custom paths.
pub fn load_env_config(data_dir: &Path) -> Result<EnvConfigFile, String> {
    read_json(&data_dir.join(ENV_CONFIG_FILE))
}

/// Persist environment config inside the new data root.
pub fn save_env_config(data_dir: &Path, config: &EnvConfigFile) -> Result<(), String> {
    write_json(&data_dir.join(ENV_CONFIG_FILE), config)
}

/// Load wizard completion/dismissal state.
pub fn load_wizard(data_dir: &Path) -> Result<WizardState, String> {
    let file: WizardFile = read_json(&data_dir.join(WIZARD_FILE))?;
    Ok(WizardState {
        required: !file.completed && !file.dismissed,
        completed: file.completed,
        dismissed: file.dismissed,
    })
}

/// Persist wizard completion/dismissal state.
pub fn save_wizard(data_dir: &Path, wizard: &WizardState) -> Result<(), String> {
    write_json(
        &data_dir.join(WIZARD_FILE),
        &WizardFile {
            completed: wizard.completed,
            dismissed: wizard.dismissed,
        },
    )
}

/// Load persisted shell UI state; absent file means the fresh default.
pub fn load_ui_state(data_dir: &Path) -> Result<UiState, String> {
    read_json(&data_dir.join(UI_STATE_FILE))
}

/// Persist shell UI state inside the new data root.
pub fn save_ui_state(data_dir: &Path, state: &UiState) -> Result<(), String> {
    write_json(&data_dir.join(UI_STATE_FILE), state)
}

/// Ensure the data and log directories exist.
pub fn ensure_dirs(data_dir: &Path, log_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(data_dir)
        .map_err(|error| format!("create {}: {error}", data_dir.display()))?;
    fs::create_dir_all(log_dir)
        .map_err(|error| format!("create {}: {error}", log_dir.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use adlo_protocol::{LanguagePreference, SourceMode, ThemeMode};

    #[test]
    fn preferences_round_trip_inside_temp_data_root() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            load_preferences(dir.path()).unwrap(),
            Preferences::default()
        );
        let mut prefs = Preferences {
            theme_mode: ThemeMode::Dark,
            language: LanguagePreference::EnUs,
            ..Preferences::default()
        };
        prefs.env_sources.insert("cef".into(), SourceMode::System);
        save_preferences(dir.path(), &prefs).unwrap();
        assert_eq!(load_preferences(dir.path()).unwrap(), prefs);
        assert!(dir.path().join("preferences.json").is_file());
    }

    #[test]
    fn env_config_and_wizard_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let mut config = EnvConfigFile::default();
        config
            .custom_paths
            .insert("node".into(), "D:/tools/node.exe".into());
        save_env_config(dir.path(), &config).unwrap();
        assert_eq!(load_env_config(dir.path()).unwrap(), config);

        assert_eq!(
            load_wizard(dir.path()).unwrap(),
            WizardState {
                required: true,
                completed: false,
                dismissed: false
            }
        );
        save_wizard(
            dir.path(),
            &WizardState {
                required: false,
                completed: false,
                dismissed: true,
            },
        )
        .unwrap();
        assert_eq!(
            load_wizard(dir.path()).unwrap(),
            WizardState {
                required: false,
                completed: false,
                dismissed: true
            }
        );
    }

    #[test]
    fn ui_state_round_trip_inside_temp_data_root() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load_ui_state(dir.path()).unwrap(), UiState::default());
        let state = UiState {
            revision: 7,
            shell: Some(serde_json::json!({
                "leftCollapsed": true,
                "centerTabs": [{"id": "center-1", "kind": "launcher"}]
            })),
            plugins: Some(serde_json::json!({
                "navigatorMode": "list",
                "categories": [{"id": "cat-1", "name": "Work", "parent": null}]
            })),
            ..UiState::default()
        };
        save_ui_state(dir.path(), &state).unwrap();
        assert_eq!(load_ui_state(dir.path()).unwrap(), state);
        assert!(dir.path().join("ui-state.json").is_file());
    }
}
