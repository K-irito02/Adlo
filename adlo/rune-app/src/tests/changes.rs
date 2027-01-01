use super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use crate::features::changes::ChangeState;
use crate::features::changes::ChangesMode;
use crate::features::changes::DiffLayout;
use crate::features::changes::GitAction;

#[test]
fn r3_changes_navigator_filters_modes_collapse_and_select_files() {
    let mut state = AppState::new(None, None);
    scenes::scene_changes(&mut state);
    assert_eq!(state.changes.counts().total, 7);
    assert_eq!(state.changes.visible_entries().len(), 6);
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "changes-panel",
        "changes-toolbar",
        "changes-nav-toggle",
        "changes-layout-inline",
        "changes-layout-side-by-side",
        "changes-preview-toggle",
        "changes-more",
        "changes-navigator",
        "changes-refresh",
        "changes-mode-tree",
        "changes-mode-list",
        "changes-mode-outline",
        "changes-git-visualization",
        "changes-filter-staged",
        "changes-filter-modified",
        "changes-filter-untracked",
        "changes-tree",
        "change-node-src",
        "change-node-src:main.rs",
        "change-node-notes:todo.md",
        "change-badge-Cargo.lock",
        "changes-no-selection",
    ] {
        assert!(rt.find(key).is_some(), "changes key missing: {key}");
    }

    click(&mut rt, "changes-structure-toggle");
    assert!(rt.state.changes.expanded.is_empty());
    assert!(rt.find("change-node-src:main.rs").is_none());
    click(&mut rt, "changes-structure-toggle");
    assert_eq!(rt.state.changes.expanded.len(), 2);
    assert!(rt.find("change-node-src:main.rs").is_some());

    click(&mut rt, "changes-mode-list");
    assert_eq!(rt.state.changes.mode, ChangesMode::List);
    assert!(rt.find("change-node-src").is_none());
    assert!(rt.find("change-node-src:main.rs").is_some());
    click(&mut rt, "change-node-src:main.rs");
    assert_eq!(rt.state.changes.selected.as_deref(), Some("src/main.rs"));
    assert!(rt.find("changes-detail-header").is_some());
    assert!(rt.find("changes-detail-path").is_some());
    assert!(rt.find("changes-preview-error").is_some());
    assert!(rt.find("changes-preview-retry").is_some());

    click(&mut rt, "changes-filter-staged");
    assert!(rt.state.changes.filters.contains(&ChangeState::Staged));
    assert_eq!(rt.state.changes.visible_entries().len(), 2);
    click(&mut rt, "changes-filter-staged");
    assert!(rt.state.changes.filters.is_empty());
    assert_eq!(rt.state.changes.visible_entries().len(), 6);

    click(&mut rt, "changes-nav-toggle");
    assert!(rt.state.changes.navigator_collapsed);
    assert!(rt.find("changes-navigator").is_none());
    assert!(rt.find("changes-toolbar").is_some());
    click(&mut rt, "changes-nav-toggle");
    assert!(rt.find("changes-navigator").is_some());
}

#[test]
fn r3_changes_non_repo_clean_error_loading_and_no_workspace_states_render() {
    let mut state = AppState::new(None, None);
    scenes::scene_changes(&mut state);
    let generation = state.changes.generation;
    let non_repo = r3_changes_snapshot(false);
    assert!(state.changes.apply_status(non_repo, generation));
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("changes-non-repo").is_some());
    assert!(rt.find("changes-non-repo-title").is_some());
    assert!(rt.find("changes-init-repo").is_some());
    assert!(!rt.state.changes.init_busy);
    click(&mut rt, "changes-init-repo");
    assert!(!rt.state.changes.init_busy);
    assert!(rt.state.changes.init_error.is_none());

    let generation = rt.state.changes.generation;
    let clean = r3_changes_snapshot(true);
    rt.update(|s, _| {
        assert!(s.changes.apply_status(clean, generation));
    });
    rt.frame(0.0);
    assert!(rt.find("changes-clean").is_some());
    assert!(rt.find("changes-empty").is_some());
    assert!(rt.find("changes-branch-text").is_some());

    rt.update(|s, _| {
        s.changes.snapshot = None;
        s.changes.loading = false;
        s.changes.error = Some("git status failed".into());
    });
    rt.frame(0.0);
    assert!(rt.find("changes-error").is_some());
    assert!(rt.find("changes-error-note").is_some());
    assert!(rt.find("changes-retry").is_some());

    rt.update(|s, _| {
        s.changes.error = None;
        s.changes.snapshot = None;
        s.changes.loading = true;
    });
    rt.frame(0.0);
    assert!(rt.find("changes-loading").is_some());
    assert!(rt.find("changes-primary-loading").is_some());

    rt.update(|s, _| {
        s.files.current = None;
        s.changes.loading = false;
        s.changes.snapshot = None;
        s.changes.error = None;
    });
    rt.frame(0.0);
    assert!(rt.find("changes-no-workspace").is_some());
    assert!(rt.find("changes-open-workspace").is_some());
    assert!(rt.find("changes-navigator-no-workspace").is_some());
}

