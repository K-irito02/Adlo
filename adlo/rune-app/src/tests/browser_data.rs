use super::support::*;
use crate::app::scenes;
use crate::app::state::{AppState, CenterTab, CenterTabKind, ToolId};
use crate::app::update::{Action, Effect, update};
use crate::features::browser::{
    BrowserNavMode, BrowserSearchScope, BrowserSearchSource, is_url_bookmarked,
};
use adlo_protocol::{
    BrowserAddBookmarkRequest, BrowserBookmarkEntry, BrowserBookmarkFolder,
    BrowserBookmarkIndexEntry, BrowserBookmarksSnapshot, BrowserHistoryEntry,
    BrowserHistoryResponse, BrowserSearchEngine, BrowserSearchEnginesSnapshot, BrowserState,
    BrowserTab, builtin_search_engines,
};

fn tab_fixture(id: &str, url: &str, title: &str) -> BrowserTab {
    BrowserTab {
        id: id.into(),
        engine_id: Some(1),
        url: url.into(),
        title: title.into(),
        loading: false,
        can_go_back: false,
        can_go_forward: false,
        width_pt: 800.0,
        height_pt: 600.0,
        scale: 1.0,
        favicon: None,
    }
}

fn engine_snapshot(default_id: &str) -> BrowserSearchEnginesSnapshot {
    let mut engines = builtin_search_engines();
    for engine in &mut engines {
        engine.is_default = engine.id == default_id;
    }
    BrowserSearchEnginesSnapshot {
        engines,
        default_engine_id: default_id.to_string(),
    }
}

fn library_state(
    tabs: Vec<BrowserTab>,
    active: Option<&str>,
    bookmarks: BrowserBookmarksSnapshot,
    history: BrowserHistoryResponse,
    engines: BrowserSearchEnginesSnapshot,
) -> AppState {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_shell(&mut state);
    state.shell.active_tool = ToolId::Browser;
    update(
        &mut state,
        Action::BrowserStateLoaded(BrowserState {
            connected: true,
            engine_version: Some("Chromium 158".into()),
            error: None,
            tabs,
            active_tab_id: active.map(str::to_string),
        }),
    );
    let generation = state.browser.next_library_generation();
    update(
        &mut state,
        Action::BrowserLibraryLoaded {
            bookmarks,
            history,
            search_engines: engines,
            generation,
        },
    );
    state
}

fn empty_history() -> BrowserHistoryResponse {
    BrowserHistoryResponse {
        entries: Vec::new(),
        total: 0,
        retention_days: 180,
        max_entries: 1000,
    }
}

fn bookmark_folder(
    id: &str,
    name: &str,
    entries: Vec<BrowserBookmarkEntry>,
) -> BrowserBookmarkFolder {
    BrowserBookmarkFolder {
        id: id.into(),
        name: name.into(),
        created_at: 1,
        is_user_created: true,
        parent_id: None,
        parent_type: None,
        entries,
    }
}

fn bookmark_entry(id: &str, url: &str, title: &str) -> BrowserBookmarkEntry {
    BrowserBookmarkEntry {
        id: id.into(),
        url: url.into(),
        title: title.into(),
        added_at: 1,
        last_modified_at: 1,
        icon_uri: None,
        source_tab_id: None,
    }
}

fn bookmarks_snapshot_with(entry: &BrowserBookmarkEntry) -> BrowserBookmarksSnapshot {
    BrowserBookmarksSnapshot {
        bookmarks: vec![BrowserBookmarkIndexEntry {
            url: entry.url.clone(),
            title: entry.title.clone(),
        }],
        folders: vec![bookmark_folder("folder-1", "Docs", vec![entry.clone()])],
        workspace_bookmarks: Default::default(),
    }
}

#[test]
fn r5d_library_load_generation_and_error_states_are_guarded() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_shell(&mut state);
    let effects = update(&mut state, Action::BrowserFetchLibrary { silent: false });
    assert!(state.browser.library_loading);
    let generation = match effects.as_slice() {
        [Effect::BrowserFetchLibrary { generation }] => *generation,
        other => panic!("unexpected library fetch effects: {other:?}"),
    };
    // A second fetch while loading is suppressed.
    assert!(update(&mut state, Action::BrowserFetchLibrary { silent: true }).is_empty());
    // Stale generation responses are ignored.
    update(
        &mut state,
        Action::BrowserLibraryFailed {
            message: "stale".into(),
            generation: generation + 10,
        },
    );
    assert!(state.browser.library_loading);
    assert!(state.browser.library_error.is_none());
    update(
        &mut state,
        Action::BrowserLibraryLoaded {
            bookmarks: BrowserBookmarksSnapshot::default(),
            history: empty_history(),
            search_engines: engine_snapshot("google"),
            generation,
        },
    );
    assert!(state.browser.library_loaded);
    assert!(!state.browser.library_loading);
    assert_eq!(state.browser.search_engines.len(), 7);
    assert_eq!(state.browser.default_search_engine_id, "google");

    // Matching failure surfaces the error without clearing existing data.
    let effects = update(&mut state, Action::BrowserFetchLibrary { silent: false });
    let generation = match effects.as_slice() {
        [Effect::BrowserFetchLibrary { generation }] => *generation,
        other => panic!("unexpected library fetch effects: {other:?}"),
    };
    update(
        &mut state,
        Action::BrowserLibraryFailed {
            message: "internal: disk full".into(),
            generation,
        },
    );
    assert_eq!(
        state.browser.library_error.as_deref(),
        Some("internal: disk full")
    );
    assert_eq!(state.browser.search_engines.len(), 7);

    // Offline mode reports a real error and does not emit a fetch effect.
    let mut offline = AppState::new(None, None);
    scenes::scene_shell(&mut offline);
    let effects = update(&mut offline, Action::BrowserFetchLibrary { silent: false });
    assert!(effects.is_empty());
    assert!(offline.browser.library_loaded);
    assert!(offline.browser.library_error.is_some());
}

