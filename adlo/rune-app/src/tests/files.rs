use super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use crate::features::files::FileEditor;
use crate::features::files::FileOpKind;
use crate::features::files::FilesSearchMode;
use crate::features::files::WorkspaceMutation;
use adlo_protocol::WorkspaceFileDocument;
use adlo_protocol::WorkspaceFileNameHit;
use adlo_protocol::WorkspaceFileNameSearchResponse;
use adlo_protocol::WorkspaceMeta;
use adlo_protocol::WorkspaceOutlineItem;
use adlo_protocol::WorkspaceSearchHit;
use adlo_protocol::WorkspaceSearchResponse;

#[test]
fn r2_files_tree_expands_locally_selects_files_and_keeps_editor_pending_visible() {
    let mut state = AppState::new(None, None);
    scenes::scene_files(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("files-panel").is_some());
    assert!(rt.find("files-empty").is_none());
    assert!(rt.find("file-node-src").is_some());
    assert!(rt.find("file-node-tests").is_some());
    assert!(rt.find("file-node-src:main.rs").is_none());
    click(&mut rt, "file-node-src");
    assert!(rt.state.files.expanded.contains("src"));
    assert!(rt.find("file-node-src:main.rs").is_some());
    click(&mut rt, "file-node-README.md");
    assert_eq!(rt.state.files.selected.as_deref(), Some("README.md"));
    assert!(rt.find("files-selection").is_some());
    assert!(rt.find("files-editor-footer").is_some());
    click(&mut rt, "file-node-src");
    assert!(!rt.state.files.expanded.contains("src"));
    assert!(rt.find("file-node-src:main.rs").is_none());
}

#[test]
fn r2_workspace_actions_emit_real_backend_effects_with_server_and_require_it() {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    scenes::scene_files(&mut state);
    assert!(matches!(
        update(&mut state, Action::WorkspaceOpen("E:/workspaces/other".into())).as_slice(),
        [Effect::WorkspaceOpen(path)] if path == "E:/workspaces/other"
    ));
    assert!(matches!(
        update(&mut state, Action::WorkspaceRefresh).as_slice(),
        [Effect::FetchWorkspace]
    ));
    assert!(matches!(
        update(&mut state, Action::WorkspaceNodeToggle("tests".into())).as_slice(),
        [Effect::WorkspaceTree { relative_path: Some(path) }] if path == "tests"
    ));
    let effects = update(
        &mut state,
        Action::WorkspaceTreeFailed {
            relative_path: Some("tests".into()),
            message: "offline".into(),
        },
    );
    assert!(effects.is_empty());
    assert!(!state.files.expanded.contains("tests"));
    assert_eq!(state.files.tree_error.as_deref(), Some("offline"));

    let mut offline = AppState::new(None, None);
    scenes::scene_files(&mut offline);
    assert!(
        update(
            &mut offline,
            Action::WorkspaceOpen("E:/workspaces/x".into())
        )
        .is_empty()
    );
    assert!(offline.files.error.is_some());
    assert!(update(&mut offline, Action::WorkspaceRefresh).is_empty());
}

