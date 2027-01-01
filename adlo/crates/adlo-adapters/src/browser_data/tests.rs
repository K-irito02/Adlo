use super::*;

fn temp_store() -> (tempfile::TempDir, BrowserDataStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = BrowserDataStore::open(dir.path()).unwrap();
    (dir, store)
}

fn add_folder(store: &mut BrowserDataStore, name: &str, parent: Option<&str>) -> String {
    let before: BTreeSet<String> = store
        .bookmarks_snapshot()
        .folders
        .into_iter()
        .map(|folder| folder.id)
        .collect();
    store
        .create_folder(
            BrowserCreateFolderRequest {
                name: name.into(),
                parent_id: parent.map(str::to_string),
                parent_type: parent.map(|_| "folder".to_string()),
            },
            1_000,
        )
        .unwrap();
    store
        .bookmarks_snapshot()
        .folders
        .into_iter()
        .find(|folder| !before.contains(&folder.id))
        .map(|folder| folder.id)
        .unwrap()
}

#[test]
fn bookmark_folders_validation_and_cascade_persist_across_reopen() {
    let (dir, mut store) = temp_store();
    let folder_id = add_folder(&mut store, "Work", None);
    let child_id = add_folder(&mut store, "Docs", Some(&folder_id));
    let req = BrowserAddBookmarkRequest {
        url: "https://example.test/docs".into(),
        title: "Example Docs".into(),
        folder_id: Some(child_id.clone()),
        ..BrowserAddBookmarkRequest::default()
    };
    store.add_bookmark(req.clone(), 2_000).unwrap();
    let duplicate = store.add_bookmark(req, 2_001).unwrap_err();
    assert_eq!(duplicate.kind, BrowserDataErrorKind::Conflict);
    let empty_url = store
        .add_bookmark(
            BrowserAddBookmarkRequest {
                url: "   ".into(),
                ..BrowserAddBookmarkRequest::default()
            },
            1,
        )
        .unwrap_err();
    assert_eq!(empty_url.kind, BrowserDataErrorKind::InvalidRequest);

    let snapshot = store.bookmarks_snapshot();
    assert_eq!(snapshot.bookmarks.len(), 1);
    assert_eq!(snapshot.folders.len(), 2);
    let entry = snapshot
        .folders
        .iter()
        .find(|folder| folder.id == child_id)
        .unwrap()
        .entries
        .first()
        .unwrap()
        .clone();

    let renamed = store
        .update_folder(BrowserUpdateFolderRequest {
            id: child_id.clone(),
            name: "Documents".into(),
        })
        .unwrap();
    assert!(
        renamed
            .folders
            .iter()
            .any(|folder| folder.id == child_id && folder.name == "Documents")
    );
    let missing_folder = store
        .delete_folder(BrowserDeleteFolderRequest {
            id: "missing".into(),
        })
        .unwrap_err();
    assert_eq!(missing_folder.kind, BrowserDataErrorKind::NotFound);

    // Persistence across a simulated server restart.
    drop(store);
    let mut reopened = BrowserDataStore::open(dir.path()).unwrap();
    let snapshot = reopened.bookmarks_snapshot();
    assert_eq!(snapshot.bookmarks.len(), 1);
    assert!(
        snapshot
            .folders
            .iter()
            .any(|folder| folder.name == "Documents")
    );
    assert!(
        dir.path()
            .join("browser")
            .join("browser-data.json")
            .is_file()
    );

    // Removing the bookmark entry prunes the orphaned global index tuple.
    let removed = reopened
        .remove_bookmark(BrowserRemoveBookmarkRequest {
            id: entry.id.clone(),
            url: entry.url.clone(),
            folder_id: None,
        })
        .unwrap();
    assert!(removed.bookmarks.is_empty());
    assert!(
        !removed
            .folders
            .iter()
            .any(|folder| folder.id == child_id && !folder.entries.is_empty())
    );
    let missing_bookmark = reopened
        .remove_bookmark(BrowserRemoveBookmarkRequest {
            id: entry.id,
            url: entry.url,
            folder_id: None,
        })
        .unwrap_err();
    assert_eq!(missing_bookmark.kind, BrowserDataErrorKind::NotFound);

    // Cascade folder deletion removes descendant folders and index tuples.
    let req = BrowserAddBookmarkRequest {
        url: "https://example.test/nested".into(),
        title: "Nested".into(),
        folder_id: Some(child_id.clone()),
        ..BrowserAddBookmarkRequest::default()
    };
    reopened.add_bookmark(req, 3_000).unwrap();
    let deleted = reopened
        .delete_folder(BrowserDeleteFolderRequest { id: folder_id })
        .unwrap();
    assert!(deleted.folders.is_empty());
    assert!(deleted.bookmarks.is_empty());
}