#[test]
fn r5d_search_engine_selection_and_address_routing() {
    let mut state = library_state(
        vec![tab_fixture(
            "browser-1",
            "https://www.google.com/search?q=rust%20lang",
            "rust lang - Google Search",
        )],
        Some("browser-1"),
        BrowserBookmarksSnapshot::default(),
        empty_history(),
        engine_snapshot("google"),
    );
    let effects = update(&mut state, Action::BrowserSelectSearchEngine("bing".into()));
    assert_eq!(state.browser.default_search_engine_id, "bing");
    assert!(
        state
            .browser
            .search_engines
            .iter()
            .find(|engine| engine.id == "bing")
            .unwrap()
            .is_default
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::BrowserSearchEngineSelect(id) if id == "bing"))
    );
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::BrowserNavigate { tab_id, url }
                if tab_id == "browser-1"
                    && url == "https://www.bing.com/search?q=rust%20lang"
        )),
        "selecting an engine must resubmit the active search query: {effects:?}"
    );

    // Non-search pages do not reload when switching engines.
    let mut plain = library_state(
        vec![tab_fixture(
            "browser-1",
            "https://example.test/page",
            "Example",
        )],
        Some("browser-1"),
        BrowserBookmarksSnapshot::default(),
        empty_history(),
        engine_snapshot("google"),
    );
    let effects = update(
        &mut plain,
        Action::BrowserSelectSearchEngine("duckduckgo".into()),
    );
    assert_eq!(plain.browser.default_search_engine_id, "duckduckgo");
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::BrowserNavigate { .. }))
    );

    // Address submission routes search queries through the selected engine
    // and normalizes plain hostnames.
    let effects = update(
        &mut plain,
        Action::BrowserNavigate {
            tab_id: Some("browser-1".into()),
            url: "rust lang".into(),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserNavigate { url, .. }]
            if url == "https://duckduckgo.com/?q=rust%20lang"
    ));
    let effects = update(
        &mut plain,
        Action::BrowserNavigate {
            tab_id: Some("browser-1".into()),
            url: "example.com/path".into(),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserNavigate { url, .. }] if url == "https://example.com/path"
    ));
    let effects = update(
        &mut plain,
        Action::BrowserNavigate {
            tab_id: Some("browser-1".into()),
            url: "https://already.test/x".into(),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserNavigate { url, .. }] if url == "https://already.test/x"
    ));

    // Selecting an invalid engine id is a no-op.
    assert!(
        update(
            &mut plain,
            Action::BrowserSelectSearchEngine("missing".into())
        )
        .is_empty()
    );
}

#[test]
fn r5d_custom_search_engine_form_validates_and_saves() {
    let mut state = library_state(
        vec![tab_fixture("browser-1", "https://example.test/", "Example")],
        Some("browser-1"),
        BrowserBookmarksSnapshot::default(),
        empty_history(),
        engine_snapshot("google"),
    );
    update(&mut state, Action::BrowserSearchEngineMenuToggle);
    assert!(state.browser.search_engine_menu_open);
    update(&mut state, Action::BrowserSearchEngineAddStart);
    let form = state.browser.search_engine_form.as_mut().unwrap();
    form.name = rune::TextEdit::new("My Engine");
    form.url_template = rune::TextEdit::new("https://search.test/?q=no-placeholder");
    assert!(update(&mut state, Action::BrowserSearchEngineFormSave).is_empty());
    let form = state.browser.search_engine_form.as_ref().unwrap();
    assert!(form.error.is_some());
    state
        .browser
        .search_engine_form
        .as_mut()
        .unwrap()
        .url_template = rune::TextEdit::new("https://search.test/?q=%s");
    let effects = update(&mut state, Action::BrowserSearchEngineFormSave);
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserSearchEngineSave { id: None, name, url_template }]
            if name == "My Engine" && url_template == "https://search.test/?q=%s"
    ));
    assert!(state.browser.search_engine_form.is_none());
    let mut snapshot = engine_snapshot("google");
    snapshot.engines.push(BrowserSearchEngine {
        id: "custom-1".into(),
        name: "My Engine".into(),
        url_template: "https://search.test/?q=%s".into(),
        is_built_in: false,
        is_default: false,
        favicon_url: None,
    });
    update(&mut state, Action::BrowserSearchEnginesUpdated(snapshot));

    // Edit prefill and delete.
    update(
        &mut state,
        Action::BrowserSearchEngineEditStart("custom-1".into()),
    );
    let form = state.browser.search_engine_form.as_ref().unwrap();
    assert_eq!(form.editing_id.as_deref(), Some("custom-1"));
    assert_eq!(form.name.text, "My Engine");
    update(&mut state, Action::BrowserSearchEngineFormCancel);
    assert!(state.browser.search_engine_form.is_none());
    let effects = update(
        &mut state,
        Action::BrowserSearchEngineDelete("custom-1".into()),
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserSearchEngineDelete(id)] if id == "custom-1"
    ));
    update(&mut state, Action::BrowserSearchEngineMenuClose);
    assert!(!state.browser.search_engine_menu_open);
}