#[test]
fn r2b_search_operations_outline_and_events_dispatch_real_effects() {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    scenes::scene_files(&mut state);
    state.files.selected = Some("src/main.rs".into());
    state.files.search = rune::TextEdit::new("main");
    assert!(matches!(
        update(&mut state, Action::WorkspaceSearchSubmitted).as_slice(),
        [Effect::WorkspaceSearch { request, mode: FilesSearchMode::FileNames, .. }]
            if request.query == "main" && !request.match_case
    ));
    let generation = state.files.search_generation;
    assert!(matches!(
        update(
            &mut state,
            Action::WorkspaceFileNameSearchLoaded {
                response: WorkspaceFileNameSearchResponse {
                    hits: vec![WorkspaceFileNameHit {
                        path: "src/main.rs".into(),
                        name: "main.rs".into(),
                    }],
                    has_more: false,
                },
                generation,
            }
        )
        .as_slice(),
        []
    ));
    assert!(state.files.name_hits.is_some());
    update(
        &mut state,
        Action::WorkspaceSearchModeSelected(FilesSearchMode::Content),
    );
    update(&mut state, Action::WorkspaceSearchMatchCaseToggle);
    update(&mut state, Action::WorkspaceSearchWholeWordToggle);
    update(&mut state, Action::WorkspaceSearchUseRegexToggle);
    assert!(matches!(
        update(&mut state, Action::WorkspaceSearchSubmitted).as_slice(),
        [Effect::WorkspaceSearch { request, mode: FilesSearchMode::Content, .. }]
            if request.match_case && request.whole_word && request.use_regex
    ));
    let generation = state.files.search_generation;
    update(
        &mut state,
        Action::WorkspaceContentSearchLoaded {
            response: WorkspaceSearchResponse {
                hits: vec![WorkspaceSearchHit {
                    path: "src/main.rs".into(),
                    line: 1,
                    preview: "fn main() {}".into(),
                }],
                has_more: false,
            },
            generation,
        },
    );
    assert!(state.files.content_hits.is_some());

    update(&mut state, Action::WorkspaceOpOpen(FileOpKind::NewFile));
    state.files.op.as_mut().unwrap().input = rune::TextEdit::new("docs/new.md");
    assert!(matches!(
        update(&mut state, Action::WorkspaceOpSubmit).as_slice(),
        [Effect::WorkspaceMutation(WorkspaceMutation::CreateFile { relative_path })]
            if relative_path == "docs/new.md"
    ));
    assert!(state.files.op_busy);
    assert!(matches!(
        update(
            &mut state,
            Action::WorkspaceOpSucceeded {
                path: Some("docs/new.md".into())
            }
        )
        .as_slice(),
        [Effect::FetchWorkspace]
    ));
    assert!(state.files.op.is_none() && !state.files.op_busy);

    state.files.selected = Some("src/main.rs".into());
    update(&mut state, Action::WorkspaceOpOpen(FileOpKind::Rename));
    state.files.op.as_mut().unwrap().input = rune::TextEdit::new("lib.rs");
    assert!(matches!(
        update(&mut state, Action::WorkspaceOpSubmit).as_slice(),
        [Effect::WorkspaceMutation(WorkspaceMutation::Rename { relative_path, new_name })]
            if relative_path == "src/main.rs" && new_name == "lib.rs"
    ));
    update(&mut state, Action::WorkspaceOpCancel);
    assert!(state.files.op.is_none());

    assert!(matches!(
        update(
            &mut state,
            Action::WorkspaceOutlineRequest("src/main.rs".into())
        )
        .as_slice(),
        [Effect::WorkspaceOutline(path)] if path == "src/main.rs"
    ));
    update(
        &mut state,
        Action::WorkspaceOutlineLoaded {
            path: "src/main.rs".into(),
            items: vec![WorkspaceOutlineItem {
                id: "line-1".into(),
                label: "main".into(),
                kind: "function".into(),
                line: 1,
            }],
        },
    );
    assert!(state.files.outline.is_some());

    let event = adlo_protocol::EventEnvelope::new(
        "workspace.file.changed",
        serde_json::json!({"operation": "updated", "path": "src/main.rs"}),
    );
    let effects = update(&mut state, Action::ServerEvent(event));
    assert!(matches!(
        effects.first(),
        Some(Effect::WorkspaceTree {
            relative_path: None
        })
    ));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ChangesStatus { .. }))
    );
    assert!(matches!(
        update(
            &mut state,
            Action::WorkspaceFileLoaded(WorkspaceFileDocument {
                path: "src/main.rs".into(),
                content: "fn main() {}".into(),
                last_modified_at: 1,
            })
        )
        .as_slice(),
        []
    ));
    assert_eq!(
        state.files.document.as_ref().unwrap().content,
        "fn main() {}"
    );

    let mut offline = AppState::new(None, None);
    scenes::scene_files(&mut offline);
    offline.files.search = rune::TextEdit::new("main");
    assert!(update(&mut offline, Action::WorkspaceSearchSubmitted).is_empty());
    assert!(offline.files.search_error.is_some());
    offline.files.selected = Some("README.md".into());
    update(&mut offline, Action::WorkspaceOpOpen(FileOpKind::Delete));
    assert!(update(&mut offline, Action::WorkspaceOpSubmit).is_empty());
    assert!(offline.files.op.as_ref().unwrap().error.is_some());
}

