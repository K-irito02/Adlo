use super::*;

pub(super) fn collect_folder_options(
    state: &AppState,
    parent_id: Option<&str>,
    depth: usize,
    out: &mut Vec<(String, String, usize)>,
) {
    let mut folders: Vec<&adlo_protocol::BrowserBookmarkFolder> = state
        .browser
        .folders
        .iter()
        .filter(|folder| {
            folder.parent_type.as_deref() != Some("workspace")
                && folder.parent_id.as_deref() == parent_id
        })
        .collect();
    folders.sort_by(|left, right| left.name.cmp(&right.name));
    for folder in folders {
        out.push((folder.id.clone(), folder.name.clone(), depth));
        collect_folder_options(state, Some(folder.id.as_str()), depth + 1, out);
    }
}

pub(super) fn bookmark_dialog_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
) -> Option<El> {
    let dialog = state.browser.bookmark_dialog.as_ref()?;
    let language = state.language;
    let dialog_height = (height - 40.0).clamp(240.0, 420.0);
    let left = ((width - 460.0) / 2.0).max(0.0);
    let top = ((height - dialog_height) / 2.0).max(0.0);
    let mut body = col()
        .key("browser-bookmark-dialog")
        .role("dialog")
        .label(t(language, "browser.bookmarkDialogTitle").to_string())
        .absolute(left, top)
        .w(460.0)
        .h(dialog_height)
        .padding(16.0)
        .gap(8.0)
        .radius(6.0)
        .fill(tokens.card)
        .border(1.0, tokens.border_subtle)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35))
        .child(
            txt(
                t(language, "browser.bookmarkDialogTitle"),
                tokens.text,
                14.0,
                600.0,
            )
            .key("browser-bookmark-dialog-title"),
        )
        .child(
            txt(dialog.url.clone(), tokens.text_secondary, 11.0, 400.0)
                .key("browser-bookmark-dialog-url")
                .truncate(),
        )
        .child(txt(
            t(language, "browser.bookmarkName"),
            tokens.text_secondary,
            11.0,
            500.0,
        ))
        .child(
            text_input(&dialog.title_input, TextStyle::new(12.0, 400.0))
                .key("browser-bookmark-dialog-title-input")
                .label(t(language, "browser.bookmarkName").to_string())
                .w_full()
                .h(28.0)
                .padding(4.0)
                .radius(3.0)
                .fill(tokens.input_bg)
                .border(1.0, tokens.border)
                .color(tokens.text)
                .placeholder(t(language, "browser.bookmarkName"), tokens.text_muted)
                .on_edit(|s: &mut AppState| {
                    &mut s
                        .browser
                        .bookmark_dialog
                        .as_mut()
                        .expect("bookmark dialog")
                        .title_input
                }),
        );
    let mut folders = Vec::new();
    collect_folder_options(state, None, 0, &mut folders);
    let mut folder_list = col()
        .key("browser-bookmark-dialog-folders")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(1.0)
        .scroll(ScrollSpec::default());
    if folders.is_empty() {
        folder_list = folder_list.child(
            hint(tokens, t(language, "browser.noFolders"))
                .key("browser-bookmark-dialog-empty")
                .padding(6.0),
        );
    }
    for (id, name, depth) in folders {
        let selected =
            !dialog.creating_folder && dialog.selected_folder_id.as_deref() == Some(id.as_str());
        let select_id = id.clone();
        folder_list = folder_list.child(
            row()
                .key(format!("browser-bookmark-folder-option-{id}"))
                .role("option")
                .label(name.clone())
                .a11y_selected(selected)
                .focusable(true)
                .w_full()
                .h(26.0)
                .min_h(26.0)
                .pl(6.0 + depth as f32 * 14.0)
                .pr(6.0)
                .gap(4.0)
                .items_center()
                .radius(3.0)
                .fill(if selected {
                    tokens.accent_soft
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover_fill(tokens.hover)
                .child(icon(&icons::FOLDER, 12.0).color(tokens.text_secondary))
                .child(
                    txt(
                        name,
                        if selected { tokens.accent } else { tokens.text },
                        11.0,
                        if selected { 600.0 } else { 400.0 },
                    )
                    .grow(1.0)
                    .truncate(),
                )
                .on_press(move |s: &mut AppState| {
                    dispatch(
                        s,
                        Action::BrowserBookmarkDialogSelectFolder(Some(select_id.clone())),
                    );
                }),
        );
    }
    body = body.child(folder_list);
    body = body.child(
        row()
            .w_full()
            .gap(6.0)
            .items_center()
            .child(link_button(
                tokens,
                "browser-bookmark-dialog-new-folder".into(),
                t(language, "browser.newFolderToggle").to_string(),
                true,
                dialog.creating_folder,
                |s: &mut AppState| dispatch(s, Action::BrowserBookmarkDialogNewFolderToggle),
            ))
            .child(el().grow(1.0)),
    );
    if dialog.creating_folder {
        body = body.child(
            text_input(&dialog.new_folder_name, TextStyle::new(12.0, 400.0))
                .key("browser-bookmark-dialog-new-folder-name")
                .label(t(language, "browser.folderName").to_string())
                .w_full()
                .h(26.0)
                .padding(4.0)
                .radius(3.0)
                .fill(tokens.input_bg)
                .border(1.0, tokens.border)
                .color(tokens.text)
                .placeholder(t(language, "browser.folderName"), tokens.text_muted)
                .on_edit(|s: &mut AppState| {
                    &mut s
                        .browser
                        .bookmark_dialog
                        .as_mut()
                        .expect("bookmark dialog")
                        .new_folder_name
                }),
        );
    }
    body = body.child(
        row()
            .w_full()
            .h(30.0)
            .gap(8.0)
            .items_center()
            .justify_end()
            .child(link_button(
                tokens,
                "browser-bookmark-dialog-cancel".into(),
                t(language, "common.cancel").to_string(),
                true,
                false,
                |s: &mut AppState| dispatch(s, Action::BrowserBookmarkDialogClose),
            ))
            .child(link_button(
                tokens,
                "browser-bookmark-dialog-save".into(),
                t(language, "browser.saveOnly").to_string(),
                true,
                false,
                |s: &mut AppState| {
                    dispatch(s, Action::BrowserBookmarkDialogSubmit { open_after: false });
                },
            ))
            .child(link_button(
                tokens,
                "browser-bookmark-dialog-save-open".into(),
                t(language, "browser.saveAndOpen").to_string(),
                true,
                true,
                |s: &mut AppState| {
                    dispatch(s, Action::BrowserBookmarkDialogSubmit { open_after: true });
                },
            )),
    );
    let scrim = el()
        .key("browser-bookmark-dialog-scrim")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .fill(tokens.text.alpha(0.2))
        .on_press(|s: &mut AppState| dispatch(s, Action::BrowserBookmarkDialogClose));
    Some(
        el().key("browser-dialog-layer")
            .absolute(0.0, 0.0)
            .w(width)
            .h(height)
            .child(scrim)
            .child(body),
    )
}

pub(super) fn delete_all_dialog_overlay(
    state: &AppState,
    tokens: AdloTokens,
    width: f32,
    height: f32,
) -> Option<El> {
    if !state.browser.delete_all_confirm {
        return None;
    }
    let language = state.language;
    let left = ((width - 440.0) / 2.0).max(0.0);
    let top = ((height - 180.0) / 2.0).max(0.0);
    let body = col()
        .key("browser-delete-all-dialog")
        .role("alertdialog")
        .label(t(language, "browser.deleteAllBookmarksConfirmTitle").to_string())
        .absolute(left, top)
        .w(440.0)
        .min_h(180.0)
        .padding(16.0)
        .gap(8.0)
        .radius(6.0)
        .fill(tokens.card)
        .border(1.0, tokens.border_subtle)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35))
        .child(
            txt(
                t(language, "browser.deleteAllBookmarksConfirmTitle"),
                tokens.text,
                14.0,
                600.0,
            )
            .key("browser-delete-all-title"),
        )
        .child(
            txt(
                t(language, "browser.deleteAllBookmarksConfirmMessage"),
                tokens.text_secondary,
                12.0,
                400.0,
            )
            .key("browser-delete-all-message")
            .wrap(),
        )
        .child(el().grow(1.0))
        .child(
            row()
                .w_full()
                .h(30.0)
                .gap(8.0)
                .items_center()
                .justify_end()
                .child(link_button(
                    tokens,
                    "browser-delete-all-cancel".into(),
                    t(language, "common.cancel").to_string(),
                    true,
                    false,
                    |s: &mut AppState| dispatch(s, Action::BrowserDeleteAllBookmarksCancel),
                ))
                .child(link_button(
                    tokens,
                    "browser-delete-all-confirm".into(),
                    t(language, "browser.deleteAllBookmarksConfirmAction").to_string(),
                    true,
                    true,
                    |s: &mut AppState| dispatch(s, Action::BrowserDeleteAllBookmarksConfirm),
                )),
        );
    let scrim = el()
        .key("browser-delete-all-scrim")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .fill(tokens.text.alpha(0.2))
        .on_press(|s: &mut AppState| dispatch(s, Action::BrowserDeleteAllBookmarksCancel));
    Some(
        el().key("browser-delete-all-layer")
            .absolute(0.0, 0.0)
            .w(width)
            .h(height)
            .child(scrim)
            .child(body),
    )
}