#[test]
fn workspace_bookmarks_toggle_and_remove_url_are_consistent() {
    let (dir, mut store) = temp_store();
    let added = store
        .add_bookmark(
            BrowserAddBookmarkRequest {
                url: "https://ws.test/a".into(),
                title: "WS".into(),
                workspace_id: Some("ws-1".into()),
                source_tab_id: Some("browser-1".into()),
                ..BrowserAddBookmarkRequest::default()
            },
            10,
        )
        .unwrap();
    assert_eq!(added.workspace_bookmarks["ws-1"].len(), 1);
    let dup = store.add_bookmark(
        BrowserAddBookmarkRequest {
            url: "https://ws.test/a".into(),
            title: "WS".into(),
            workspace_id: Some("ws-1".into()),
            ..BrowserAddBookmarkRequest::default()
        },
        11,
    );
    assert_eq!(dup.unwrap_err().kind, BrowserDataErrorKind::Conflict);

    let toggled = store
        .toggle_bookmark(
            BrowserToggleBookmarkRequest {
                url: "https://index.test/".into(),
                title: "Index".into(),
            },
            12,
        )
        .unwrap();
    assert_eq!(toggled.bookmarks.len(), 2);
    assert!(
        toggled
            .bookmarks
            .iter()
            .any(|entry| entry.url == "https://index.test/")
    );
    let cleared = store
        .remove_bookmarks_for_url(BrowserRemoveBookmarkUrlRequest {
            url: "https://index.test".into(),
        })
        .unwrap();
    assert!(
        !cleared
            .bookmarks
            .iter()
            .any(|entry| entry.url == "https://index.test/")
    );

    let workspace_cleared = store
        .remove_bookmarks_for_url(BrowserRemoveBookmarkUrlRequest {
            url: "https://ws.test/a".into(),
        })
        .unwrap();
    assert!(workspace_cleared.workspace_bookmarks.is_empty());
    assert!(workspace_cleared.bookmarks.is_empty());

    let clear_all = store
        .add_bookmark(
            BrowserAddBookmarkRequest {
                url: "https://keep.test/".into(),
                title: "Keep".into(),
                new_folder_name: Some("Saved".into()),
                ..BrowserAddBookmarkRequest::default()
            },
            20,
        )
        .unwrap();
    assert_eq!(clear_all.folders.len(), 1);
    let after = store.delete_all_bookmarks().unwrap();
    assert!(after.bookmarks.is_empty());
    assert_eq!(after.folders.len(), 1, "folder structure must be kept");
    assert!(after.folders[0].entries.is_empty());
    drop(store);
    let reopened = BrowserDataStore::open(dir.path()).unwrap();
    assert!(reopened.bookmarks_snapshot().bookmarks.is_empty());
}