#[test]
fn r3_changes_workspace_lifecycle_refresh_and_init_dispatch_real_effects() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    let workspace = r3_changes_workspace();
    state.files.current = Some(workspace.clone());
    let effects = update(&mut state, Action::WorkspaceLoaded(Some(workspace.clone())));
    assert!(matches!(
        effects.first(),
        Some(Effect::WorkspaceTree {
            relative_path: None
        })
    ));
    let generation = match effects.get(1) {
        Some(Effect::ChangesStatus {
            workspace_path,
            generation,
        }) => {
            assert_eq!(workspace_path, &workspace.root_path);
            *generation
        }
        other => panic!("missing changes status effect: {other:?}"),
    };
    assert!(state.changes.loading);

    let mut snapshot = r3_changes_snapshot(true);
    snapshot.staged = vec!["a.rs".into()];
    update(
        &mut state,
        Action::ChangesStatusLoaded {
            snapshot: snapshot.clone(),
            generation,
        },
    );
    assert_eq!(state.changes.snapshot, Some(snapshot.clone()));
    assert!(!state.changes.loading);

    let effects = update(&mut state, Action::ChangesRefresh);
    let new_generation = match effects.as_slice() {
        [Effect::ChangesStatus { generation, .. }] => *generation,
        other => panic!("missing refresh effect: {other:?}"),
    };
    assert_ne!(new_generation, generation);
    assert!(state.changes.refreshing);
    update(
        &mut state,
        Action::ChangesStatusLoaded {
            snapshot: r3_changes_snapshot(true),
            generation,
        },
    );
    assert_eq!(
        state.changes.snapshot.as_ref().unwrap().staged,
        ["a.rs"],
        "stale status must not replace the newer snapshot"
    );
    update(
        &mut state,
        Action::ChangesStatusFailed {
            message: "boom".into(),
            generation: new_generation,
        },
    );
    assert_eq!(state.changes.error.as_deref(), Some("boom"));
    assert!(!state.changes.refreshing);

    let generation = state.changes.generation;
    state.changes.error = None;
    assert!(
        state
            .changes
            .apply_status(r3_changes_snapshot(false), generation)
    );
    let effects = update(&mut state, Action::ChangesInitRepository);
    let init_generation = match effects.as_slice() {
        [
            Effect::ChangesInit {
                workspace_path,
                generation,
            },
        ] => {
            assert_eq!(workspace_path, &workspace.root_path);
            *generation
        }
        other => panic!("missing init effect: {other:?}"),
    };
    assert!(state.changes.init_busy);
    update(
        &mut state,
        Action::ChangesInitFailed {
            message: "init denied".into(),
            generation: init_generation,
        },
    );
    assert_eq!(state.changes.init_error.as_deref(), Some("init denied"));
    assert!(!state.changes.init_busy);
    assert!(!state.changes.snapshot.as_ref().unwrap().is_repo);

    let effects = update(&mut state, Action::ChangesInitRepository);
    let init_generation = match effects.as_slice() {
        [Effect::ChangesInit { generation, .. }] => *generation,
        other => panic!("missing retry init effect: {other:?}"),
    };
    let repo = r3_changes_snapshot(true);
    update(
        &mut state,
        Action::ChangesInitSucceeded {
            snapshot: repo.clone(),
            generation: init_generation,
        },
    );
    assert_eq!(state.changes.snapshot, Some(repo));
    assert!(!state.changes.init_busy);
    assert!(
        update(&mut state, Action::ChangesInitRepository).is_empty(),
        "init is only offered for a non-repository snapshot"
    );
}

