#![allow(unused_braces, unreachable_patterns)]
use super::*;

// Generated mechanical arm partition of perform_native; behavior is unchanged.
pub(super) fn perform_native_part1(
    base: &str,
    effect: &Effect,
    handled: &mut bool,
) -> Result<Vec<Action>, String> {
    match effect {
        Effect::Bootstrap => {
            *handled = true;
            {
                let health: HealthResponse = get(base, "/health")?;
                let preferences: Preferences = get(base, "/preferences")?;
                let env: EnvStatusResponse = get(base, "/env/status")?;
                let ui_state: UiState = get(base, "/ui-state")?;
                Ok(vec![Action::BootstrapLoaded(
                    crate::app::state::BootstrapData {
                        health,
                        preferences,
                        env,
                        ui_state,
                    },
                )])
            }
        }
        Effect::FetchEnv => {
            *handled = true;
            {
                let env: EnvStatusResponse = get(base, "/env/status")?;
                Ok(vec![Action::EnvLoaded(env)])
            }
        }
        Effect::PatchPreferences { patch, refresh_env } => {
            *handled = true;
            {
                let preferences: Preferences = send(base, Method::PATCH, "/preferences", patch)?;
                Ok(vec![Action::PreferencesPatched {
                    preferences,
                    refresh_env: *refresh_env,
                }])
            }
        }
        Effect::PersistUiState(ui_state) => {
            *handled = true;
            {
                let _: UiState = send(base, Method::PUT, "/ui-state", ui_state)?;
                Ok(Vec::new())
            }
        }
        Effect::FetchClipboard { .. } => {
            *handled = true;
            {
                let response: ClipboardListResponse = get(base, "/clipboard/list?limit=500")?;
                Ok(vec![Action::ClipboardLoaded(response)])
            }
        }
        Effect::FetchClipboardThumb(id) => {
            *handled = true;
            {
                let bytes = get_bytes(base, &format!("/clipboard/items/{id}/thumb"))?;
                Ok(vec![Action::ClipboardThumbLoaded {
                    id: id.clone(),
                    bytes,
                }])
            }
        }
        Effect::FetchClipboardImage(id) => {
            *handled = true;
            {
                let bytes = get_bytes(base, &format!("/clipboard/items/{id}/image"))?;
                Ok(vec![Action::ClipboardImageLoaded {
                    id: id.clone(),
                    bytes,
                }])
            }
        }
        Effect::ClipboardRemove(id) => {
            *handled = true;
            {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/clipboard/remove",
                    &ClipboardIdRequest { id: id.clone() },
                )?;
                Ok(vec![Action::ClipboardFetch { silent: true }])
            }
        }
        Effect::ClipboardClear => {
            *handled = true;
            {
                let _: usize = send(
                    base,
                    Method::POST,
                    "/clipboard/clear",
                    &serde_json::json!({}),
                )?;
                Ok(vec![Action::ClipboardFetch { silent: true }])
            }
        }
        Effect::ClipboardWrite(id) => {
            *handled = true;
            {
                let _: bool = send(
                    base,
                    Method::POST,
                    "/clipboard/write",
                    &ClipboardIdRequest { id: id.clone() },
                )?;
                Ok(vec![Action::ClipboardFetch { silent: true }])
            }
        }
        Effect::ClipboardUpdate { id, content } => {
            *handled = true;
            {
                let _: ClipboardItem = send(
                    base,
                    Method::POST,
                    "/clipboard/update",
                    &ClipboardUpdateRequest {
                        id: id.clone(),
                        content: content.clone(),
                    },
                )?;
                Ok(vec![Action::ClipboardFetch { silent: true }])
            }
        }
        Effect::FetchSysmon => {
            *handled = true;
            {
                let snapshot: SystemSnapshot = get(base, "/sysmon/snapshot")?;
                Ok(vec![Action::SysmonLoaded(snapshot)])
            }
        }
        Effect::FetchWorkspace => {
            *handled = true;
            {
                let current: Option<WorkspaceMeta> = get(base, "/workspace/current")?;
                let list: Vec<WorkspaceMeta> = get(base, "/workspace/list")?;
                Ok(vec![
                    Action::WorkspaceListLoaded(list),
                    Action::WorkspaceLoaded(current),
                ])
            }
        }
        Effect::WorkspaceOpen(path) => {
            *handled = true;
            {
                let meta: WorkspaceMeta = send(
                    base,
                    Method::POST,
                    "/workspace/open",
                    &WorkspacePathRequest {
                        workspace_path: path.clone(),
                        create: false,
                    },
                )?;
                let list: Vec<WorkspaceMeta> = get(base, "/workspace/list")?;
                Ok(vec![
                    Action::WorkspaceListLoaded(list),
                    Action::WorkspaceLoaded(Some(meta)),
                ])
            }
        }
        Effect::WorkspaceAdd(path) => {
            *handled = true;
            {
                let _meta: WorkspaceMeta = send(
                    base,
                    Method::POST,
                    "/workspace/add",
                    &WorkspacePathRequest {
                        workspace_path: path.clone(),
                        create: false,
                    },
                )?;
                let list: Vec<WorkspaceMeta> = get(base, "/workspace/list")?;
                Ok(vec![Action::WorkspaceListLoaded(list)])
            }
        }
        Effect::WorkspaceRemove(id) => {
            *handled = true;
            {
                let response: WorkspaceRemovedResponse = send(
                    base,
                    Method::POST,
                    "/workspace/remove",
                    &WorkspaceIdRequest { id: id.clone() },
                )?;
                Ok(vec![Action::WorkspaceRemoved {
                    removed: response.removed,
                    current: response.current,
                    workspaces: response.workspaces,
                }])
            }
        }
        Effect::WorkspaceTree { relative_path } => {
            *handled = true;
            {
                let response: WorkspaceTreeResponse = get_query(
                    base,
                    "/workspace/tree",
                    &WorkspaceTreeQuery {
                        workspace_path: None,
                        relative_path: relative_path.clone(),
                    },
                )?;
                Ok(vec![Action::WorkspaceTreeLoaded {
                    relative_path: relative_path.clone(),
                    response,
                }])
            }
        }
        Effect::WorkspaceRead(relative_path) => {
            *handled = true;
            {
                let document: WorkspaceFileDocument = send(
                    base,
                    Method::POST,
                    "/workspace/read",
                    &WorkspaceEntryRequest {
                        relative_path: relative_path.clone(),
                        workspace_path: None,
                    },
                )?;
                Ok(vec![Action::WorkspaceFileLoaded(document)])
            }
        }
        Effect::WorkspaceMedia(relative_path) => {
            *handled = true;
            {
                let bytes = get_bytes_query(
                    base,
                    "/workspace/media",
                    &WorkspaceMediaQuery {
                        relative_path: relative_path.clone(),
                        workspace_path: None,
                    },
                )?;
                Ok(vec![Action::WorkspaceMediaLoaded {
                    path: relative_path.clone(),
                    bytes,
                }])
            }
        }
        Effect::WorkspaceSaveFile {
            relative_path,
            content,
            expected_modified_at,
        } => {
            *handled = true;
            {
                let document: WorkspaceFileDocument = send(
                    base,
                    Method::POST,
                    "/workspace/update-file",
                    &WorkspaceUpdateFileRequest {
                        relative_path: relative_path.clone(),
                        content: content.clone(),
                        expected_modified_at: Some(*expected_modified_at),
                        workspace_path: None,
                    },
                )?;
                Ok(vec![Action::WorkspaceEditorSaved(document)])
            }
        }
        Effect::WorkspaceSearch {
            request,
            mode,
            generation,
        } => {
            *handled = true;
            match mode {
                FilesSearchMode::FileNames => {
                    let response: WorkspaceFileNameSearchResponse =
                        send(base, Method::POST, "/workspace/search-file-names", request)?;
                    if request.offset.is_some() {
                        Ok(vec![Action::WorkspaceFileNameSearchMoreLoaded {
                            response,
                            generation: *generation,
                        }])
                    } else {
                        Ok(vec![Action::WorkspaceFileNameSearchLoaded {
                            response,
                            generation: *generation,
                        }])
                    }
                }
                FilesSearchMode::Content => {
                    let response: WorkspaceSearchResponse =
                        send(base, Method::POST, "/workspace/search-in-files", request)?;
                    if request.offset.is_some() {
                        Ok(vec![Action::WorkspaceContentSearchMoreLoaded {
                            response,
                            generation: *generation,
                        }])
                    } else {
                        Ok(vec![Action::WorkspaceContentSearchLoaded {
                            response,
                            generation: *generation,
                        }])
                    }
                }
            }
        }
        Effect::WorkspaceMutation(mutation) => {
            *handled = true;
            match mutation {
                WorkspaceMutation::CreateFile { relative_path } => {
                    let document: WorkspaceFileDocument = send(
                        base,
                        Method::POST,
                        "/workspace/file",
                        &WorkspaceCreateFileRequest {
                            relative_path: relative_path.clone(),
                            content: None,
                            workspace_path: None,
                        },
                    )?;
                    Ok(vec![Action::WorkspaceOpSucceeded {
                        path: Some(document.path),
                    }])
                }
                WorkspaceMutation::CreateFolder { relative_path } => {
                    let _: bool = send(
                        base,
                        Method::POST,
                        "/workspace/folder",
                        &WorkspaceEntryRequest {
                            relative_path: relative_path.clone(),
                            workspace_path: None,
                        },
                    )?;
                    Ok(vec![Action::WorkspaceOpSucceeded {
                        path: Some(relative_path.clone()),
                    }])
                }
                WorkspaceMutation::Rename {
                    relative_path,
                    new_name,
                } => {
                    let path: String = send(
                        base,
                        Method::POST,
                        "/workspace/rename",
                        &WorkspaceRenameRequest {
                            relative_path: relative_path.clone(),
                            new_name: new_name.clone(),
                            workspace_path: None,
                        },
                    )?;
                    Ok(vec![Action::WorkspaceOpSucceeded { path: Some(path) }])
                }
                WorkspaceMutation::Delete { relative_path } => {
                    let _: bool = send(
                        base,
                        Method::POST,
                        "/workspace/delete",
                        &WorkspaceEntryRequest {
                            relative_path: relative_path.clone(),
                            workspace_path: None,
                        },
                    )?;
                    Ok(vec![Action::WorkspaceOpSucceeded { path: None }])
                }
                WorkspaceMutation::Duplicate {
                    relative_path,
                    new_path,
                    target_workspace_path,
                } => {
                    let _: bool = send(
                        base,
                        Method::POST,
                        "/workspace/duplicate",
                        &WorkspacePathPairRequest {
                            relative_path: relative_path.clone(),
                            new_path: new_path.clone(),
                            workspace_path: None,
                            target_workspace_path: target_workspace_path.clone(),
                        },
                    )?;
                    Ok(vec![Action::WorkspaceOpSucceeded {
                        path: Some(new_path.clone()),
                    }])
                }
                WorkspaceMutation::Move {
                    relative_path,
                    new_path,
                    target_workspace_path,
                } => {
                    let _: bool = send(
                        base,
                        Method::POST,
                        "/workspace/move",
                        &WorkspacePathPairRequest {
                            relative_path: relative_path.clone(),
                            new_path: new_path.clone(),
                            workspace_path: None,
                            target_workspace_path: target_workspace_path.clone(),
                        },
                    )?;
                    Ok(vec![Action::WorkspaceOpSucceeded {
                        path: Some(new_path.clone()),
                    }])
                }
            }
        }
        Effect::WorkspaceOutline(relative_path) => {
            *handled = true;
            {
                let items: Vec<WorkspaceOutlineItem> = send(
                    base,
                    Method::POST,
                    "/workspace/outline",
                    &WorkspaceEntryRequest {
                        relative_path: relative_path.clone(),
                        workspace_path: None,
                    },
                )?;
                Ok(vec![Action::WorkspaceOutlineLoaded {
                    path: relative_path.clone(),
                    items,
                }])
            }
        }
        Effect::ChangesStatus {
            workspace_path,
            generation,
        } => {
            *handled = true;
            {
                let snapshot: GitSnapshot = send(
                    base,
                    Method::POST,
                    "/workspace/git/status",
                    &WorkspaceGitRequest {
                        workspace_path: Some(workspace_path.clone()),
                    },
                )?;
                Ok(vec![Action::ChangesStatusLoaded {
                    snapshot,
                    generation: *generation,
                }])
            }
        }
        Effect::ChangesInit {
            workspace_path,
            generation,
        } => {
            *handled = true;
            {
                let snapshot: GitSnapshot = send(
                    base,
                    Method::POST,
                    "/workspace/git/init",
                    &WorkspaceGitInitRequest {
                        workspace_path: workspace_path.clone(),
                    },
                )?;
                Ok(vec![Action::ChangesInitSucceeded {
                    snapshot,
                    generation: *generation,
                }])
            }
        }
        Effect::ChangesPreview {
            workspace_path,
            relative_path,
            generation,
        } => {
            *handled = true;
            {
                let preview: WorkspaceChangePreview = send(
                    base,
                    Method::POST,
                    "/workspace/change-preview",
                    &WorkspaceEntryRequest {
                        relative_path: relative_path.clone(),
                        workspace_path: Some(workspace_path.clone()),
                    },
                )?;
                Ok(vec![Action::ChangesPreviewLoaded {
                    preview,
                    generation: *generation,
                }])
            }
        }
        Effect::ChangesGit {
            workspace_path,
            action,
            generation,
        } => {
            *handled = true;
            {
                let snapshot: GitSnapshot = match action {
                    GitAction::StageFile { relative_path } => send(
                        base,
                        Method::POST,
                        "/workspace/git/stage",
                        &WorkspaceGitFileRequest {
                            relative_path: relative_path.clone(),
                            workspace_path: Some(workspace_path.clone()),
                        },
                    )?,
                    GitAction::UnstageFile { relative_path } => send(
                        base,
                        Method::POST,
                        "/workspace/git/unstage",
                        &WorkspaceGitFileRequest {
                            relative_path: relative_path.clone(),
                            workspace_path: Some(workspace_path.clone()),
                        },
                    )?,
                    GitAction::DiscardFile { relative_path } => send(
                        base,
                        Method::POST,
                        "/workspace/git/discard",
                        &WorkspaceGitFileRequest {
                            relative_path: relative_path.clone(),
                            workspace_path: Some(workspace_path.clone()),
                        },
                    )?,
                    GitAction::StageAll => send(
                        base,
                        Method::POST,
                        "/workspace/git/stage-all",
                        &WorkspaceGitRepoRequest {
                            workspace_path: workspace_path.clone(),
                        },
                    )?,
                    GitAction::UnstageAll => send(
                        base,
                        Method::POST,
                        "/workspace/git/unstage-all",
                        &WorkspaceGitRepoRequest {
                            workspace_path: workspace_path.clone(),
                        },
                    )?,
                    GitAction::DiscardAll => send(
                        base,
                        Method::POST,
                        "/workspace/git/discard-all",
                        &WorkspaceGitRepoRequest {
                            workspace_path: workspace_path.clone(),
                        },
                    )?,
                    GitAction::Commit { message, stage_all } => send(
                        base,
                        Method::POST,
                        "/workspace/git/commit",
                        &WorkspaceGitCommitRequest {
                            workspace_path: workspace_path.clone(),
                            message: message.clone(),
                            stage_all: *stage_all,
                        },
                    )?,
                };
                Ok(vec![Action::ChangesOperationSucceeded {
                    snapshot,
                    operation: action.clone(),
                    generation: *generation,
                }])
            }
        }
        _ => Ok(Vec::new()),
    }
}