#[test]
fn history_strips_token_coalesces_dedupes_and_prunes_retention() {
    let (_dir, mut store) = temp_store();
    let base = 1_700_000_000_000_i64;
    store
        .record_history(
            BrowserHistoryRecordRequest {
                url: "https://site.test/page?token=secret&x=1".into(),
                title: "Site".into(),
            },
            base,
        )
        .unwrap();
    let first = &store.history_response(None).entries[0];
    assert_eq!(first.url, "https://site.test/page?x=1");
    assert_eq!(first.title, "Site");

    // Same document URL variant inside the 2s coalescing window merges.
    let merged = store
        .record_history(
            BrowserHistoryRecordRequest {
                url: "https://site.test/page?x=1&from_nav=1".into(),
                title: "Better Site Title".into(),
            },
            base + 1_500,
        )
        .unwrap();
    assert_eq!(merged.entries.len(), 1);
    assert_eq!(merged.entries[0].title, "Better Site Title");
    assert_eq!(merged.entries[0].visited_at, base + 1_500);

    // Same day same dedup key after the window still dedupes.
    let deduped = store
        .record_history(
            BrowserHistoryRecordRequest {
                url: "https://www.site.test/page/?x=1&from_nav=1&utm_source=news".into(),
                title: "Better Site Title".into(),
            },
            base + 50_000,
        )
        .unwrap();
    assert_eq!(deduped.entries.len(), 1);

    // Different content identity on the same path stays a separate entry.
    let other = store
        .record_history(
            BrowserHistoryRecordRequest {
                url: "https://site.test/page?x=2".into(),
                title: "Other".into(),
            },
            base + 53_000,
        )
        .unwrap();
    assert_eq!(other.entries.len(), 2);

    // Next day keeps a fresh entry.
    let next_day = base + 86_400_000 + 50_200;
    let day2 = store
        .record_history(
            BrowserHistoryRecordRequest {
                url: "https://site.test/page?x=1".into(),
                title: "Better Site Title".into(),
            },
            next_day,
        )
        .unwrap();
    assert_eq!(day2.entries.len(), 3);

    // 180-day retention filters expired entries.
    let far_future = next_day + (BROWSER_HISTORY_RETENTION_DAYS + 1) * 86_400_000;
    let pruned = store
        .record_history(
            BrowserHistoryRecordRequest {
                url: "https://fresh.test/".into(),
                title: "Fresh".into(),
            },
            far_future,
        )
        .unwrap();
    assert_eq!(pruned.entries.len(), 1);
    assert_eq!(pruned.entries[0].url, "https://fresh.test/");

    // Title updates ignore placeholders; URL updates rewrite the newest match.
    let ignored = store
        .update_history_title(BrowserHistoryTitleRequest {
            url: "https://fresh.test/".into(),
            title: "https://fresh.test/".into(),
        })
        .unwrap();
    assert_eq!(ignored.entries[0].title, "Fresh");
    let titled = store
        .update_history_title(BrowserHistoryTitleRequest {
            url: "https://fresh.test/".into(),
            title: "Fresh Title".into(),
        })
        .unwrap();
    assert_eq!(titled.entries[0].title, "Fresh Title");
    let moved = store
        .update_history_url(BrowserHistoryUrlRequest {
            old_url: "https://fresh.test/".into(),
            new_url: "https://fresh.test/final?token=abc".into(),
        })
        .unwrap();
    assert_eq!(moved.entries[0].url, "https://fresh.test/final");

    // Delete levels.
    let second_day = far_future + 86_400_000;
    store
        .record_history(
            BrowserHistoryRecordRequest {
                url: "https://next.test/".into(),
                title: "Next".into(),
            },
            second_day,
        )
        .unwrap();
    let day_key = history_day_key(far_future);
    let after_day = store
        .delete_history(BrowserHistoryDeleteRequest {
            id: None,
            level: Some("day".into()),
            key: Some(day_key),
        })
        .unwrap();
    assert_eq!(after_day.entries.len(), 1);
    assert_eq!(after_day.entries[0].url, "https://next.test/");
    assert_eq!(
        store
            .delete_history(BrowserHistoryDeleteRequest {
                id: None,
                level: Some("year".into()),
                key: Some("bad".into()),
            })
            .unwrap_err()
            .kind,
        BrowserDataErrorKind::InvalidRequest
    );
    let cleared = store.clear_history().unwrap();
    assert!(cleared.entries.is_empty());
    assert!(cleared.total == 0);
}