#[test]
fn r3b_changes_renders_inline_side_by_side_diff_and_markdown_preview() {
    let mut rt = runtime(r3b_changes_state_with_preview(), 1280.0, 800.0);
    assert!(rt.state.changes.line_numbers);
    assert!(rt.state.changes.word_wrap);
    assert!(rt.find("changes-detail-header").is_some());
    assert!(rt.find("changes-detail-kind").is_some());
    assert!(rt.find("changes-diff-inline").is_some());
    assert!(rt.find("change-diff-line-0").is_some());
    assert!(rt.find("change-diff-old-0").is_some());
    assert!(rt.find("change-diff-new-0").is_some());
    assert!(rt.find("changes-preview-pending").is_none());

    click(&mut rt, "changes-layout-side-by-side");
    assert_eq!(rt.state.changes.diff_layout, DiffLayout::SideBySide);
    assert!(rt.find("changes-diff-side-header").is_some());
    assert!(rt.find("changes-diff-side-base").is_some());
    assert!(rt.find("changes-diff-side-working").is_some());
    assert!(rt.find("change-side-row-0").is_some());
    assert!(rt.find("change-side-left-0").is_some());
    assert!(rt.find("change-side-right-0").is_some());
    assert!(rt.find("changes-diff-inline").is_none());

    click(&mut rt, "changes-layout-inline");
    assert_eq!(rt.state.changes.diff_layout, DiffLayout::Inline);
    assert!(rt.find("changes-diff-inline").is_some());

    click(&mut rt, "changes-preview-toggle");
    assert!(rt.state.changes.preview_mode);
    assert!(rt.find("changes-preview-render").is_some());
    assert!(rt.find("files-preview-markdown").is_some());
    assert!(rt.find("changes-diff-inline").is_none());
    click(&mut rt, "changes-preview-toggle");
    assert!(!rt.state.changes.preview_mode);
    assert!(rt.find("changes-diff-inline").is_some());
}

#[test]
fn r3b_changes_more_menu_copies_paths_and_toggles_display_options() {
    let mut rt = runtime(r3b_changes_state_with_preview(), 1280.0, 800.0);
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    rt.frame(0.0);
    click(&mut rt, "changes-more");
    assert!(rt.popup_menu().is_some());
    rt.resolve_popup(Some("copy-relative")).unwrap();
    rt.frame(0.0);
    assert_eq!(board.content().unwrap().text(), "README.md");
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }
    click(&mut rt, "changes-more");
    rt.resolve_popup(Some("copy-full")).unwrap();
    rt.frame(0.0);
    let full = board.content().unwrap().text().to_string();
    assert!(
        full.ends_with("README.md") && (full.contains('\\') || full.contains('/')),
        "full path should include the workspace root: {full}"
    );
}

#[test]
fn r3b_changes_more_menu_toggles_line_numbers_and_word_wrap() {
    let mut rt = runtime(r3b_changes_state_with_preview(), 1280.0, 800.0);
    assert!(rt.find("change-diff-old-0").is_some());
    click(&mut rt, "changes-more");
    rt.resolve_popup(Some("line-numbers")).unwrap();
    rt.frame(0.0);
    assert!(!rt.state.changes.line_numbers);
    assert!(rt.find("change-diff-old-0").is_none());
    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.state.changes.word_wrap);
    click(&mut rt, "changes-more");
    rt.resolve_popup(Some("word-wrap")).unwrap();
    rt.frame(0.0);
    assert!(!rt.state.changes.word_wrap);

    rt.update(|s, _| {
        assert!(update(s, Action::ChangesLineNumbersToggle).is_empty());
        assert!(update(s, Action::ChangesWordWrapToggle).is_empty());
        assert!(update(s, Action::ChangesFontIncrease).is_empty());
    });
    rt.frame(0.0);
    assert!(rt.state.changes.line_numbers);
    assert!(rt.state.changes.word_wrap);
    assert_eq!(rt.state.changes.font_size, 13.0);
    for _ in 0..20 {
        update(&mut rt.state, Action::ChangesFontDecrease);
    }
    assert_eq!(rt.state.changes.font_size, 9.0);
    for _ in 0..20 {
        update(&mut rt.state, Action::ChangesFontIncrease);
    }
    assert_eq!(rt.state.changes.font_size, 24.0);
}