#[test]
fn r5d_bookmark_dialog_folder_actions_and_delete_all_confirmation() {
    let mut state = library_state(
        vec![tab_fixture(
            "browser-1",
            "https://example.test/page",
            "Example Page",
        )],
        Some("browser-1"),
        BrowserBookmarksSnapshot::default(),
        empty_history(),
        engine_snapshot("google"),
    );
    update(&mut state, Action::BrowserBookmarkDialogOpen);
    let dialog = state.browser.bookmark_dialog.as_ref().expect("dialog open");
    assert_eq!(dialog.url, "https://example.test/page");
    assert_eq!(dialog.title_input.text, "Example Page");
    update(&mut state, Action::BrowserBookmarkDialogClose);
    assert!(state.browser.bookmark_dialog.is_none());

    update(&mut state, Action::BrowserBookmarkDialogOpen);
    state.browser.bookmark_dialog.as_mut().unwrap().title_input =
        rune::TextEdit::new("Custom Title");
    let effects = update(
        &mut state,
        Action::BrowserBookmarkDialogSubmit { open_after: false },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserBookmarksAdd(BrowserAddBookmarkRequest {
            url,
            title,
            folder_id: None,
            workspace_id: None,
            new_folder_name: None,
            source_tab_id: Some(tab),
            ..
        })] if url == "https://example.test/page"
            && title == "Custom Title"
            && tab == "browser-1"
    ));
    assert!(state.browser.bookmark_dialog.is_none());
    assert!(state.browser.bookmark_open_after.is_none());

    // Apply the server snapshot and verify bookmarked state.
    let entry = bookmark_entry("bookmark-1", "https://example.test/page", "Custom Title");
    update(
        &mut state,
        Action::BrowserBookmarksUpdated(bookmarks_snapshot_with(&entry)),
    );
    assert!(is_url_bookmarked(
        &state.browser.bookmarks,
        "https://www.example.test/page/"
    ));
    assert!(
        state
            .browser
            .is_current_url_bookmarked("https://example.test/page")
    );

    // Save-and-open with an inline new folder; after the server snapshot the
    // pending URL is opened in a new tab.
    update(&mut state, Action::BrowserBookmarkDialogOpen);
    update(&mut state, Action::BrowserBookmarkDialogNewFolderToggle);
    state
        .browser
        .bookmark_dialog
        .as_mut()
        .unwrap()
        .new_folder_name = rune::TextEdit::new("Read Later");
    let effects = update(
        &mut state,
        Action::BrowserBookmarkDialogSubmit { open_after: true },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserBookmarksAdd(BrowserAddBookmarkRequest {
            new_folder_name: Some(name),
            folder_id: None,
            ..
        })] if name == "Read Later"
    ));
    assert_eq!(
        state.browser.bookmark_open_after.as_deref(),
        Some("https://example.test/page")
    );
    let effects = update(
        &mut state,
        Action::BrowserBookmarksUpdated(bookmarks_snapshot_with(&entry)),
    );
    assert!(state.browser.bookmark_open_after.is_none());
    assert!(matches!(
        effects.iter().find(|effect| matches!(effect, Effect::BrowserCreateTab { .. })),
        Some(Effect::BrowserCreateTab { request, center_tab_id: None })
            if request.url.as_deref() == Some("https://example.test/page")
    ));

    // Empty new folder name keeps the dialog open with an error.
    update(&mut state, Action::BrowserBookmarkDialogOpen);
    update(&mut state, Action::BrowserBookmarkDialogNewFolderToggle);
    let effects = update(
        &mut state,
        Action::BrowserBookmarkDialogSubmit { open_after: false },
    );
    assert!(effects.is_empty());
    assert!(state.browser.bookmark_dialog.is_some());
    assert!(state.browser.library_error.is_some());
    update(&mut state, Action::BrowserBookmarkDialogClose);

    // Folder create/rename/delete reducer actions.
    update(
        &mut state,
        Action::BrowserNewFolderStart { parent_id: None },
    );
    state.browser.folder_create.as_mut().unwrap().name = rune::TextEdit::new("Projects");
    let effects = update(&mut state, Action::BrowserNewFolderSubmit);
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserFolderCreate { name, parent_id: None, parent_type: None }]
            if name == "Projects"
    ));
    let mut snapshot = BrowserBookmarksSnapshot::default();
    snapshot
        .folders
        .push(bookmark_folder("folder-1", "Projects", vec![]));
    update(&mut state, Action::BrowserBookmarksUpdated(snapshot));
    update(
        &mut state,
        Action::BrowserFolderRenameStart("folder-1".into()),
    );
    assert_eq!(
        state.browser.folder_rename.as_ref().unwrap().name.text,
        "Projects"
    );
    state.browser.folder_rename.as_mut().unwrap().name = rune::TextEdit::new("Renamed");
    let effects = update(&mut state, Action::BrowserFolderRenameSubmit);
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserFolderUpdate { id, name }] if id == "folder-1" && name == "Renamed"
    ));
    let effects = update(&mut state, Action::BrowserFolderDelete("folder-1".into()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserFolderDelete(id)] if id == "folder-1"
    ));

    // Bookmark mutation effects and delete-all confirmation.
    assert!(matches!(
        update(
            &mut state,
            Action::BrowserBookmarkToggle {
                url: "https://example.test/page".into(),
                title: "Custom Title".into(),
            }
        )
        .as_slice(),
        [Effect::BrowserBookmarkToggle { .. }]
    ));
    assert!(matches!(
        update(
            &mut state,
            Action::BrowserBookmarkRemoveUrl("https://example.test/page".into())
        )
        .as_slice(),
        [Effect::BrowserBookmarkRemoveUrl(_)]
    ));
    assert!(matches!(
        update(
            &mut state,
            Action::BrowserBookmarkUpdate {
                id: "bookmark-1".into(),
                url: "https://example.test/new".into(),
                title: "Updated".into(),
            }
        )
        .as_slice(),
        [Effect::BrowserBookmarkUpdate { .. }]
    ));
    assert!(matches!(
        update(
            &mut state,
            Action::BrowserBookmarkRemove {
                id: "bookmark-1".into(),
                url: "https://example.test/page".into(),
            }
        )
        .as_slice(),
        [Effect::BrowserBookmarkRemove { .. }]
    ));
    update(&mut state, Action::BrowserDeleteAllBookmarksRequest);
    assert!(state.browser.delete_all_confirm);
    update(&mut state, Action::BrowserDeleteAllBookmarksCancel);
    assert!(!state.browser.delete_all_confirm);
    update(&mut state, Action::BrowserDeleteAllBookmarksRequest);
    let effects = update(&mut state, Action::BrowserDeleteAllBookmarksConfirm);
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserBookmarksDeleteAll]
    ));
    assert!(!state.browser.delete_all_confirm);
}