#[test]
fn history_caps_entries_at_maximum() {
    let (_dir, mut store) = temp_store();
    let base = 1_700_000_000_000_i64;
    for index in 0..(BROWSER_HISTORY_MAX_ENTRIES + 5) {
        store
            .record_history(
                BrowserHistoryRecordRequest {
                    url: format!("https://cap.test/{}", index),
                    title: format!("Cap {index}"),
                },
                base + index as i64,
            )
            .unwrap();
    }
    let response = store.history_response(None);
    assert_eq!(response.entries.len(), BROWSER_HISTORY_MAX_ENTRIES);
    assert_eq!(response.max_entries, BROWSER_HISTORY_MAX_ENTRIES);
    assert_eq!(response.retention_days, BROWSER_HISTORY_RETENTION_DAYS);
    assert_eq!(
        response.entries[0].url,
        format!("https://cap.test/{}", BROWSER_HISTORY_MAX_ENTRIES + 4)
    );
}

#[test]
fn search_engine_management_validates_and_persists() {
    let (dir, mut store) = temp_store();
    let initial = store.search_engines_snapshot();
    assert_eq!(initial.engines.len(), 7);
    assert_eq!(initial.default_engine_id, "google");
    assert!(initial.engines.iter().any(|engine| engine.name == "Bing"));
    assert!(
        initial
            .engines
            .iter()
            .any(|engine| engine.name == "DuckDuckGo")
    );

    let invalid = store
        .save_search_engine(BrowserSearchEngineSaveRequest {
            id: None,
            name: "Bad".into(),
            url_template: "https://bad.test/search".into(),
        })
        .unwrap_err();
    assert_eq!(invalid.kind, BrowserDataErrorKind::InvalidRequest);

    let saved = store
        .save_search_engine(BrowserSearchEngineSaveRequest {
            id: None,
            name: "My Search".into(),
            url_template: "https://search.test/?q=%s".into(),
        })
        .unwrap();
    let custom = saved
        .engines
        .iter()
        .find(|engine| engine.name == "My Search")
        .unwrap()
        .clone();
    assert!(!custom.is_built_in);
    let custom_id = custom.id.clone();

    let selected = store.select_search_engine(&custom_id).unwrap();
    assert_eq!(selected.default_engine_id, custom_id);
    assert!(
        selected
            .engines
            .iter()
            .find(|engine| engine.id == custom_id)
            .unwrap()
            .is_default
    );

    let updated = store
        .save_search_engine(BrowserSearchEngineSaveRequest {
            id: Some(custom_id.clone()),
            name: "Renamed Search".into(),
            url_template: "https://search.test/find?q=%s".into(),
        })
        .unwrap();
    assert!(
        updated
            .engines
            .iter()
            .any(|engine| engine.id == custom_id && engine.name == "Renamed Search")
    );
    assert_eq!(
        store
            .save_search_engine(BrowserSearchEngineSaveRequest {
                id: Some("google".into()),
                name: "Google".into(),
                url_template: "https://www.google.com/search?q=%s".into(),
            })
            .unwrap_err()
            .kind,
        BrowserDataErrorKind::InvalidRequest
    );
    assert_eq!(
        store
            .delete_search_engine(BrowserSearchEngineDeleteRequest { id: "bing".into() })
            .unwrap_err()
            .kind,
        BrowserDataErrorKind::InvalidRequest
    );

    drop(store);
    let mut reopened = BrowserDataStore::open(dir.path()).unwrap();
    let persisted = reopened.search_engines_snapshot();
    assert_eq!(persisted.default_engine_id, custom_id);
    assert!(
        persisted
            .engines
            .iter()
            .any(|engine| engine.id == custom_id && engine.name == "Renamed Search")
    );
    let deleted = reopened
        .delete_search_engine(BrowserSearchEngineDeleteRequest {
            id: custom_id.clone(),
        })
        .unwrap();
    assert_eq!(deleted.default_engine_id, "google");
    assert!(!deleted.engines.iter().any(|engine| engine.id == custom_id));
    assert_eq!(
        reopened
            .delete_search_engine(BrowserSearchEngineDeleteRequest { id: custom_id })
            .unwrap_err()
            .kind,
        BrowserDataErrorKind::NotFound
    );
}