#[test]
fn r3b_changes_preview_effects_guard_stale_responses_and_refresh_after_status() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_changes(&mut state);
    let effects = update(&mut state, Action::ChangesNodeSelect("README.md".into()));
    let generation = match effects.as_slice() {
        [
            Effect::ChangesPreview {
                workspace_path,
                relative_path,
                generation,
            },
        ] => {
            assert_eq!(workspace_path, "E:/workspaces/adlo-demo");
            assert_eq!(relative_path, "README.md");
            *generation
        }
        other => panic!("missing preview effect: {other:?}"),
    };
    assert!(state.changes.preview_loading);
    assert!(state.changes.preview.is_none());
    assert_eq!(state.changes.selected.as_deref(), Some("README.md"));

    update(
        &mut state,
        Action::ChangesPreviewLoaded {
            preview: r3b_preview_fixture(),
            generation,
        },
    );
    assert!(state.changes.preview.is_some());
    assert!(!state.changes.preview_loading);

    let effects = update(&mut state, Action::ChangesRefresh);
    let status_generation = match effects.as_slice() {
        [Effect::ChangesStatus { generation, .. }] => *generation,
        other => panic!("missing status effect: {other:?}"),
    };
    let mut snapshot = state.changes.snapshot.clone().unwrap();
    snapshot.untracked.push("fresh.txt".into());
    let effects = update(
        &mut state,
        Action::ChangesStatusLoaded {
            snapshot,
            generation: status_generation,
        },
    );
    let preview_generation = match effects.as_slice() {
        [
            Effect::ChangesPreview {
                relative_path,
                generation,
                ..
            },
        ] => {
            assert_eq!(relative_path, "README.md");
            *generation
        }
        other => panic!("status refresh must refresh the selected preview: {other:?}"),
    };
    assert!(state.changes.preview_loading);
    assert!(state.changes.preview.is_some());
    update(
        &mut state,
        Action::ChangesPreviewFailed {
            message: "stale".into(),
            generation,
        },
    );
    assert!(state.changes.preview_error.is_none());
    update(
        &mut state,
        Action::ChangesPreviewFailed {
            message: "failed".into(),
            generation: preview_generation,
        },
    );
    assert_eq!(state.changes.preview_error.as_deref(), Some("failed"));
    assert!(state.changes.preview.is_none());
    assert!(!state.changes.preview_loading);
}

#[test]
fn r3c_changes_workspace_menu_opens_commit_and_discard_all_dialogs() {
    let mut state = AppState::new(None, None);
    scenes::scene_changes(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "changes-workspace-more");
    assert!(rt.popup_menu().is_some());
    rt.resolve_popup(Some("commit")).unwrap();
    rt.frame(0.0);
    assert!(rt.state.changes.commit_open);
    for key in [
        "changes-commit-dialog",
        "changes-commit-input",
        "changes-commit-stage-all",
        "changes-commit-submit",
        "changes-commit-cancel",
        "changes-commit-scrim",
    ] {
        assert!(rt.find(key).is_some(), "missing commit dialog key: {key}");
    }
    click(&mut rt, "changes-commit-cancel");
    assert!(!rt.state.changes.commit_open);
    assert!(rt.find("changes-commit-dialog").is_none());

    for _ in 0..5 {
        rt.frame(1.0 / 60.0);
    }
    click(&mut rt, "changes-workspace-more");
    assert!(rt.popup_menu().is_some());
    rt.resolve_popup(Some("discard-all")).unwrap();
    rt.frame(0.0);
    assert!(rt.state.changes.discard_all_confirm);
    for key in [
        "changes-discard-all-dialog",
        "changes-discard-all-message",
        "changes-discard-all-confirm",
        "changes-discard-all-cancel",
        "changes-discard-all-scrim",
    ] {
        assert!(rt.find(key).is_some(), "missing discard-all key: {key}");
    }
    click(&mut rt, "changes-discard-all-cancel");
    assert!(!rt.state.changes.discard_all_confirm);
    assert!(rt.find("changes-discard-all-dialog").is_none());
}