#[test]
fn r5d_history_records_tab_url_title_changes_and_delete_actions() {
    let mut state = library_state(
        vec![tab_fixture("browser-1", "https://one.test/", "One")],
        Some("browser-1"),
        BrowserBookmarksSnapshot::default(),
        empty_history(),
        engine_snapshot("google"),
    );
    // Unchanged tab metadata emits no history write.
    let effects = update(
        &mut state,
        Action::BrowserTabUpdated(tab_fixture("browser-1", "https://one.test/", "One")),
    );
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::BrowserHistoryRecord { .. }))
    );
    // URL change records the navigation.
    let effects = update(
        &mut state,
        Action::BrowserTabUpdated(tab_fixture(
            "browser-1",
            "https://two.test/page?token=secret",
            "https://two.test/page?token=secret",
        )),
    );
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::BrowserHistoryRecord { url, .. } if url == "https://two.test/page?token=secret"
    )));
    // Real title arriving after a placeholder title records a title update.
    let effects = update(
        &mut state,
        Action::BrowserTabUpdated(tab_fixture(
            "browser-1",
            "https://two.test/page?token=secret",
            "Two Page",
        )),
    );
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::BrowserHistoryRecord { title, .. } if title == "Two Page"
    )));
    // Placeholder title changes are ignored.
    let effects = update(
        &mut state,
        Action::BrowserTabUpdated(tab_fixture(
            "browser-1",
            "https://two.test/page?token=secret",
            "https://two.test/page?token=secret",
        )),
    );
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::BrowserHistoryRecord { .. }))
    );
    // Blank/newtab URLs never enter history.
    let effects = update(
        &mut state,
        Action::BrowserTabUpdated(tab_fixture("browser-1", "about:blank", "")),
    );
    assert!(
        effects
            .iter()
            .all(|effect| !matches!(effect, Effect::BrowserHistoryRecord { .. }))
    );
    // Tab creation with a real URL records it.
    let effects = update(
        &mut state,
        Action::BrowserTabCreated {
            tab: tab_fixture("browser-2", "https://three.test/", "Three"),
            center_tab_id: None,
        },
    );
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::BrowserHistoryRecord { url, title }
            if url == "https://three.test/" && title == "Three"
    )));

    // History response application and delete actions.
    let history = BrowserHistoryResponse {
        entries: vec![
            BrowserHistoryEntry {
                id: "history-1".into(),
                url: "https://three.test/".into(),
                title: "Three".into(),
                visited_at: 1_700_000_000_000,
            },
            BrowserHistoryEntry {
                id: "history-2".into(),
                url: "https://two.test/page".into(),
                title: "Two Page".into(),
                visited_at: 1_699_000_000_000,
            },
        ],
        total: 2,
        retention_days: 180,
        max_entries: 1000,
    };
    update(&mut state, Action::BrowserHistoryUpdated(history));
    assert_eq!(state.browser.history.len(), 2);
    assert_eq!(
        adlo_protocol::history_day_key(state.browser.history[0].visited_at),
        "2023-11-14"
    );
    let effects = update(&mut state, Action::BrowserHistoryDelete("history-1".into()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserHistoryDelete(id)] if id == "history-1"
    ));
    let effects = update(
        &mut state,
        Action::BrowserHistoryDeleteLevel {
            level: "day".into(),
            key: "2023-11-14".into(),
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserHistoryDeleteLevel { level, key }]
            if level == "day" && key == "2023-11-14"
    ));
    let effects = update(&mut state, Action::BrowserHistoryClear);
    assert!(matches!(effects.as_slice(), [Effect::BrowserHistoryClear]));
}

#[test]
fn r5d_navigator_search_orders_sources_and_filters_scopes() {
    let open_tab = tab_fixture(
        "browser-1",
        "https://rust.test/book?ref=open",
        "Rust Book Open",
    );
    let bookmarks = BrowserBookmarksSnapshot {
        bookmarks: vec![
            BrowserBookmarkIndexEntry {
                url: "https://rust.test/book?ref=open".into(),
                title: "Rust Book Saved Duplicate".into(),
            },
            BrowserBookmarkIndexEntry {
                url: "https://rust.test/guide".into(),
                title: "Rust Guide".into(),
            },
        ],
        folders: vec![bookmark_folder(
            "folder-1",
            "Rust",
            vec![bookmark_entry(
                "bookmark-1",
                "https://rust.test/guide",
                "Rust Guide",
            )],
        )],
        workspace_bookmarks: Default::default(),
    };
    let history = BrowserHistoryResponse {
        entries: vec![
            BrowserHistoryEntry {
                id: "history-1".into(),
                url: "https://rust.test/guide".into(),
                title: "Rust Guide History Duplicate".into(),
                visited_at: 1_700_000_000_000,
            },
            BrowserHistoryEntry {
                id: "history-2".into(),
                url: "https://rust.test/history-only".into(),
                title: "Rust History Only".into(),
                visited_at: 1_699_000_000_000,
            },
        ],
        total: 2,
        retention_days: 180,
        max_entries: 1000,
    };
    let mut state = library_state(
        vec![open_tab],
        Some("browser-1"),
        bookmarks,
        history,
        engine_snapshot("google"),
    );
    // Empty query returns no results.
    assert!(state.browser.search_results().is_empty());
    state.browser.nav_query = rune::TextEdit::new("rust");
    let results = state.browser.search_results();
    assert_eq!(results.len(), 3);
    assert_eq!(results[0].source, BrowserSearchSource::OpenTab);
    assert_eq!(results[0].url, "https://rust.test/book?ref=open");
    assert_eq!(results[0].tab_id.as_deref(), Some("browser-1"));
    assert_eq!(results[1].source, BrowserSearchSource::Bookmark);
    assert_eq!(results[1].url, "https://rust.test/guide");
    assert_eq!(results[2].source, BrowserSearchSource::History);
    assert_eq!(results[2].url, "https://rust.test/history-only");
    assert_eq!(results[2].history_id.as_deref(), Some("history-2"));
    assert_eq!(results[0].source.label_key(), "browser.source.open");
    assert_eq!(results[1].source.label_key(), "browser.source.bookmark");
    assert_eq!(results[2].source.label_key(), "browser.source.history");

    // Scope filters.
    update(
        &mut state,
        Action::BrowserNavScopeSelected(BrowserSearchScope::Bookmarks),
    );
    let bookmarks_only = state.browser.search_results();
    assert_eq!(bookmarks_only.len(), 2);
    assert!(
        bookmarks_only
            .iter()
            .all(|result| result.source == BrowserSearchSource::Bookmark)
    );
    update(
        &mut state,
        Action::BrowserNavScopeSelected(BrowserSearchScope::History),
    );
    let history_only = state.browser.search_results();
    assert_eq!(history_only.len(), 2);
    assert!(
        history_only
            .iter()
            .all(|result| result.source == BrowserSearchSource::History)
    );
    update(
        &mut state,
        Action::BrowserNavScopeSelected(BrowserSearchScope::All),
    );
    // URL query matches too, case-insensitively.
    state.browser.nav_query = rune::TextEdit::new("HISTORY-ONLY");
    let results = state.browser.search_results();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].source, BrowserSearchSource::History);

    // Navigator mode/toggle persistence and folder expansion states.
    let effects = update(&mut state, Action::BrowserNavigatorToggle);
    assert!(state.shell.browser_navigator_collapsed);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    let effects = update(
        &mut state,
        Action::BrowserNavigatorModeSelected(BrowserNavMode::Bookmarks),
    );
    assert_eq!(
        state.shell.browser_navigator_mode,
        BrowserNavMode::Bookmarks
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    update(
        &mut state,
        Action::BrowserNavFolderToggle("folder-1".into()),
    );
    assert_eq!(state.browser.nav_expanded.get("folder-1"), Some(&false));
    update(&mut state, Action::BrowserNavExpandAll);
    assert_eq!(state.browser.nav_expanded.get("folder-1"), Some(&true));
    update(&mut state, Action::BrowserNavCollapseAll);
    assert_eq!(state.browser.nav_expanded.get("folder-1"), Some(&false));
    update(
        &mut state,
        Action::BrowserNavFolderSelect(Some("folder-1".into())),
    );
    assert_eq!(
        state.shell.browser_selected_folder_id.as_deref(),
        Some("folder-1")
    );
}