#[test]
fn netscape_import_export_round_trips_and_skips_duplicates() {
    let (_dir, mut store) = temp_store();
    let html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<TITLE>My Bookmarks</TITLE>
<H1>My Bookmarks</H1>
<DL><p>
<DT><H3>Folder A</H3>
<DL><p>
    <DT><A HREF="https://a.test/" ADD_DATE="1700000000">Alpha</A>
    <DT><H3>Nested B</H3>
    <DL><p>
        <DT><A HREF="https://b.test/path" ADD_DATE="1700000100">Beta</A>
        <DT><A HREF="javascript:alert(1)">Bad</A>
    </DL><p>
</DL><p>
<DT><A HREF="https://top.test/" ADD_DATE="1700000200">Top</A>
</DL><p>"#;
    let imported = store.import_bookmarks(html, 1_700_000_000_000).unwrap();
    assert_eq!(imported.imported, 3);
    assert_eq!(imported.invalid, 1);
    assert_eq!(imported.skipped, 0);
    assert!(imported.folders_created >= 3);
    let folder_a = imported
        .snapshot
        .folders
        .iter()
        .find(|folder| folder.name == "Folder A")
        .expect("folder A imported");
    assert_eq!(folder_a.entries.len(), 1);
    assert_eq!(folder_a.entries[0].url, "https://a.test/");
    let nested = imported
        .snapshot
        .folders
        .iter()
        .find(|folder| folder.name == "Nested B")
        .expect("nested folder imported");
    assert_eq!(nested.entries[0].url, "https://b.test/path");
    assert_eq!(nested.parent_id.as_deref(), Some(folder_a.id.as_str()));
    assert!(
        imported
            .snapshot
            .bookmarks
            .iter()
            .any(|entry| entry.url == "https://top.test/")
    );

    // Re-importing the same file skips duplicates and creates no new folders.
    let folders_before = imported.snapshot.folders.len();
    let again = store.import_bookmarks(html, 1_700_000_100_000).unwrap();
    assert_eq!(again.imported, 0);
    assert_eq!(again.skipped, 3);
    assert_eq!(again.snapshot.folders.len(), folders_before);

    let exported = store.export_bookmarks();
    assert!(
        exported
            .html
            .contains("<!DOCTYPE NETSCAPE-Bookmark-file-1>")
    );
    assert!(exported.html.contains("HREF=\"https://a.test/\""));
    assert!(exported.html.contains("<H3>Folder A</H3>"));
    assert!(exported.html.contains("<H3>Nested B</H3>"));

    // Round-trip into a fresh store.
    let (_dir2, mut fresh) = temp_store();
    let round_trip = fresh
        .import_bookmarks(&exported.html, 1_700_000_200_000)
        .unwrap();
    assert_eq!(round_trip.imported, 3);
    assert_eq!(round_trip.invalid, 0);

    let too_large = "x".repeat(BROWSER_BOOKMARK_IMPORT_LIMIT_BYTES + 1);
    assert_eq!(
        fresh.import_bookmarks(&too_large, 1).unwrap_err().kind,
        BrowserDataErrorKind::InvalidRequest
    );
}

