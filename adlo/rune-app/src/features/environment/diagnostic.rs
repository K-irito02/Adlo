//! Environment diagnostic report builder (Markdown + raw JSON) from the real
//! environment state, suitable for copying to an external agent.

use adlo_protocol::{EnvDepStatus, EnvStatusKind, Language, SourceMode};

use crate::app::state::{AppState, DEP_ORDER, dep_label};
use crate::i18n::{format_t, t};

fn language_code(language: Language) -> &'static str {
    language.as_str()
}

fn status_key(status: EnvStatusKind) -> &'static str {
    match status {
        EnvStatusKind::Ready => "env.status.ready",
        EnvStatusKind::Outdated => "env.status.outdated",
        EnvStatusKind::Missing => "env.status.missing",
        EnvStatusKind::Invalid => "env.status.invalid",
    }
}

fn source_key(mode: Option<SourceMode>) -> Option<&'static str> {
    mode.map(|mode| match mode {
        SourceMode::Auto => "env.mode.auto",
        SourceMode::System => "env.mode.system",
        SourceMode::Host => "env.mode.host",
        SourceMode::Custom => "env.mode.custom",
    })
}

fn reason_text(language: Language, dep: &EnvDepStatus) -> String {
    match dep.status {
        EnvStatusKind::Ready => t(language, "environmentDiagnosticReasonReady").to_string(),
        EnvStatusKind::Outdated => format_t(
            language,
            "environmentDiagnosticReasonTooOld",
            &[("baseline", &dep.baseline)],
        ),
        EnvStatusKind::Missing | EnvStatusKind::Invalid => {
            t(language, "environmentDiagnosticReasonMissing").to_string()
        }
    }
}

/// Simple per-dependency troubleshooting notes derived from status.
fn runbook_for(language: Language, dep: &EnvDepStatus) -> Option<String> {
    if dep.status == EnvStatusKind::Ready {
        return None;
    }
    let label = dep_label(language, &dep.key);
    let mut notes = Vec::new();
    notes.push(format!(
        "- {label}: {}. {}",
        t(language, status_key(dep.status)),
        dep.error.clone().unwrap_or_else(|| {
            format!(
                "baseline {}",
                if dep.baseline.trim().is_empty() {
                    "-"
                } else {
                    &dep.baseline
                }
            )
        })
    ));
    notes.push(format!(
        "- Check source mode ({}) and path; switch to Auto or Host and run Recheck/Install in Environment settings, or set a valid custom absolute path.",
        source_key(Some(dep.mode)).map(|key| t(language, key)).unwrap_or("?")
    ));
    if dep.key == "cef" {
        notes.push(
            "- CEF must contain every required file under `Adlo Browser Engine/` (libcef.dll, resources.pak, locales data, etc.)."
                .to_string(),
        );
    }
    Some(notes.join("\n"))
}

fn render_dep(language: Language, dep: &EnvDepStatus, lines: &mut Vec<String>) {
    let label = dep_label(language, &dep.key);
    lines.push(format!(
        "### {} — {}",
        label,
        t(language, status_key(dep.status))
    ));
    lines.push(String::new());
    lines.push(format!(
        "- {}: {}",
        t(language, "environmentDiagnosticReason"),
        reason_text(language, dep)
    ));
    lines.push(format!(
        "- {}: {}",
        t(language, "env.version"),
        dep.version.as_deref().unwrap_or("-")
    ));
    lines.push(format!(
        "- {}: {}",
        t(language, "environmentDiagnosticBaseline"),
        if dep.baseline.trim().is_empty() {
            "-"
        } else {
            &dep.baseline
        }
    ));
    if let Some(path) = &dep.path {
        lines.push(format!("- {}: `{}`", t(language, "env.path"), path));
    }
    lines.push(format!(
        "- {}: {} / {}: {}",
        t(language, "env.source"),
        source_key(Some(dep.mode))
            .map(|key| t(language, key))
            .unwrap_or("?"),
        t(language, "environmentDiagnosticEffective"),
        source_key(dep.effective)
            .map(|key| t(language, key))
            .unwrap_or("-")
    ));
    if let Some(custom) = &dep.custom_path {
        lines.push(format!("- {}: `{}`", t(language, "env.customPath"), custom));
    }
    if let Some(error) = &dep.error {
        lines.push(format!("- {}: {}", t(language, "common.error"), error));
    }
    lines.push(String::new());
}