#[test]
fn r2b_files_panel_renders_search_results_outline_preview_and_op_forms() {
    let mut state = AppState::new(None, None);
    scenes::scene_files(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("files-search-toggle").is_some());
    assert!(rt.find("files-action-new-file").is_some());
    assert!(rt.find("files-action-rename").is_some());
    assert!(rt.find("files-action-outline").is_some());
    click(&mut rt, "files-search-toggle");
    assert!(rt.find("files-search-input").is_some());
    assert!(rt.find("files-search-submit").is_some());

    rt.update(|s, _| {
        s.files.name_hits = Some(WorkspaceFileNameSearchResponse {
            hits: vec![WorkspaceFileNameHit {
                path: "src/main.rs".into(),
                name: "main.rs".into(),
            }],
            has_more: true,
        });
    });
    rt.frame(0.0);
    assert!(rt.find("files-search-hit-0").is_some());
    assert!(rt.find("files-search-more").is_some());
    assert!(rt.find("files-search-load-more").is_some());

    rt.update(|s, _| {
        s.files.name_hits = None;
        s.files.content_hits = Some(WorkspaceSearchResponse {
            hits: vec![WorkspaceSearchHit {
                path: "src/main.rs".into(),
                line: 1,
                preview: "fn main() {}".into(),
            }],
            has_more: false,
        });
    });
    rt.frame(0.0);
    assert!(rt.find("files-search-hit-0").is_some());

    click(&mut rt, "files-search-toggle");
    rt.update(|s, _| {
        s.files.content_hits = None;
        s.files.outline = Some((
            "src/main.rs".into(),
            vec![WorkspaceOutlineItem {
                id: "line-1".into(),
                label: "main".into(),
                kind: "function".into(),
                line: 1,
            }],
        ));
    });
    rt.frame(0.0);
    assert!(rt.find("files-outline").is_some());
    assert!(rt.find("files-outline-line-1").is_some());

    rt.update(|s, _| {
        s.files.outline = None;
        let document = WorkspaceFileDocument {
            path: "src/main.rs".into(),
            content: "fn main() {}".into(),
            last_modified_at: 1,
        };
        s.files.editor = Some(FileEditor::from_document(&document));
        s.files.document = Some(document);
    });
    rt.frame(0.0);
    assert!(rt.find("files-detail").is_some());
    assert!(rt.find("files-editor-input").is_some());
    assert!(rt.find("files-editor-save").is_some());
    assert!(rt.find("files-editor-footer").is_some());

    rt.update(|s, _| {
        s.files.selected = Some("README.md".into());
        s.files.open_op(FileOpKind::Rename).unwrap();
    });
    rt.frame(0.0);
    assert!(rt.find("files-op-form").is_some());
    assert!(rt.find("files-op-input").is_some());
    assert!(rt.find("files-op-confirm").is_some());
    assert!(rt.find("files-op-cancel").is_some());
    for _ in 0..15 {
        rt.frame(1.0 / 60.0);
    }
    click(&mut rt, "files-op-cancel");
    assert!(rt.state.files.op.is_none());
    rt.update(|s, _| {
        s.files.selected = Some("README.md".into());
        s.files.open_op(FileOpKind::Rename).unwrap();
    });
    rt.frame(0.0);
    for _ in 0..15 {
        rt.frame(1.0 / 60.0);
    }
    click(&mut rt, "files-op-confirm");
    assert!(rt.state.files.op.as_ref().unwrap().error.is_some());
}