fn folder_entry_ids(store: &BrowserDataStore, folder_id: &str) -> Vec<String> {
    store
        .bookmarks_snapshot()
        .folders
        .into_iter()
        .find(|folder| folder.id == folder_id)
        .map(|folder| folder.entries.into_iter().map(|entry| entry.id).collect())
        .unwrap_or_default()
}

#[test]
fn move_bookmark_reorders_nests_and_rejects_invalid_drops() {
    let (dir, mut store) = temp_store();
    let a = add_folder(&mut store, "A", None);
    let b = add_folder(&mut store, "B", None);
    let child = add_folder(&mut store, "Child", Some(&a));
    let ids: Vec<String> = (0..3)
        .map(|index| {
            let before: BTreeSet<String> = folder_entry_ids(&store, &a).into_iter().collect();
            store
                .add_bookmark(
                    BrowserAddBookmarkRequest {
                        url: format!("https://example.test/{index}"),
                        title: format!("Item {index}"),
                        folder_id: Some(a.clone()),
                        ..BrowserAddBookmarkRequest::default()
                    },
                    1_000,
                )
                .unwrap();
            folder_entry_ids(&store, &a)
                .into_iter()
                .find(|id| !before.contains(id))
                .unwrap()
        })
        .collect();

    // Move the third bookmark before the first inside the same folder.
    store
        .move_bookmark_item(&BrowserMoveBookmarkRequest {
            kind: "bookmark".into(),
            id: ids[2].clone(),
            target_id: Some(ids[0].clone()),
            zone: "before".into(),
        })
        .unwrap();
    assert_eq!(
        folder_entry_ids(&store, &a),
        vec![ids[2].clone(), ids[0].clone(), ids[1].clone()]
    );

    // Drop a bookmark into the middle of folder B.
    store
        .move_bookmark_item(&BrowserMoveBookmarkRequest {
            kind: "bookmark".into(),
            id: ids[0].clone(),
            target_id: Some(b.clone()),
            zone: "middle".into(),
        })
        .unwrap();
    assert_eq!(folder_entry_ids(&store, &b), vec![ids[0].clone()]);
    assert_eq!(
        folder_entry_ids(&store, &a),
        vec![ids[2].clone(), ids[1].clone()]
    );

    // Dropping a bookmark on another bookmark's middle is invalid.
    let err = store
        .move_bookmark_item(&BrowserMoveBookmarkRequest {
            kind: "bookmark".into(),
            id: ids[2].clone(),
            target_id: Some(ids[1].clone()),
            zone: "middle".into(),
        })
        .unwrap_err();
    assert!(format!("{err:?}").to_lowercase().contains("middle"));

    // Folder moves: nest B under A, reject moving A into its own descendant.
    store
        .move_bookmark_item(&BrowserMoveBookmarkRequest {
            kind: "folder".into(),
            id: b.clone(),
            target_id: Some(a.clone()),
            zone: "middle".into(),
        })
        .unwrap();
    let snap = store.bookmarks_snapshot();
    let moved = snap.folders.iter().find(|folder| folder.id == b).unwrap();
    assert_eq!(moved.parent_id.as_deref(), Some(a.as_str()));
    let err = store
        .move_bookmark_item(&BrowserMoveBookmarkRequest {
            kind: "folder".into(),
            id: a.clone(),
            target_id: Some(child.clone()),
            zone: "middle".into(),
        })
        .unwrap_err();
    assert!(format!("{err:?}").to_lowercase().contains("descendant"));

    // Persistence across reopen.
    let reopened = BrowserDataStore::open(dir.path()).unwrap();
    assert_eq!(
        folder_entry_ids(&reopened, &a),
        vec![ids[2].clone(), ids[1].clone()]
    );
    let reopened_b = reopened
        .bookmarks_snapshot()
        .folders
        .into_iter()
        .find(|folder| folder.id == b)
        .unwrap();
    assert_eq!(reopened_b.parent_id.as_deref(), Some(a.as_str()));
}