/// Build the Markdown + JSON diagnostic report. `dep = None` includes all
/// dependencies (not-ready first), matching the legacy diagnostic report.
pub fn build_diagnostic(state: &AppState, dep: Option<&str>) -> String {
    let language = state.language;
    let env = &state.environment;
    let mut lines = Vec::new();
    lines.push(format!("# {}", t(language, "environmentDiagnosticTitle")));
    lines.push(String::new());
    lines.push(format!(
        "## {}",
        t(language, "environmentDiagnosticTaskTitle")
    ));
    lines.push(String::new());
    lines.push(t(language, "environmentDiagnosticTask").to_string());
    lines.push(String::new());
    lines.push(format!(
        "## {}",
        t(language, "environmentDiagnosticContext")
    ));
    lines.push(String::new());
    let version = state
        .app_info
        .as_ref()
        .map(|info| info.version.clone())
        .unwrap_or_else(|| adlo_protocol::APP_VERSION.to_string());
    let data_dir = state
        .app_info
        .as_ref()
        .map(|info| info.data_dir.clone())
        .or_else(|| match &state.connection {
            crate::app::state::ConnectionState::Connected(info) => Some(info.data_dir.clone()),
            _ => None,
        })
        .unwrap_or_else(|| "-".to_string());
    let log_dir = state
        .app_info
        .as_ref()
        .map(|info| info.runtime.log_dir.clone())
        .unwrap_or_else(|| "-".to_string());
    lines.push(format!(
        "- {}: {version}",
        t(language, "environmentDiagnosticAppVersion")
    ));
    lines.push(format!(
        "- {}: native-wasm / adlo-server",
        t(language, "environmentDiagnosticBridge")
    ));
    lines.push(format!(
        "- {}: {}",
        t(language, "environmentDiagnosticLocale"),
        language_code(language)
    ));
    lines.push(format!(
        "- {}: {:.1}",
        t(language, "environmentDiagnosticCopiedAt"),
        state.settings_ui.clock
    ));
    lines.push(format!(
        "- {}: {data_dir}",
        t(language, "environmentDiagnosticDataDir")
    ));
    lines.push(format!(
        "- {}: {log_dir}",
        t(language, "environmentDiagnosticSystem")
    ));
    lines.push(String::new());

    lines.push(format!("## {}", t(language, "environmentDiagnosticItem")));
    lines.push(String::new());

    let selected: Vec<&EnvDepStatus> = match dep {
        Some(key) => env.deps.iter().filter(|item| item.key == key).collect(),
        None => {
            let mut ordered: Vec<&EnvDepStatus> = Vec::new();
            for key in DEP_ORDER {
                if let Some(item) = env.deps.iter().find(|item| item.key == key)
                    && item.status != EnvStatusKind::Ready
                {
                    ordered.push(item);
                }
            }
            for key in DEP_ORDER {
                if let Some(item) = env.deps.iter().find(|item| item.key == key)
                    && item.status == EnvStatusKind::Ready
                {
                    ordered.push(item);
                }
            }
            ordered
        }
    };

    if dep.is_none() {
        let ready = env
            .deps
            .iter()
            .filter(|item| item.status == EnvStatusKind::Ready)
            .count();
        lines.push(format!(
            "### {} — {}",
            t(language, "environmentDiagnosticAllItems"),
            format_t(
                language,
                "environmentDiagnosticReadyCount",
                &[
                    ("ready", &ready.to_string()),
                    ("total", &env.deps.len().to_string())
                ]
            )
        ));
        lines.push(String::new());
    }
    if selected.is_empty() {
        lines.push(t(language, "env.empty").to_string());
        lines.push(String::new());
    }
    for item in &selected {
        render_dep(language, item, &mut lines);
    }

    if let Some(task) = env
        .tasks
        .iter()
        .find(|task| dep.is_none_or(|key| task.dep == key))
    {
        lines.push(format!(
            "### {}: {:?} ({})",
            dep_label(language, &task.dep),
            task.status,
            if task.error.is_some() {
                "error"
            } else {
                "task"
            }
        ));
        if let Some(error) = &task.error {
            lines.push(format!("- {}", error));
        }
        lines.push(String::new());
    }

    lines.push(format!("## {}", t(language, "environmentDiagnosticRaw")));
    lines.push(String::new());
    lines.push("```json".to_string());
    let payload = serde_json::json!({
        "dep": dep.unwrap_or("all"),
        "dataDir": data_dir,
        "logDir": log_dir,
        "deps": selected.iter().map(|item| serde_json::to_value(item).unwrap_or(serde_json::Value::Null)).collect::<Vec<_>>(),
        "tasks": env.tasks.iter().filter(|task| dep.is_none_or(|key| task.dep == key)).collect::<Vec<_>>(),
    });
    lines.push(serde_json::to_string_pretty(&payload).unwrap_or_default());
    lines.push("```".to_string());
    lines.push(String::new());

    lines.push(format!(
        "## {}",
        t(language, "environmentDiagnosticRunbook")
    ));
    lines.push(String::new());
    let notes: Vec<String> = selected
        .iter()
        .filter_map(|item| runbook_for(language, item))
        .collect();
    if notes.is_empty() {
        lines.push(t(language, "environmentDiagnosticAllReady").to_string());
    } else {
        lines.push(notes.join("\n\n"));
    }
    lines.push(String::new());
    lines.push("---".to_string());
    lines.push(String::new());
    lines.push(format!("> {}", t(language, "environmentDiagnosticReply")));
    lines.push(String::new());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::scenes;

    #[test]
    fn diagnostic_includes_real_status_json_and_error() {
        let mut state = AppState::new(None, None);
        scenes::scene_settings_environment(&mut state);
        state.language = Language::EnUs;
        let report = build_diagnostic(&state, Some("cef"));
        assert!(report.starts_with("# Adlo environment diagnostic report"));
        assert!(report.contains("### CEF — Invalid"));
        assert!(report.contains("missing required CEF file"));
        assert!(report.contains("D:/tools/cef-158.1.0"));
        assert!(report.contains("```json"));
        assert!(report.contains("\"dep\": \"cef\""));

        let all = build_diagnostic(&state, None);
        assert!(all.contains("Node.js"));
        assert!(all.contains("OpenCode"));
        // Not-ready dependencies are listed before ready ones.
        let cef_pos = all.find("### CEF").unwrap();
        let node_pos = all.find("### Node.js").unwrap();
        assert!(cef_pos < node_pos);
    }
}