#[test]
fn r2c_editor_save_conflict_autosave_switch_and_reload_are_safe() {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    scenes::scene_files_preview(&mut state);
    assert!(!state.files.editor.as_ref().unwrap().dirty);
    let edited = "fn main() { changed }\n";
    state.files.editor.as_mut().unwrap().text.text = edited.into();
    assert!(update(&mut state, Action::WorkspaceEditorChanged).is_empty());
    assert!(state.files.editor.as_ref().unwrap().dirty);
    assert!(matches!(
        update(&mut state, Action::WorkspaceEditorSave).as_slice(),
        [Effect::WorkspaceSaveFile { relative_path, content, expected_modified_at }]
            if relative_path == "src/main.rs"
                && content == edited
                && *expected_modified_at == 1
    ));
    assert!(state.files.editor.as_ref().unwrap().saving);

    update(
        &mut state,
        Action::WorkspaceEditorConflict("conflict: file was modified on disk".into()),
    );
    let editor = state.files.editor.as_ref().unwrap();
    assert!(editor.conflict && editor.dirty && !editor.saving);
    assert_eq!(editor.text.text, edited);
    assert!(editor.error.is_some());

    let effects = update(&mut state, Action::WorkspaceNodeSelect("README.md".into()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::WorkspaceSaveFile { relative_path, .. }] if relative_path == "src/main.rs"
    ));
    assert_eq!(state.files.pending_open.as_deref(), Some("README.md"));
    assert_eq!(state.files.selected.as_deref(), Some("src/main.rs"));

    let effects = update(
        &mut state,
        Action::WorkspaceEditorSaved(WorkspaceFileDocument {
            path: "src/main.rs".into(),
            content: edited.into(),
            last_modified_at: 2,
        }),
    );
    assert!(matches!(effects.first(), Some(Effect::WorkspaceRead(path)) if path == "README.md"));
    assert_eq!(state.files.selected.as_deref(), Some("README.md"));
    assert!(state.files.editor.is_none());

    update(
        &mut state,
        Action::WorkspaceFileLoaded(WorkspaceFileDocument {
            path: "README.md".into(),
            content: "# readme".into(),
            last_modified_at: 3,
        }),
    );
    assert!(!state.files.editor.as_ref().unwrap().dirty);
    assert!(matches!(
        update(
            &mut state,
            Action::WorkspaceNodeSelect("src/main.rs".into())
        )
        .as_slice(),
        [Effect::WorkspaceRead(path)] if path == "src/main.rs"
    ));
    update(
        &mut state,
        Action::WorkspaceFileLoaded(WorkspaceFileDocument {
            path: "src/main.rs".into(),
            content: "fn main() {}\n".into(),
            last_modified_at: 4,
        }),
    );
    let event = adlo_protocol::EventEnvelope::new(
        "workspace.file.changed",
        serde_json::json!({"operation": "updated", "path": "src/main.rs"}),
    );
    let effects = update(&mut state, Action::ServerEvent(event));
    assert!(matches!(
        effects.first(),
        Some(Effect::WorkspaceTree {
            relative_path: None
        })
    ));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ChangesStatus { .. }))
    );
    assert!(state.files.editor.is_some());
    assert_eq!(state.files.selected.as_deref(), Some("src/main.rs"));
    let external_event = adlo_protocol::EventEnvelope::new(
        "workspace.file.changed",
        serde_json::json!({
            "operation": "external",
            "kind": "updated",
            "path": "src/main.rs"
        }),
    );
    let effects = update(&mut state, Action::ServerEvent(external_event));
    assert!(matches!(
        effects.first(),
        Some(Effect::WorkspaceTree {
            relative_path: None
        })
    ));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ChangesStatus { .. }))
    );
    assert!(state.files.editor.as_ref().unwrap().external_change);
    state.files.editor.as_mut().unwrap().text.text = "draft".into();
    update(&mut state, Action::WorkspaceEditorChanged);
    assert!(update(&mut state, Action::WorkspaceOpOpen(FileOpKind::NewFile)).is_empty());
    assert!(state.files.op.is_none());
    assert!(state.files.action_error.is_some());
    assert_eq!(state.files.editor.as_ref().unwrap().text.text, "draft");

    let effects = update(&mut state, Action::WorkspaceEditorReload);
    assert!(matches!(
        effects.as_slice(),
        [Effect::WorkspaceRead(path)] if path == "src/main.rs"
    ));
    assert!(state.files.editor.is_none());
}

#[test]
fn r2c_editor_renders_dirty_marker_save_button_and_offline_error() {
    let mut state = AppState::new(None, None);
    scenes::scene_files_preview(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("files-editor-input").is_some());
    assert!(rt.find("files-editor-save").is_some());
    assert!(rt.find("files-editor-footer").is_some());
    assert!(rt.find("files-editor-dirty").is_none());

    rt.update(|s, _| {
        s.files.editor.as_mut().unwrap().text.text = "fn main() { edited }\n".into();
        let _ = update(s, Action::WorkspaceEditorChanged);
    });
    rt.frame(0.0);
    assert!(rt.find("files-editor-dirty").is_some());

    rt.update(|s, _| {
        let _ = update(s, Action::WorkspaceEditorSave);
    });
    rt.frame(0.0);
    assert!(rt.find("files-editor-error").is_some());
    assert!(rt.find("files-editor-reload").is_some());
    assert!(rt.state.files.editor.as_ref().unwrap().error.is_some());
    assert!(rt.state.files.editor.as_ref().unwrap().dirty);
    rt.update(|s, _| {
        s.files.editor.as_mut().unwrap().external_change = true;
    });
    rt.frame(0.0);
    assert!(rt.find("files-editor-external").is_some());
}

