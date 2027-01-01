#![allow(unused_braces, unreachable_patterns)]
use super::*;

// Generated mechanical arm partition of perform_native; behavior is unchanged.
pub(super) fn perform_native_part3(
    base: &str,
    effect: &Effect,
    handled: &mut bool,
) -> Result<Vec<Action>, String> {
    match effect {
        Effect::BrowserDownloadSettingsFetch { generation } => {
            *handled = true;
            {
                let settings: BrowserDownloadSettings = get(base, "/browser/downloads/settings")?;
                Ok(vec![Action::BrowserDownloadSettingsLoaded {
                    generation: *generation,
                    settings,
                }])
            }
        }
        Effect::BrowserDownloadUpdateSettings {
            request,
            generation,
        } => {
            *handled = true;
            {
                let settings: BrowserDownloadSettings = send(
                    base,
                    Method::POST,
                    "/browser/downloads/update-settings",
                    request,
                )?;
                let downloads: Vec<BrowserDownloadRecord> = get(base, "/browser/downloads")?;
                Ok(vec![Action::BrowserDownloadSettingsUpdated {
                    generation: *generation,
                    settings,
                    downloads,
                }])
            }
        }
        Effect::BrowserDownloadOpen { id } => {
            *handled = true;
            {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/browser/downloads/open",
                    &BrowserDownloadRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserDownloadActionDone {
                    action: "open".into(),
                }])
            }
        }
        Effect::BrowserDownloadShow { id } => {
            *handled = true;
            {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/browser/downloads/show",
                    &BrowserDownloadRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserDownloadActionDone {
                    action: "show".into(),
                }])
            }
        }
        Effect::BrowserDownloadRemove { id } => {
            *handled = true;
            {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/browser/downloads/remove",
                    &BrowserDownloadRequest { id: id.clone() },
                )?;
                let downloads: Vec<BrowserDownloadRecord> = get(base, "/browser/downloads")?;
                Ok(vec![
                    Action::BrowserDownloadActionDone {
                        action: "remove".into(),
                    },
                    Action::BrowserDownloadsSnapshot { downloads },
                ])
            }
        }
        Effect::BrowserDownloadDeleteFile { id } => {
            *handled = true;
            {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/browser/downloads/delete-file",
                    &BrowserDownloadRequest { id: id.clone() },
                )?;
                let downloads: Vec<BrowserDownloadRecord> = get(base, "/browser/downloads")?;
                Ok(vec![
                    Action::BrowserDownloadActionDone {
                        action: "delete-file".into(),
                    },
                    Action::BrowserDownloadsSnapshot { downloads },
                ])
            }
        }
        Effect::BrowserDownloadPause { id } => {
            *handled = true;
            {
                let record: BrowserDownloadRecord = send(
                    base,
                    Method::POST,
                    "/browser/downloads/pause",
                    &BrowserDownloadRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserDownloadUpdated {
                    record,
                    at: crate::features::browser::downloads::now_unix_secs_f64(),
                }])
            }
        }
        Effect::BrowserDownloadResume { id } => {
            *handled = true;
            {
                let record: BrowserDownloadRecord = send(
                    base,
                    Method::POST,
                    "/browser/downloads/resume",
                    &BrowserDownloadRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserDownloadUpdated {
                    record,
                    at: crate::features::browser::downloads::now_unix_secs_f64(),
                }])
            }
        }
        Effect::BrowserDownloadCancel { id } => {
            *handled = true;
            {
                let record: BrowserDownloadRecord = send(
                    base,
                    Method::POST,
                    "/browser/downloads/cancel",
                    &BrowserDownloadRequest { id: id.clone() },
                )?;
                Ok(vec![Action::BrowserDownloadUpdated {
                    record,
                    at: crate::features::browser::downloads::now_unix_secs_f64(),
                }])
            }
        }
        Effect::BrowserDownloadRedownload { id, tab_id } => {
            *handled = true;
            {
                let record: BrowserDownloadRecord = send(
                    base,
                    Method::POST,
                    "/browser/downloads/redownload",
                    &BrowserDownloadRedownloadRequest {
                        id: id.clone(),
                        tab_id: tab_id.clone(),
                    },
                )?;
                Ok(vec![Action::BrowserDownloadUpdated {
                    record,
                    at: crate::features::browser::downloads::now_unix_secs_f64(),
                }])
            }
        }
        Effect::BrowserDownloadClearHistory => {
            *handled = true;
            {
                let _: usize = send(
                    base,
                    Method::POST,
                    "/browser/downloads/clear-history",
                    &serde_json::json!({}),
                )?;
                let downloads: Vec<BrowserDownloadRecord> = get(base, "/browser/downloads")?;
                Ok(vec![
                    Action::BrowserDownloadActionDone {
                        action: "clear".into(),
                    },
                    Action::BrowserDownloadsSnapshot { downloads },
                ])
            }
        }
        Effect::BrowserDownloadOpenFolder => {
            *handled = true;
            {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/browser/downloads/open-folder",
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::BrowserDownloadActionDone {
                    action: "open-folder".into(),
                }])
            }
        }
        Effect::TerminalProfiles => {
            *handled = true;
            {
                let profiles: Vec<String> = get(base, "/pty/profiles")?;
                Ok(vec![Action::TerminalProfilesLoaded(profiles)])
            }
        }
        Effect::TerminalWslDetect { generation } => {
            *handled = true;
            {
                let result: WslDetectionResult = send(
                    base,
                    Method::POST,
                    "/pty/wsl-detect",
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::TerminalWslDetected {
                    generation: *generation,
                    result,
                }])
            }
        }
        Effect::TerminalWslProbe { request_id, name } => {
            *handled = true;
            {
                let result: WslDetectionResult = send(
                    base,
                    Method::POST,
                    "/pty/wsl-detect",
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::TerminalWslProbeLoaded {
                    request_id: *request_id,
                    name: name.clone(),
                    result,
                }])
            }
        }
        Effect::TerminalCreate {
            shell,
            cwd,
            cols,
            rows,
        } => {
            *handled = true;
            {
                let info: TerminalSessionInfo = send(
                    base,
                    Method::POST,
                    "/pty/create",
                    &TerminalCreateRequest {
                        shell: shell.clone(),
                        cwd: cwd.clone(),
                        cols: Some(*cols),
                        rows: Some(*rows),
                    },
                )?;
                Ok(vec![Action::TerminalSessionCreated(info)])
            }
        }
        Effect::TerminalInput { session_id, data } => {
            *handled = true;
            {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/pty/input",
                    &TerminalInputRequest {
                        session_id: session_id.clone(),
                        data: data.clone(),
                    },
                )?;
                Ok(vec![Action::TerminalInputSent])
            }
        }
        Effect::TerminalKey(request) => {
            *handled = true;
            {
                let ok: bool = send(base, Method::POST, "/pty/key", request)?;
                Ok(vec![Action::TerminalKeySent {
                    session_id: request.session_id.clone(),
                    ok,
                }])
            }
        }
        Effect::TerminalPaste(request) => {
            *handled = true;
            {
                let ok: bool = send(base, Method::POST, "/pty/paste", request)?;
                Ok(vec![Action::TerminalPasteSent {
                    session_id: request.session_id.clone(),
                    ok,
                }])
            }
        }
        Effect::TerminalMouse(request) => {
            *handled = true;
            {
                let ok: bool = send(base, Method::POST, "/pty/mouse", request)?;
                Ok(vec![Action::TerminalMouseSent {
                    session_id: request.session_id.clone(),
                    ok,
                }])
            }
        }
        Effect::TerminalFocus(request) => {
            *handled = true;
            {
                let ok: bool = send(base, Method::POST, "/pty/focus", request)?;
                Ok(vec![Action::TerminalFocusSent {
                    session_id: request.session_id.clone(),
                    ok,
                }])
            }
        }
        Effect::TerminalEvents { session_id, since } => {
            *handled = true;
            {
                let response: TerminalEventsResponse = get_query(
                    base,
                    "/pty/events",
                    &TerminalEventsQuery {
                        session_id: session_id.clone(),
                        since: *since,
                    },
                )?;
                Ok(vec![Action::TerminalEventsLoaded {
                    session_id: session_id.clone(),
                    events: response.events,
                    next_seq: response.next_seq,
                    dropped: response.dropped,
                }])
            }
        }
        Effect::TerminalGraphics { session_id } => {
            *handled = true;
            {
                let response: TerminalGraphicsResponse = get_query(
                    base,
                    "/pty/graphics",
                    &TerminalSnapshotQuery {
                        session_id: session_id.clone(),
                    },
                )?;
                Ok(vec![Action::TerminalGraphicsLoaded {
                    session_id: session_id.clone(),
                    graphics: response.graphics,
                }])
            }
        }
        Effect::TerminalSnapshot { session_id } => {
            *handled = true;
            {
                let snapshot: TerminalSnapshot = get_query(
                    base,
                    "/pty/snapshot",
                    &TerminalSnapshotQuery {
                        session_id: session_id.clone(),
                    },
                )?;
                Ok(vec![Action::TerminalSnapshotLoaded(snapshot)])
            }
        }
        Effect::TerminalKill { session_id } => {
            *handled = true;
            {
                let ok: bool = send(
                    base,
                    Method::POST,
                    "/pty/kill",
                    &TerminalSessionRequest {
                        session_id: session_id.clone(),
                    },
                )?;
                Ok(vec![Action::TerminalKillResult {
                    session_id: session_id.clone(),
                    ok,
                }])
            }
        }
        Effect::TerminalResize {
            session_id,
            cols,
            rows,
        } => {
            *handled = true;
            {
                let ok: bool = send(
                    base,
                    Method::POST,
                    "/pty/resize",
                    &TerminalResizeRequest {
                        session_id: session_id.clone(),
                        cols: *cols,
                        rows: *rows,
                    },
                )?;
                Ok(vec![Action::TerminalResizeResult {
                    session_id: session_id.clone(),
                    cols: *cols,
                    rows: *rows,
                    ok,
                }])
            }
        }
        Effect::SelectSource { dep, mode } => {
            *handled = true;
            {
                let body = SelectSourceRequest {
                    dep: dep.clone(),
                    mode: mode.as_str().to_string(),
                };
                let env: EnvStatusResponse = send(base, Method::POST, "/env/select-source", &body)?;
                Ok(vec![Action::EnvLoaded(env)])
            }
        }
        Effect::SetCustomPath { dep, path } => {
            *handled = true;
            {
                let body = SetCustomPathRequest {
                    dep: dep.clone(),
                    path: path.clone(),
                };
                let env: EnvStatusResponse =
                    send(base, Method::POST, "/env/set-custom-path", &body)?;
                Ok(vec![Action::EnvLoaded(env)])
            }
        }
        Effect::Recheck { dep } => {
            *handled = true;
            {
                let body = RecheckRequest { dep: dep.clone() };
                let env: EnvStatusResponse = send(base, Method::POST, "/env/recheck", &body)?;
                Ok(vec![Action::EnvLoaded(env)])
            }
        }
        Effect::RecheckDeps { deps } => {
            *handled = true;
            {
                let mut last: Option<EnvStatusResponse> = None;
                for dep in deps {
                    let body = RecheckRequest {
                        dep: Some(dep.clone()),
                    };
                    last = Some(send(base, Method::POST, "/env/recheck", &body)?);
                }
                Ok(last.map(Action::EnvLoaded).into_iter().collect())
            }
        }
        Effect::Install(dep) => {
            *handled = true;
            {
                let task: EnvTask = send(
                    base,
                    Method::POST,
                    "/env/install",
                    &DepRequest { dep: dep.clone() },
                )?;
                Ok(vec![Action::EnvTaskUpdated(task)])
            }
        }
        Effect::Uninstall(dep) => {
            *handled = true;
            {
                let task: EnvTask = send(
                    base,
                    Method::POST,
                    "/env/uninstall",
                    &DepRequest { dep: dep.clone() },
                )?;
                Ok(vec![Action::EnvTaskUpdated(task)])
            }
        }
        Effect::Cancel(dep) => {
            *handled = true;
            {
                let task: EnvTask = send(
                    base,
                    Method::POST,
                    "/env/cancel",
                    &DepRequest { dep: dep.clone() },
                )?;
                Ok(vec![Action::EnvTaskUpdated(task)])
            }
        }
        Effect::WizardDone(action) => {
            *handled = true;
            {
                let action = match action {
                    WizardDoneAction::Completed => WizardDoneAction::Completed,
                    WizardDoneAction::Dismissed => WizardDoneAction::Dismissed,
                    WizardDoneAction::Reopen => WizardDoneAction::Reopen,
                };
                let wizard: WizardState = send(
                    base,
                    Method::POST,
                    "/env/wizard-done",
                    &WizardDoneRequest { action },
                )?;
                Ok(vec![Action::WizardDoneResult(wizard)])
            }
        }
        Effect::FetchPlugins { generation } => {
            *handled = true;
            {
                let plugins: Vec<PluginSummary> = get(base, "/plugin/list")?;
                let builtins: Vec<PluginBuiltin> = get(base, "/plugin/builtin")?;
                Ok(vec![Action::PluginListLoaded {
                    plugins,
                    builtins,
                    generation: *generation,
                }])
            }
        }
        _ => Ok(Vec::new()),
    }
}