#[test]
fn r5f_dsh_auth_url_resolves_through_dsh_open_before_navigation() {
    let mut state = library_state(
        vec![tab_fixture("browser-1", "https://one.test/", "One")],
        Some("browser-1"),
        BrowserBookmarksSnapshot::default(),
        empty_history(),
        engine_snapshot("google"),
    );
    let effects = update(
        &mut state,
        Action::BrowserOpenUrl {
            url: "http://127.0.0.1:3080/".into(),
            mode: crate::features::browser::BrowserOpenMode::Current,
        },
    );
    assert!(
        matches!(
            effects.as_slice(),
            [Effect::DshResolveAuthUrl { url, mode: crate::features::browser::BrowserOpenMode::Current, .. }] if url == "http://127.0.0.1:3080/"
        ),
        "DSH loopback URLs resolve through /dsh/open first: {effects:?}"
    );
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::BrowserNavigate { .. }))
    );

    let effects = update(
        &mut state,
        Action::BrowserAuthUrlResolved(
            "http://127.0.0.1:3080/?token=abc".into(),
            crate::features::browser::BrowserOpenMode::Current,
            Some("browser-1".into()),
        ),
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserNavigate { tab_id, url }]
            if tab_id == "browser-1" && url == "http://127.0.0.1:3080/?token=abc"
    ));

    let _ = update(
        &mut state,
        Action::BrowserAuthUrlFailed("DSH port 3080 is occupied".into()),
    );
    assert!(
        state
            .browser
            .error
            .as_deref()
            .is_some_and(|message| message.contains("occupied"))
    );
}

#[test]
fn r5d_open_url_center_and_bulk_close_actions() {
    let mut state = library_state(
        vec![
            tab_fixture("browser-1", "https://one.test/", "One"),
            tab_fixture("browser-2", "https://two.test/", "Two"),
        ],
        Some("browser-1"),
        BrowserBookmarksSnapshot::default(),
        empty_history(),
        engine_snapshot("google"),
    );
    // Current opens in the focused tab.
    let effects = update(
        &mut state,
        Action::BrowserOpenUrl {
            url: "https://target.test/".into(),
            mode: crate::features::browser::BrowserOpenMode::Current,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserNavigate { tab_id, url }]
            if tab_id == "browser-1" && url == "https://target.test/"
    ));
    // New tab creates a real browser tab with the URL.
    let effects = update(
        &mut state,
        Action::BrowserOpenUrl {
            url: "https://new.test/".into(),
            mode: crate::features::browser::BrowserOpenMode::NewTab,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserCreateTab { request, center_tab_id: None }]
            if request.url.as_deref() == Some("https://new.test/")
    ));
    // Center opens a new center browser tab when none is active.
    let effects = update(
        &mut state,
        Action::BrowserOpenUrl {
            url: "https://center.test/".into(),
            mode: crate::features::browser::BrowserOpenMode::Center,
        },
    );
    assert!(
        state
            .shell
            .center_tabs
            .iter()
            .any(|tab| tab.kind == CenterTabKind::Browser)
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );
    assert!(matches!(
        effects.iter().find(|effect| matches!(effect, Effect::BrowserCreateTab { .. })),
        Some(Effect::BrowserCreateTab { request, center_tab_id: Some(_) })
            if request.url.as_deref() == Some("https://center.test/")
    ));
    // With an active bound center browser tab, Center navigates its tab.
    state.shell.center_tabs = vec![CenterTab {
        id: "center-1".into(),
        kind: CenterTabKind::Browser,
        ref_id: Some("browser-2".into()),
    }];
    state.shell.center_active_tab_id = Some("center-1".into());
    let effects = update(
        &mut state,
        Action::BrowserOpenUrl {
            url: "https://center2.test/".into(),
            mode: crate::features::browser::BrowserOpenMode::Center,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::BrowserNavigate { tab_id, url }]
            if tab_id == "browser-2" && url == "https://center2.test/"
    ));

    // Close others keeps the requested tab and closes the rest.
    let effects = update(
        &mut state,
        Action::BrowserCloseOthers {
            keep_tab_id: Some("browser-1".into()),
        },
    );
    assert!(state.browser.tab("browser-1").is_some());
    assert!(state.browser.tab("browser-2").is_none());
    assert!(
        effects.iter().any(
            |effect| matches!(effect, Effect::BrowserClose { tab_id } if tab_id == "browser-2")
        )
    );
    assert!(
        effects.iter().all(
            |effect| !matches!(effect, Effect::BrowserClose { tab_id } if tab_id == "browser-1")
        )
    );
    // Close all emits close for every remaining tab.
    let effects = update(&mut state, Action::BrowserCloseAll);
    assert!(state.browser.tabs.is_empty());
    assert!(
        effects.iter().any(
            |effect| matches!(effect, Effect::BrowserClose { tab_id } if tab_id == "browser-1")
        )
    );
}