#[test]
fn r2c2_old_files_header_toggles_navigator_search_and_primary_preview() {
    let mut state = AppState::new(None, None);
    scenes::scene_files_preview(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("files-nav-toggle").is_some());
    assert!(rt.find("files-search-toggle").is_some());
    assert!(rt.find("files-history-back").is_some());
    assert!(rt.find("files-history-forward").is_some());
    assert!(rt.find("files-preview-toggle").is_some());
    assert!(rt.find("files-navigator").is_some());
    assert!(rt.find("files-navigator-header").is_some());
    assert!(rt.find("files-workspace-name").is_some());
    assert!(rt.find("files-refresh").is_some());
    assert!(rt.find("files-open-folder").is_some());
    assert!(rt.find("files-primary").is_some());
    let navigator = rect(&rt, "files-navigator");
    assert!(
        (navigator[2] - 180.0).abs() < 0.01,
        "navigator width: {navigator:?}"
    );
    let open_primary = rect(&rt, "files-primary");
    assert!(
        open_primary[2] >= 190.0,
        "editor should fill remaining Files panel width: {open_primary:?}"
    );

    click(&mut rt, "files-nav-toggle");
    assert!(rt.find("files-navigator").is_none());
    for _ in 0..20 {
        rt.frame(1.0 / 60.0);
    }
    let collapsed_primary = rect(&rt, "files-primary");
    assert!(
        collapsed_primary[2] > open_primary[2] + 100.0,
        "collapsing navigator must give width to editor: open={open_primary:?} collapsed={collapsed_primary:?}"
    );
    click(&mut rt, "files-nav-toggle");
    assert!(rt.find("files-navigator").is_some());

    click(&mut rt, "files-search-toggle");
    assert!(rt.find("files-search-input").is_some());
    assert!(rt.find("file-tree").is_none());
    click(&mut rt, "files-search-toggle");
    assert!(rt.find("file-tree").is_some());

    assert!(rt.find("files-editor-input").is_some());
    click(&mut rt, "files-preview-toggle");
    assert!(rt.find("files-preview-text").is_some());
    assert!(rt.find("files-preview-content").is_some());
    assert!(rt.find("files-editor-input").is_none());
    click(&mut rt, "files-preview-toggle");
    assert!(rt.find("files-editor-input").is_some());
    rt.update(|s, _| {
        s.files.editor.as_mut().unwrap().path = "photo.png".into();
        s.files.preview_mode = true;
    });
    rt.frame(0.0);
    assert!(rt.find("files-preview-unsupported").is_some());
}