#[test]
fn r3c_changes_file_discard_dialog_and_commit_validation_render() {
    let mut state = AppState::new(None, None);
    scenes::scene_changes(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    rt.update(|s, _| {
        assert!(update(s, Action::ChangesDiscardFileRequest("README.md".into())).is_empty());
    });
    rt.frame(0.0);
    assert_eq!(
        rt.state.changes.discard_file_confirm.as_deref(),
        Some("README.md")
    );
    for key in [
        "changes-discard-file-dialog",
        "changes-discard-file-path",
        "changes-discard-file-message",
        "changes-discard-file-confirm",
        "changes-discard-file-cancel",
        "changes-discard-file-scrim",
    ] {
        assert!(rt.find(key).is_some(), "missing discard-file key: {key}");
    }
    click(&mut rt, "changes-discard-file-cancel");
    assert!(rt.state.changes.discard_file_confirm.is_none());
    assert!(rt.find("changes-discard-file-dialog").is_none());

    rt.update(|s, _| {
        assert!(update(s, Action::ChangesCommitDialogOpen).is_empty());
    });
    rt.frame(0.0);
    assert!(rt.state.changes.commit_open);
    rt.update(|s, _| s.changes.commit_message.text = "   ".into());
    rt.frame(0.0);
    click(&mut rt, "changes-commit-submit");
    rt.frame(0.0);
    assert!(rt.state.changes.commit_open);
    assert!(
        rt.state
            .changes
            .commit_error
            .as_deref()
            .is_some_and(|error| error.contains("提交信息"))
    );
    assert!(rt.find("changes-commit-error").is_some());

    rt.update(|s, _| s.changes.commit_message.text = "fix: adlo changes".into());
    rt.frame(0.0);
    click(&mut rt, "changes-commit-stage-all");
    assert!(rt.state.changes.commit_stage_all);
    click(&mut rt, "changes-commit-submit");
    rt.frame(0.0);
    assert!(rt.state.changes.commit_open);
    assert!(rt.state.changes.commit_error.is_some());
    assert!(!rt.state.changes.git_busy);
}

#[test]
fn r3c_changes_git_actions_emit_real_effects_guard_busy_and_refresh_preview() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_changes(&mut state);
    let original = state.changes.snapshot.clone().unwrap();

    let effects = update(&mut state, Action::ChangesStageFile("README.md".into()));
    let (operation, generation) = match effects.as_slice() {
        [
            Effect::ChangesGit {
                workspace_path,
                action,
                generation,
            },
        ] => {
            assert_eq!(workspace_path, "E:/workspaces/adlo-demo");
            assert!(matches!(
                action,
                GitAction::StageFile { relative_path } if relative_path == "README.md"
            ));
            (action.clone(), *generation)
        }
        other => panic!("missing stage effect: {other:?}"),
    };
    assert!(state.changes.git_busy);
    assert!(update(&mut state, Action::ChangesStageAll).is_empty());
    assert!(update(&mut state, Action::ChangesRefresh).is_empty());
    update(
        &mut state,
        Action::ChangesOperationFailed {
            message: "denied".into(),
            operation,
            generation,
        },
    );
    assert!(!state.changes.git_busy);
    assert_eq!(state.changes.action_error.as_deref(), Some("denied"));
    assert_eq!(state.changes.snapshot, Some(original.clone()));

    let effects = update(&mut state, Action::ChangesStageAll);
    let (operation, generation) = match effects.as_slice() {
        [
            Effect::ChangesGit {
                action, generation, ..
            },
        ] => {
            assert!(matches!(action, GitAction::StageAll));
            (action.clone(), *generation)
        }
        other => panic!("missing stage-all effect: {other:?}"),
    };
    let mut staged = original.clone();
    staged.staged = vec!["README.md".into()];
    staged.unstaged.clear();
    staged.untracked.clear();
    staged.conflicts.clear();
    assert!(
        update(
            &mut state,
            Action::ChangesOperationSucceeded {
                snapshot: staged.clone(),
                operation,
                generation,
            }
        )
        .is_empty()
    );
    assert!(!state.changes.git_busy);
    assert!(state.changes.action_error.is_none());
    assert_eq!(state.changes.snapshot, Some(staged.clone()));

    let effects = update(&mut state, Action::ChangesUnstageAll);
    let (operation, generation) = match effects.as_slice() {
        [
            Effect::ChangesGit {
                action, generation, ..
            },
        ] => {
            assert!(matches!(action, GitAction::UnstageAll));
            (action.clone(), *generation)
        }
        other => panic!("missing unstage-all effect: {other:?}"),
    };
    update(
        &mut state,
        Action::ChangesOperationFailed {
            message: "unstage failed".into(),
            operation,
            generation,
        },
    );
    assert_eq!(
        state.changes.action_error.as_deref(),
        Some("unstage failed")
    );

    assert!(update(&mut state, Action::ChangesCommitDialogOpen).is_empty());
    state.changes.commit_message.text = "  fix: adlo changes  ".into();
    let effects = update(&mut state, Action::ChangesCommitSubmit);
    let (operation, generation) = match effects.as_slice() {
        [
            Effect::ChangesGit {
                action, generation, ..
            },
        ] => {
            assert!(matches!(
                action,
                GitAction::Commit { message, stage_all }
                    if message == "fix: adlo changes" && !stage_all
            ));
            (action.clone(), *generation)
        }
        other => panic!("missing commit effect: {other:?}"),
    };
    let mut clean = staged.clone();
    clean.staged.clear();
    let follow = update(
        &mut state,
        Action::ChangesOperationSucceeded {
            snapshot: clean.clone(),
            operation,
            generation,
        },
    );
    assert!(follow.is_empty());
    assert!(!state.changes.commit_open);
    assert_eq!(state.changes.snapshot, Some(clean));

    let generation = state.changes.begin_status_request();
    assert!(state.changes.apply_status(original.clone(), generation));
    assert!(
        update(
            &mut state,
            Action::ChangesDiscardFileRequest("src/main.rs".into())
        )
        .is_empty()
    );
    let effects = update(&mut state, Action::ChangesDiscardFileConfirmed);
    let (operation, generation) = match effects.as_slice() {
        [
            Effect::ChangesGit {
                action, generation, ..
            },
        ] => {
            assert!(matches!(
                action,
                GitAction::DiscardFile { relative_path } if relative_path == "src/main.rs"
            ));
            (action.clone(), *generation)
        }
        other => panic!("missing discard-file effect: {other:?}"),
    };
    update(
        &mut state,
        Action::ChangesOperationFailed {
            message: "discard failed".into(),
            operation,
            generation,
        },
    );
    assert_eq!(
        state.changes.discard_file_confirm.as_deref(),
        Some("src/main.rs")
    );
    assert!(update(&mut state, Action::ChangesDiscardFileCancelled).is_empty());

    let generation = state.changes.begin_status_request();
    assert!(state.changes.apply_status(original.clone(), generation));
    assert!(update(&mut state, Action::ChangesDiscardAllRequest).is_empty());
    assert!(state.changes.discard_all_confirm);
    let effects = update(&mut state, Action::ChangesDiscardAllConfirmed);
    let (operation, generation) = match effects.as_slice() {
        [
            Effect::ChangesGit {
                action, generation, ..
            },
        ] => {
            assert!(matches!(action, GitAction::DiscardAll));
            (action.clone(), *generation)
        }
        other => panic!("missing discard-all effect: {other:?}"),
    };
    let mut empty = original;
    empty.staged.clear();
    empty.unstaged.clear();
    empty.untracked.clear();
    empty.conflicts.clear();
    assert!(
        update(
            &mut state,
            Action::ChangesOperationSucceeded {
                snapshot: empty.clone(),
                operation,
                generation,
            }
        )
        .is_empty()
    );
    assert!(!state.changes.discard_all_confirm);
    assert!(!state.changes.git_busy);
    assert_eq!(state.changes.snapshot, Some(empty));
}