#[test]
fn r5d_navigator_renders_modes_badges_dialogs_and_engine_menu() {
    let entry = bookmark_entry("bookmark-1", "https://rust.test/guide", "Rust Guide");
    let bookmarks = bookmarks_snapshot_with(&entry);
    let history = BrowserHistoryResponse {
        entries: vec![BrowserHistoryEntry {
            id: "history-1".into(),
            url: "https://rust.test/history".into(),
            title: "Rust History".into(),
            visited_at: 1_700_000_000_000,
        }],
        total: 1,
        retention_days: 180,
        max_entries: 1000,
    };
    let mut state = library_state(
        vec![tab_fixture("browser-1", "https://rust.test/", "Rust Home")],
        Some("browser-1"),
        bookmarks,
        history,
        engine_snapshot("google"),
    );
    state.browser.nav_query = rune::TextEdit::new("rust");
    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "browser-navigator",
        "browser-panel",
        "browser-toolbar",
        "browser-nav-toggle",
        "browser-nav-mode-tabs",
        "browser-nav-mode-bookmarks",
        "browser-nav-mode-history",
        "browser-nav-mode-search",
        "browser-tab-nav-0",
        "browser-tab-nav-close-0",
        "browser-engine-button",
        "browser-bookmark-star",
        "browser-bookmark-to-folder",
    ] {
        assert!(rt.find(key).is_some(), "missing browser data key {key}");
    }
    // Tabs mode actions and close others/all.
    for key in [
        "browser-nav-close-others",
        "browser-nav-close-all",
        "browser-tab-nav-bookmark-0",
    ] {
        assert!(rt.find(key).is_some(), "missing tabs mode key {key}");
    }

    // Bookmarks mode shows folders, bookmarks and toolbar actions.
    click(&mut rt, "browser-nav-mode-bookmarks");
    assert_eq!(
        rt.state.shell.browser_navigator_mode,
        BrowserNavMode::Bookmarks
    );
    for key in [
        "browser-nav-new-folder",
        "browser-nav-delete-all",
        "browser-folder-folder-1",
        "browser-folder-toggle-folder-1",
        "browser-folder-rename-folder-1",
        "browser-folder-delete-folder-1",
        "browser-bookmark-bookmark-1",
        "browser-bookmark-newtab-bookmark-1",
        "browser-bookmark-center-bookmark-1",
        "browser-bookmark-remove-bookmark-1",
        "browser-bookmark-toggle-bookmark-1",
    ] {
        assert!(rt.find(key).is_some(), "missing bookmarks mode key {key}");
    }
    // Collapsing the folder hides its entries, expanding restores them.
    click(&mut rt, "browser-folder-toggle-folder-1");
    assert_eq!(rt.state.browser.nav_expanded.get("folder-1"), Some(&false));
    assert!(rt.find("browser-bookmark-bookmark-1").is_none());
    click(&mut rt, "browser-folder-toggle-folder-1");
    assert!(rt.find("browser-bookmark-bookmark-1").is_some());

    // New folder inline form and folder rename inline form.
    click(&mut rt, "browser-nav-new-folder");
    assert!(rt.find("browser-new-folder-input").is_some());
    click(&mut rt, "browser-new-folder-cancel");
    assert!(rt.find("browser-new-folder-input").is_none());
    rt.update(|state, _| {
        let _ = update(state, Action::BrowserFolderRenameStart("folder-1".into()));
    });
    rt.frame(0.0);
    assert!(rt.find("browser-folder-rename-input").is_some());
    click(&mut rt, "browser-folder-rename-cancel");
    assert!(rt.find("browser-folder-rename-input").is_none());

    // History mode groups by day with delete controls.
    click(&mut rt, "browser-nav-mode-history");
    assert_eq!(
        rt.state.shell.browser_navigator_mode,
        BrowserNavMode::History
    );
    for key in [
        "browser-nav-clear-history",
        "browser-history-day-2023-11-14",
        "browser-history-delete-day-2023-11-14",
        "browser-history-history-1",
        "browser-history-newtab-history-1",
        "browser-history-center-history-1",
        "browser-history-delete-history-1",
    ] {
        assert!(rt.find(key).is_some(), "missing history mode key {key}");
    }

    // Search mode merges sources with badges.
    click(&mut rt, "browser-nav-mode-search");
    assert_eq!(
        rt.state.shell.browser_navigator_mode,
        BrowserNavMode::Search
    );
    for key in [
        "browser-nav-scope-all",
        "browser-nav-scope-bookmarks",
        "browser-nav-scope-history",
        "browser-nav-search",
        "browser-search-result-0",
        "browser-search-result-badge-0",
        "browser-search-result-new-0",
        "browser-search-result-center-0",
    ] {
        assert!(rt.find(key).is_some(), "missing search mode key {key}");
    }
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "browser-search-result-badge-0").label(),
        Some(crate::i18n::t(rt.state.language, "browser.source.open"))
    );
    // Empty query hint and no-results state.
    rt.update(|state, _| {
        state.browser.nav_query = rune::TextEdit::new("");
    });
    rt.frame(0.0);
    assert!(rt.find("browser-nav-search-hint").is_some());
    rt.update(|state, _| {
        state.browser.nav_query = rune::TextEdit::new("definitely-no-match");
    });
    rt.frame(0.0);
    assert!(rt.find("browser-nav-search-empty").is_some());

    // Search engine popover and custom engine form.
    click(&mut rt, "browser-engine-button");
    assert!(rt.find("browser-engine-menu").is_some());
    for key in [
        "browser-engine-google",
        "browser-engine-bing",
        "browser-engine-duckduckgo",
        "browser-engine-add",
    ] {
        assert!(rt.find(key).is_some(), "missing engine menu key {key}");
    }
    click(&mut rt, "browser-engine-add");
    assert!(rt.find("browser-engine-form-name").is_some());
    assert!(rt.find("browser-engine-form-url").is_some());
    assert!(rt.find("browser-engine-form-save").is_some());
    assert!(rt.find("browser-engine-form-cancel").is_some());
    rt.update(|state, _| {
        let _ = update(state, Action::BrowserSearchEngineFormCancel);
    });
    rt.frame(0.0);
    assert!(rt.find("browser-engine-form-name").is_none());
    click(&mut rt, "browser-engine-bing");
    assert_eq!(rt.state.browser.default_search_engine_id, "bing");
    assert!(rt.find("browser-engine-menu").is_none());

    // Collapse the navigator for full-width toolbar controls (same toggle as UI).
    click(&mut rt, "browser-nav-toggle");
    rt.frame(0.1);
    rt.frame(0.2);
    assert!(rt.state.shell.browser_navigator_collapsed);
    assert!(
        rt.presented("browser-navigator")
            .is_some_and(|(rect, _)| rect[2] <= 3.5),
        "collapsed navigator must not reserve the 220pt column"
    );

    // Bookmark-to-folder dialog and delete-all confirmation overlays.
    rt.update(|state, _| {
        let _ = update(state, Action::BrowserBookmarkDialogOpen);
    });
    rt.frame(0.0);
    assert!(rt.find("browser-bookmark-dialog").is_some());
    assert!(rt.find("browser-bookmark-folder-option-folder-1").is_some());
    for key in [
        "browser-bookmark-dialog-title-input",
        "browser-bookmark-dialog-new-folder",
        "browser-bookmark-dialog-save",
        "browser-bookmark-dialog-save-open",
        "browser-bookmark-dialog-cancel",
    ] {
        assert!(rt.find(key).is_some(), "missing bookmark dialog key {key}");
    }
    click(&mut rt, "browser-bookmark-dialog-new-folder");
    assert!(rt.find("browser-bookmark-dialog-new-folder-name").is_some());
    click(&mut rt, "browser-bookmark-dialog-cancel");
    assert!(rt.find("browser-bookmark-dialog").is_none());
    rt.frame(0.5);
    rt.frame(0.6);

    // Re-open the navigator and verify delete-all confirmation.
    rt.update(|state, _| {
        let _ = update(state, Action::BrowserNavigatorToggle);
    });
    rt.frame(0.3);
    rt.frame(0.4);
    assert!(!rt.state.shell.browser_navigator_collapsed);
    assert_eq!(
        rt.presented("browser-navigator").map(|(rect, _)| rect[2]),
        Some(220.0)
    );
    click(&mut rt, "browser-nav-mode-bookmarks");
    click(&mut rt, "browser-nav-delete-all");
    assert!(rt.find("browser-delete-all-dialog").is_some());
    assert!(rt.find("browser-delete-all-confirm").is_some());
    assert!(rt.find("browser-delete-all-cancel").is_some());
    click(&mut rt, "browser-delete-all-cancel");
    assert!(rt.find("browser-delete-all-dialog").is_none());
}