#[test]
fn r2c2_file_history_records_truncates_and_autosaves_before_navigation() {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    scenes::scene_files(&mut state);
    let open = |state: &mut AppState, path: &str| {
        assert!(matches!(
            update(state, Action::WorkspaceNodeSelect(path.into())).as_slice(),
            [Effect::WorkspaceRead(read)] if read == path
        ));
        let document = WorkspaceFileDocument {
            path: path.into(),
            content: format!("// {path}\n"),
            last_modified_at: 1,
        };
        update(state, Action::WorkspaceFileLoaded(document));
    };
    open(&mut state, "src/main.rs");
    assert_eq!(state.files.file_history, vec!["src/main.rs".to_string()]);
    assert_eq!(state.files.history_index, Some(0));
    open(&mut state, "README.md");
    assert_eq!(
        state.files.file_history,
        vec!["src/main.rs".to_string(), "README.md".to_string()]
    );
    assert_eq!(state.files.history_index, Some(1));

    assert!(matches!(
        update(&mut state, Action::WorkspaceHistoryBack).as_slice(),
        [Effect::WorkspaceRead(path)] if path == "src/main.rs"
    ));
    update(
        &mut state,
        Action::WorkspaceFileLoaded(WorkspaceFileDocument {
            path: "src/main.rs".into(),
            content: "// src/main.rs\n".into(),
            last_modified_at: 1,
        }),
    );
    assert_eq!(state.files.history_index, Some(0));
    assert!(matches!(
        update(&mut state, Action::WorkspaceHistoryForward).as_slice(),
        [Effect::WorkspaceRead(path)] if path == "README.md"
    ));
    update(
        &mut state,
        Action::WorkspaceFileLoaded(WorkspaceFileDocument {
            path: "README.md".into(),
            content: "// README.md\n".into(),
            last_modified_at: 1,
        }),
    );
    assert_eq!(state.files.history_index, Some(1));

    update(&mut state, Action::WorkspaceHistoryBack);
    update(
        &mut state,
        Action::WorkspaceFileLoaded(WorkspaceFileDocument {
            path: "src/main.rs".into(),
            content: "// src/main.rs\n".into(),
            last_modified_at: 1,
        }),
    );
    open(&mut state, "src/lib.rs");
    assert_eq!(
        state.files.file_history,
        vec!["src/main.rs".to_string(), "src/lib.rs".to_string()]
    );
    assert_eq!(state.files.history_index, Some(1));

    state.files.editor.as_mut().unwrap().text.text = "draft lib".into();
    update(&mut state, Action::WorkspaceEditorChanged);
    assert!(matches!(
        update(&mut state, Action::WorkspaceHistoryBack).as_slice(),
        [Effect::WorkspaceSaveFile { relative_path, content, .. }]
            if relative_path == "src/lib.rs" && content == "draft lib"
    ));
    assert_eq!(state.files.pending_open.as_deref(), Some("src/main.rs"));
    assert!(!state.files.pending_history_record);
    assert_eq!(state.files.pending_history_index, Some(0));
    let effects = update(
        &mut state,
        Action::WorkspaceEditorSaved(WorkspaceFileDocument {
            path: "src/lib.rs".into(),
            content: "draft lib".into(),
            last_modified_at: 2,
        }),
    );
    assert!(matches!(effects.first(), Some(Effect::WorkspaceRead(path)) if path == "src/main.rs"));
    update(
        &mut state,
        Action::WorkspaceFileLoaded(WorkspaceFileDocument {
            path: "src/main.rs".into(),
            content: "// src/main.rs\n".into(),
            last_modified_at: 1,
        }),
    );
    assert_eq!(
        state.files.file_history,
        vec!["src/main.rs".to_string(), "src/lib.rs".to_string()]
    );
    assert_eq!(state.files.history_index, Some(0));
}

#[test]
fn r2c2c_image_selection_uses_media_route_decodes_and_renders_preview() {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    scenes::scene_files(&mut state);
    assert!(matches!(
        update(&mut state, Action::WorkspaceNodeSelect("pixel.png".into())).as_slice(),
        [Effect::WorkspaceMedia(path)] if path == "pixel.png"
    ));
    assert!(state.files.media_loading);
    assert!(state.files.preview_mode);
    assert!(state.files.editor.is_none());
    let mut png = Vec::new();
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(40, 30, |x, y| {
        image::Rgb([(x * 5) as u8, (y * 7) as u8, 140])
    }))
    .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
    .unwrap();
    update(
        &mut state,
        Action::WorkspaceMediaLoaded {
            path: "pixel.png".into(),
            bytes: png,
        },
    );
    assert!(!state.files.media_loading);
    assert!(state.files.media_preview.is_some());
    assert_eq!(state.files.file_history, vec!["pixel.png".to_string()]);
    assert_eq!(state.files.history_index, Some(0));
    assert!(state.files.preview_mode);

    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("files-preview-image").is_some());
    assert!(rt.find("files-preview-image-canvas").is_some());
    assert!(rt.find("files-preview-toggle").is_some());
    assert!(update(&mut rt.state, Action::WorkspacePreviewToggle).is_empty());
    assert!(rt.state.files.preview_mode);
}

