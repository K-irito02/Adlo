#![allow(unused_braces, unreachable_patterns)]
use super::*;

// Generated mechanical arm partition of perform_native; behavior is unchanged.
pub(super) fn perform_native_part4(
    base: &str,
    effect: &Effect,
    handled: &mut bool,
) -> Result<Vec<Action>, String> {
    match effect {
        Effect::PluginImport { source_path } => {
            *handled = true;
            {
                let plugin: PluginSummary = send(
                    base,
                    Method::POST,
                    "/plugin/import",
                    &PluginImportRequest {
                        source_path: source_path.clone(),
                    },
                )?;
                Ok(vec![Action::PluginImported(plugin)])
            }
        }
        Effect::PluginSetStatus { id, status } => {
            *handled = true;
            {
                let plugin: PluginSummary = send(
                    base,
                    Method::POST,
                    "/plugin/status",
                    &PluginStatusRequest {
                        id: id.clone(),
                        status: *status,
                    },
                )?;
                Ok(vec![Action::PluginStatusChanged(plugin)])
            }
        }
        Effect::PluginSetGrants { id, grants } => {
            *handled = true;
            {
                let plugin: PluginSummary = send(
                    base,
                    Method::POST,
                    "/plugin/grants",
                    &PluginGrantsRequest {
                        id: id.clone(),
                        grants: grants.clone(),
                    },
                )?;
                Ok(vec![Action::PluginGrantsChanged(plugin)])
            }
        }
        Effect::PluginStorageClear { id } => {
            *handled = true;
            {
                let removed: u64 = send(
                    base,
                    Method::POST,
                    "/plugin/storage/clear",
                    &PluginIdRequest { id: id.clone() },
                )?;
                Ok(vec![Action::PluginStorageCleared {
                    id: id.clone(),
                    removed,
                }])
            }
        }
        Effect::PluginUninstall { id } => {
            *handled = true;
            {
                let _: serde_json::Value = send(
                    base,
                    Method::POST,
                    "/plugin/uninstall",
                    &PluginIdRequest { id: id.clone() },
                )?;
                Ok(vec![Action::PluginUninstalled(id.clone())])
            }
        }
        Effect::PluginRestore { id } => {
            *handled = true;
            {
                let plugin: PluginSummary = send(
                    base,
                    Method::POST,
                    "/plugin/restore",
                    &PluginIdRequest { id: id.clone() },
                )?;
                Ok(vec![Action::PluginRestored(plugin)])
            }
        }
        Effect::FetchPluginIcon { id, path } => {
            *handled = true;
            {
                let bytes = get_bytes_query(
                    base,
                    "/plugin-asset",
                    &PluginAssetQuery {
                        id: id.clone(),
                        path: path.clone(),
                    },
                )?;
                Ok(vec![Action::PluginIconLoaded {
                    id: id.clone(),
                    bytes,
                }])
            }
        }
        Effect::FetchDownloadSourceStatus { generation } => {
            *handled = true;
            {
                let status: DownloadSourceStatus = get(base, "/source/status")?;
                Ok(vec![Action::NetworkStatusLoaded {
                    status,
                    generation: *generation,
                }])
            }
        }
        Effect::SaveDownloadSourceConfig(config) => {
            *handled = true;
            {
                let _: DownloadSourceConfig = send(base, Method::POST, "/source/config", config)?;
                let status: DownloadSourceStatus = get(base, "/source/status")?;
                Ok(vec![Action::NetworkConfigSaved(status)])
            }
        }
        Effect::TestDownloadSource { url } => {
            *handled = true;
            {
                let result: SourceTestResult = send(
                    base,
                    Method::POST,
                    "/source/test",
                    &SourceTestRequest { url: url.clone() },
                )?;
                Ok(vec![Action::NetworkTestLoaded(result)])
            }
        }
        Effect::FetchHarnessSnapshot { kind, generation } => {
            *handled = true;
            {
                let snapshot: HarnessSettingsSnapshot =
                    get(base, &format!("/{}/settings-snapshot", kind.key()))?;
                Ok(vec![Action::HarnessSnapshotLoaded {
                    kind: *kind,
                    generation: *generation,
                    snapshot,
                }])
            }
        }
        Effect::HarnessInstallVersion {
            kind,
            version,
            select,
        } => {
            *handled = true;
            {
                let installed: String = send(
                    base,
                    Method::POST,
                    &format!("/{}/install-version", kind.key()),
                    &HarnessInstallVersionRequest {
                        version: version.clone(),
                        select: Some(*select),
                    },
                )?;
                let outcome = if *select {
                    HarnessMutationOutcome::Install
                } else {
                    HarnessMutationOutcome::Reinstall
                };
                Ok(vec![Action::HarnessMutationSucceeded {
                    kind: *kind,
                    outcome,
                    version: Some(installed),
                }])
            }
        }
        Effect::HarnessUpdate { kind } => {
            *handled = true;
            {
                let updated: String = send(
                    base,
                    Method::POST,
                    &format!("/{}/update", kind.key()),
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::HarnessMutationSucceeded {
                    kind: *kind,
                    outcome: HarnessMutationOutcome::Update,
                    version: Some(updated),
                }])
            }
        }
        Effect::HarnessRevertVersion { kind, version } => {
            *handled = true;
            {
                let switched: String = send(
                    base,
                    Method::POST,
                    &format!("/{}/revert", kind.key()),
                    &HarnessVersionRequest {
                        version: version.clone(),
                    },
                )?;
                Ok(vec![Action::HarnessMutationSucceeded {
                    kind: *kind,
                    outcome: HarnessMutationOutcome::Revert,
                    version: Some(switched),
                }])
            }
        }
        Effect::HarnessUninstallVersion { kind, version } => {
            *handled = true;
            {
                let _: bool = send(
                    base,
                    Method::POST,
                    &format!("/{}/uninstall", kind.key()),
                    &HarnessVersionRequest {
                        version: version.clone(),
                    },
                )?;
                Ok(vec![Action::HarnessMutationSucceeded {
                    kind: *kind,
                    outcome: HarnessMutationOutcome::Uninstall,
                    version: Some(version.clone()),
                }])
            }
        }
        Effect::HarnessReinstallVersion { kind, version } => {
            *handled = true;
            {
                let reinstalled: String = send(
                    base,
                    Method::POST,
                    &format!("/{}/reinstall", kind.key()),
                    &serde_json::json!({}),
                )?;
                let result_version = if reinstalled.trim().is_empty() {
                    version.clone()
                } else {
                    reinstalled
                };
                Ok(vec![Action::HarnessMutationSucceeded {
                    kind: *kind,
                    outcome: HarnessMutationOutcome::Reinstall,
                    version: Some(result_version),
                }])
            }
        }
        Effect::HarnessCancelTask { kind } => {
            *handled = true;
            {
                let _: bool = send(
                    base,
                    Method::POST,
                    &format!("/{}/cancel-version-task", kind.key()),
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::HarnessCancelAcknowledged { kind: *kind }])
            }
        }
        Effect::FetchHarnessVersionTask { kind } => {
            *handled = true;
            {
                let response: HarnessVersionTaskResponse =
                    get(base, &format!("/{}/version-task", kind.key()))?;
                Ok(vec![Action::HarnessTaskLoaded {
                    kind: *kind,
                    task: response.task,
                }])
            }
        }
        Effect::SetHarnessVersionSource { kind, mode } => {
            *handled = true;
            {
                let _: bool = send(
                    base,
                    Method::POST,
                    &format!("/{}/version-source", kind.key()),
                    &HarnessVersionSourceRequest { mode: *mode },
                )?;
                Ok(vec![Action::HarnessSourceModeSaved {
                    kind: *kind,
                    mode: *mode,
                }])
            }
        }
        Effect::HarnessGroupReset { kind } => {
            *handled = true;
            {
                let _: bool = send(
                    base,
                    Method::POST,
                    &format!("/{}/version-source", kind.key()),
                    &HarnessVersionSourceRequest {
                        mode: HarnessSourceMode::Auto,
                    },
                )?;
                if *kind == HarnessKind::Opencode {
                    let _: OpencodeIsolatedSessionDbState = send(
                        base,
                        Method::POST,
                        "/opencode/isolated-session-db",
                        &OpencodeIsolatedSessionDbRequest { enabled: false },
                    )?;
                }
                Ok(vec![Action::HarnessGroupResetDone { kind: *kind }])
            }
        }
        Effect::SetHarnessIsolatedSessionDb { enabled } => {
            *handled = true;
            {
                let state: OpencodeIsolatedSessionDbState = send(
                    base,
                    Method::POST,
                    "/opencode/isolated-session-db",
                    &OpencodeIsolatedSessionDbRequest { enabled: *enabled },
                )?;
                Ok(vec![Action::HarnessIsolatedSaved {
                    enabled: state.enabled,
                }])
            }
        }
        Effect::DshOpen { force, generation } => {
            *handled = true;
            {
                let response: DshOpenResponse = send(
                    base,
                    Method::POST,
                    "/dsh/open",
                    &DshOpenRequest { force: *force },
                )?;
                Ok(vec![Action::DshOpenLoaded {
                    generation: *generation,
                    response,
                }])
            }
        }
        Effect::DshRestart { force, generation } => {
            *handled = true;
            {
                let response: DshRestartResponse = send(
                    base,
                    Method::POST,
                    "/dsh/restart",
                    &DshRestartRequest { force: *force },
                )?;
                Ok(vec![Action::DshRestartLoaded {
                    generation: *generation,
                    response,
                }])
            }
        }
        Effect::FetchDshRunning { generation } => {
            *handled = true;
            {
                let response: DshRunningResponse = get(base, "/dsh/running")?;
                Ok(vec![Action::DshRunningLoaded {
                    generation: *generation,
                    response,
                }])
            }
        }
        Effect::FetchAppInfo => {
            *handled = true;
            {
                let info: adlo_protocol::AppInfo = get(base, "/app/info")?;
                Ok(vec![Action::AppInfoLoaded(info)])
            }
        }
        Effect::FetchStorageStatus { generation } => {
            *handled = true;
            {
                let status: StorageStatus = get(base, "/storage/status")?;
                Ok(vec![Action::StorageStatusLoaded {
                    status,
                    generation: *generation,
                }])
            }
        }
        Effect::FetchDefaultBrowserStatus { generation } => {
            *handled = true;
            {
                let status: DefaultBrowserStatus = get(base, "/browser/default-status")?;
                Ok(vec![Action::BrowserDefaultStatusLoaded {
                    status,
                    generation: *generation,
                }])
            }
        }
        Effect::RegisterDefaultBrowser => {
            *handled = true;
            {
                let status: DefaultBrowserStatus = send(
                    base,
                    Method::POST,
                    "/browser/default-register",
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::BrowserDefaultRegisterSucceeded { status }])
            }
        }
        Effect::CheckUpdate {
            current_version,
            language,
        } => {
            *handled = true;
            {
                let result: UpdateCheckResult = send(
                    base,
                    Method::POST,
                    "/update/check",
                    &UpdateCheckRequest {
                        current_version: Some(current_version.clone()),
                        language: Some(language.clone()),
                        target: None,
                    },
                )?;
                Ok(vec![Action::UpdateCheckLoaded(result)])
            }
        }
        _ => Ok(Vec::new()),
    }
}