#[test]
fn r5d_navigator_empty_loading_and_error_states() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_shell(&mut state);
    state.shell.active_tool = ToolId::Browser;
    update(
        &mut state,
        Action::BrowserStateLoaded(BrowserState {
            connected: true,
            engine_version: None,
            error: None,
            tabs: Vec::new(),
            active_tab_id: None,
        }),
    );
    state.browser.library_loading = true;
    state.browser.library_loaded = false;
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("browser-nav-loading").is_some());
    rt.update(|state, _| {
        state.browser.library_loading = false;
        state.browser.library_loaded = true;
        state.browser.library_error = Some("internal: boom".into());
    });
    rt.frame(0.0);
    assert!(rt.find("browser-nav-error").is_some());
    // Tabs empty.
    assert!(rt.find("browser-nav-empty-tabs").is_some());
    // Bookmarks empty.
    click(&mut rt, "browser-nav-mode-bookmarks");
    assert!(rt.find("browser-nav-empty-bookmarks").is_some());
    // History empty.
    click(&mut rt, "browser-nav-mode-history");
    assert!(rt.find("browser-nav-empty-history").is_some());
    // Center browser has no navigator column.
    rt.update(|state, _| {
        state.shell.center_tabs = vec![CenterTab {
            id: "center-1".into(),
            kind: CenterTabKind::Browser,
            ref_id: None,
        }];
        state.shell.center_active_tab_id = Some("center-1".into());
    });
    rt.frame(0.0);
    assert!(rt.find("center-browser-panel").is_some());
    assert!(rt.find("center-browser-nav-mode-tabs").is_none());
}

#[test]
fn r5d_navigator_persistence_hydrates_open_mode_and_selection() {
    let mut state = AppState::new(Some("http://127.0.0.1:1".into()), None);
    scenes::scene_shell(&mut state);
    state.shell.browser_navigator_collapsed = true;
    state.shell.browser_navigator_mode = BrowserNavMode::History;
    state.shell.browser_selected_folder_id = Some("folder-9".into());
    let snapshot = state.shell.snapshot();
    let json = serde_json::to_value(&snapshot).unwrap();
    assert_eq!(json["browserNavigatorCollapsed"], true);
    assert_eq!(json["browserNavigatorMode"], "history");
    assert_eq!(json["browserSelectedFolderId"], "folder-9");
    let restored = crate::app::state::ShellState::restore(snapshot, |_| false);
    assert!(restored.browser_navigator_collapsed);
    assert_eq!(restored.browser_navigator_mode, BrowserNavMode::History);
    assert_eq!(
        restored.browser_selected_folder_id.as_deref(),
        Some("folder-9")
    );
    // Legacy/absent fields default to open navigator and tabs mode.
    let old_json = serde_json::json!({});
    let old: crate::app::state::ShellSnapshot = serde_json::from_value(old_json).unwrap();
    let old_restored = crate::app::state::ShellState::restore(old, |_| false);
    assert!(!old_restored.browser_navigator_collapsed);
    assert_eq!(old_restored.browser_navigator_mode, BrowserNavMode::Tabs);
    assert!(old_restored.browser_selected_folder_id.is_none());
}