#[test]
fn r2c2d_search_load_more_appends_pages_and_requests_next_offset() {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    scenes::scene_files(&mut state);
    state.files.search = rune::TextEdit::new("main");
    state.files.search_exclude = rune::TextEdit::new("vendor, build");
    update(
        &mut state,
        Action::WorkspaceSearchModeSelected(FilesSearchMode::Content),
    );
    assert!(matches!(
        update(&mut state, Action::WorkspaceSearchSubmitted).as_slice(),
        [Effect::WorkspaceSearch { request, mode: FilesSearchMode::Content, .. }]
            if request.offset.is_none()
                && request.excluded_paths == vec!["vendor".to_string(), "build".to_string()]
    ));
    let generation = state.files.search_generation;
    update(
        &mut state,
        Action::WorkspaceContentSearchLoaded {
            response: WorkspaceSearchResponse {
                hits: vec![WorkspaceSearchHit {
                    path: "src/main.rs".into(),
                    line: 1,
                    preview: "fn main() {}".into(),
                }],
                has_more: true,
            },
            generation,
        },
    );
    assert_eq!(state.files.content_hits.as_ref().unwrap().hits.len(), 1);
    let generation = state.files.search_generation;
    assert!(matches!(
        update(&mut state, Action::WorkspaceSearchMore).as_slice(),
        [Effect::WorkspaceSearch { request, mode: FilesSearchMode::Content, .. }]
            if request.query == "main" && request.offset == Some(1)
    ));
    assert!(state.files.search_loading);
    update(
        &mut state,
        Action::WorkspaceContentSearchMoreLoaded {
            response: WorkspaceSearchResponse {
                hits: vec![WorkspaceSearchHit {
                    path: "src/lib.rs".into(),
                    line: 7,
                    preview: "pub fn main_entry() {}".into(),
                }],
                has_more: false,
            },
            generation,
        },
    );
    let content = state.files.content_hits.as_ref().unwrap();
    assert_eq!(content.hits.len(), 2);
    assert_eq!(content.hits[1].path, "src/lib.rs");
    assert!(!content.has_more);
    assert!(!state.files.search_loading);
    assert!(update(&mut state, Action::WorkspaceSearchMore).is_empty());

    let stale_generation = state.files.search_generation;
    state.files.search_loading = true;
    update(&mut state, Action::WorkspaceSearchCancel);
    assert!(!state.files.search_loading);
    assert!(state.files.content_hits.is_none());
    assert_ne!(state.files.search_generation, stale_generation);
    update(
        &mut state,
        Action::WorkspaceContentSearchLoaded {
            response: WorkspaceSearchResponse {
                hits: vec![WorkspaceSearchHit {
                    path: "stale.txt".into(),
                    line: 1,
                    preview: "stale".into(),
                }],
                has_more: false,
            },
            generation: stale_generation,
        },
    );
    assert!(state.files.content_hits.is_none());
}

#[test]
fn r2c2d_files_context_menu_copies_paths_and_toggles_word_wrap() {
    let mut state = AppState::new(None, None);
    scenes::scene_files_preview(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    rt.frame(0.0);
    assert!(rt.find("files-context-menu").is_some());

    click(&mut rt, "files-context-menu");
    assert!(rt.popup_menu().is_some());
    rt.resolve_popup(Some("copy-relative")).unwrap();
    rt.frame(0.0);
    assert_eq!(board.content().unwrap().text(), "src/main.rs");

    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }
    click(&mut rt, "files-context-menu");
    rt.resolve_popup(Some("copy-full")).unwrap();
    rt.frame(0.0);
    let full = board.content().unwrap().text().to_string();
    assert!(
        full.ends_with("src\\main.rs") || full.ends_with("src/main.rs"),
        "full path should include the workspace-relative tail: {full}"
    );

    assert!(!rt.state.files.editor.as_ref().unwrap().word_wrap);
    assert!(update(&mut rt.state, Action::WorkspaceWordWrapToggle).is_empty());
    rt.frame(0.0);
    assert!(rt.state.files.editor.as_ref().unwrap().word_wrap);
    assert!(rt.find("files-editor-input").is_some());
    assert!(rt.state.files.editor.as_ref().unwrap().show_line_numbers);
    assert!(rt.find("files-editor-gutter").is_some());
    assert!(rt.find("files-editor-line-1").is_some());
    rt.update(|s, _| {
        assert!(update(s, Action::WorkspaceLineNumbersToggle).is_empty());
    });
    rt.frame(0.0);
    assert!(!rt.state.files.editor.as_ref().unwrap().show_line_numbers);
    assert!(rt.find("files-editor-gutter").is_none());
}

#[test]
fn r2c2d_workspace_switcher_lists_registered_workspaces_and_opens_selected() {
    let mut state = AppState::new(None, None);
    scenes::scene_files_preview(&mut state);
    let current = state.files.current.clone().unwrap();
    let other = WorkspaceMeta {
        id: "workspace-other".into(),
        path: "E:/workspaces/other".into(),
        root_path: "E:/workspaces/other".into(),
        name: "other".into(),
        created_at: 1,
        updated_at: 1,
        last_opened_at: 1,
    };
    assert!(
        update(
            &mut state,
            Action::WorkspaceListLoaded(vec![current, other])
        )
        .is_empty()
    );
    assert_eq!(state.files.workspaces.len(), 2);

    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("files-workspace-switcher").is_some());
    assert!(rt.find("files-workspace-name").is_some());
    assert!(rt.find("files-workspace-sidebar").is_some());
    assert!(rt.find("files-workspace-row-workspace-other").is_some());
    click(&mut rt, "files-workspace-switcher");
    assert!(rt.popup_menu().is_some());
    rt.resolve_popup(Some("workspace-other")).unwrap();
    rt.frame(0.0);
    assert!(rt.state.files.error.is_some());
    assert!(!rt.state.files.opening);
}

#[test]
fn r2c2d_editor_find_selects_next_match_and_font_zoom_clamps() {
    let mut state = AppState::new(None, None);
    scenes::scene_files_preview(&mut state);
    {
        let editor = state.files.editor.as_mut().unwrap();
        editor.text.text = "alpha beta alpha".into();
        editor.find_query = rune::TextEdit::new("alpha");
        editor.text.set_caret(0);
    }
    update(&mut state, Action::WorkspaceEditorFindNext);
    assert_eq!(state.files.editor.as_ref().unwrap().text.range(), (0, 5));
    update(&mut state, Action::WorkspaceEditorFindNext);
    assert_eq!(state.files.editor.as_ref().unwrap().text.range(), (11, 16));
    update(&mut state, Action::WorkspaceEditorFindToggle);
    assert!(state.files.editor.as_ref().unwrap().find_open);
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("files-editor-find-input").is_some());
    assert!(rt.find("files-editor-find-next").is_some());
    assert!(rt.find("files-editor-find-close").is_some());

    assert!(update(&mut rt.state, Action::WorkspaceEditorFontIncrease).is_empty());
    assert_eq!(rt.state.files.editor.as_ref().unwrap().font_size, 13.0);
    assert!(update(&mut rt.state, Action::WorkspaceEditorFontDecrease).is_empty());
    assert_eq!(rt.state.files.editor.as_ref().unwrap().font_size, 12.0);
    rt.state.files.editor.as_mut().unwrap().font_size = 24.0;
    update(&mut rt.state, Action::WorkspaceEditorFontIncrease);
    assert_eq!(rt.state.files.editor.as_ref().unwrap().font_size, 24.0);
    rt.state.files.editor.as_mut().unwrap().font_size = 9.0;
    update(&mut rt.state, Action::WorkspaceEditorFontDecrease);
    assert_eq!(rt.state.files.editor.as_ref().unwrap().font_size, 9.0);
}

#[test]
fn r2c2d_cross_workspace_operation_form_selects_target_workspace() {
    let mut state = AppState::new(None, None);
    scenes::scene_files_preview(&mut state);
    let current = state.files.current.clone().unwrap();
    let other = WorkspaceMeta {
        id: "workspace-other".into(),
        path: "E:/workspaces/other".into(),
        root_path: "E:/workspaces/other".into(),
        name: "other".into(),
        created_at: 1,
        updated_at: 1,
        last_opened_at: 1,
    };
    update(
        &mut state,
        Action::WorkspaceListLoaded(vec![current, other]),
    );
    state.files.selected = Some("src/main.rs".into());
    state.files.open_op(FileOpKind::Duplicate).unwrap();
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("files-op-target").is_some());
    click(&mut rt, "files-op-target");
    assert!(rt.popup_menu().is_some());
    rt.resolve_popup(Some("workspace-other")).unwrap();
    rt.frame(0.0);
    let form = rt.state.files.op.as_ref().unwrap();
    assert_eq!(form.target_workspace_id.as_deref(), Some("workspace-other"));
    assert_eq!(
        rt.state.files.target_workspace_path().as_deref(),
        Some("E:/workspaces/other")
    );
}