#[test]
fn browser_nav_drag_resolves_tab_reorder_and_bookmark_moves() {
    use crate::app::update::ExtraAction;
    use crate::features::browser::nav_dnd::{
        BrowserNavDrag, BrowserNavDropTarget, reorder_tab_ids, resolve_browser_nav_drop,
    };

    assert_eq!(
        reorder_tab_ids(&["a".into(), "b".into(), "c".into()], "c", "a", "before"),
        Some(vec!["c".into(), "a".into(), "b".into()])
    );
    assert!(reorder_tab_ids(&["a".into()], "a", "a", "before").is_none());

    let mut drag = BrowserNavDrag::new("bookmark", "bm-1", 10.0, 10.0);
    drag.update_pointer(15.0, 10.0);
    assert!(drag.is_active());
    let targets = vec![
        BrowserNavDropTarget {
            kind: "bookmark".into(),
            id: "bm-2".into(),
            rect: [0.0, 0.0, 100.0, 20.0],
        },
        BrowserNavDropTarget {
            kind: "folder".into(),
            id: "folder-1".into(),
            rect: [0.0, 40.0, 100.0, 20.0],
        },
    ];
    let drop = resolve_browser_nav_drop(&drag, &targets, 50.0, 5.0).unwrap();
    assert_eq!(drop.kind, "bookmark");
    assert_eq!(drop.target_id, "bm-2");
    assert_eq!(drop.zone, "before");
    let drop = resolve_browser_nav_drop(&drag, &targets, 50.0, 50.0).unwrap();
    assert_eq!(drop.target_id, "folder-1");
    assert_eq!(drop.zone, "middle");
    let mut folder_drag = BrowserNavDrag::new("folder", "folder-1", 10.0, 60.0);
    folder_drag.update_pointer(15.0, 60.0);
    // A folder cannot drop onto a bookmark row.
    assert!(resolve_browser_nav_drop(&folder_drag, &targets, 50.0, 5.0).is_none());
    // A bookmark dropped on another bookmark's top edge reorders before it.
    let mut bookmark_drag = BrowserNavDrag::new("bookmark", "bm-1", 10.0, 60.0);
    bookmark_drag.update_pointer(15.0, 60.0);
    let drop = resolve_browser_nav_drop(&bookmark_drag, &targets, 50.0, 5.0).unwrap();
    assert_eq!(drop.target_id, "bm-2");
    assert_eq!(drop.zone, "before");

    // Reducer: tab drop reorders local tabs and emits the persistence effect.
    let mut state = library_state(
        vec![
            tab_fixture("tab-1", "https://a.test", "A"),
            tab_fixture("tab-2", "https://b.test", "B"),
        ],
        Some("tab-1"),
        BrowserBookmarksSnapshot::default(),
        empty_history(),
        engine_snapshot("duckduckgo"),
    );
    state.browser.tabs[0].id = "tab-1".into();
    state.browser.tabs[1].id = "tab-2".into();
    update(
        &mut state,
        Action::Extra(Box::new(ExtraAction::BrowserNavDropTarget {
            kind: "tab".into(),
            id: "tab-2".into(),
            rect: [0.0, 0.0, 100.0, 24.0],
        })),
    );
    update(
        &mut state,
        Action::Extra(Box::new(ExtraAction::BrowserNavDragStart {
            kind: "tab".into(),
            id: "tab-1".into(),
            x: 10.0,
            y: 10.0,
        })),
    );
    update(
        &mut state,
        Action::Extra(Box::new(ExtraAction::BrowserNavDragMove {
            x: 15.0,
            y: 10.0,
        })),
    );
    let effects = update(
        &mut state,
        Action::Extra(Box::new(ExtraAction::BrowserNavDragEnd {
            x: 50.0,
            y: 20.0,
            cancelled: false,
        })),
    );
    assert_eq!(
        state
            .browser
            .tabs
            .iter()
            .map(|tab| tab.id.as_str())
            .collect::<Vec<_>>(),
        vec!["tab-2", "tab-1"]
    );
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::BrowserReorderTabs { ids }
            if ids == &vec!["tab-2".to_string(), "tab-1".to_string()]
    )));
    assert!(state.browser.nav_drag.is_none());

    // Bookmark drop emits a server move effect.
    let effects = update(
        &mut state,
        Action::Extra(Box::new(ExtraAction::BrowserNavDropTarget {
            kind: "folder".into(),
            id: "folder-1".into(),
            rect: [0.0, 0.0, 100.0, 24.0],
        })),
    );
    assert!(effects.is_empty());
    update(
        &mut state,
        Action::Extra(Box::new(ExtraAction::BrowserNavDragStart {
            kind: "bookmark".into(),
            id: "bm-1".into(),
            x: 10.0,
            y: 10.0,
        })),
    );
    update(
        &mut state,
        Action::Extra(Box::new(ExtraAction::BrowserNavDragMove {
            x: 15.0,
            y: 10.0,
        })),
    );
    let effects = update(
        &mut state,
        Action::Extra(Box::new(ExtraAction::BrowserNavDragEnd {
            x: 50.0,
            y: 12.0,
            cancelled: false,
        })),
    );
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::BrowserMoveBookmark { kind, id, target_id, zone }
            if kind == "bookmark"
                && id == "bm-1"
                && target_id.as_deref() == Some("folder-1")
                && zone == "middle"
    )));
}
