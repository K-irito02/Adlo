use super::*;

pub(super) fn status_filter_chip_lang(
    tokens: AdloTokens,
    language: Language,
    filter: PluginStatusFilter,
    active: bool,
    count: usize,
) -> El {
    let label = t(language, filter.label_key());
    row()
        .key(format!("plugins-status-filter-{}", filter.as_str()))
        .role("button")
        .label(format!("{label} {count}"))
        .a11y_selected(active)
        .focusable(true)
        .h(24.0)
        .min_h(24.0)
        .px(7.0)
        .gap(4.0)
        .items_center()
        .radius(4.0)
        .fill(if active {
            tokens.accent_soft
        } else {
            tokens.surface
        })
        .border(1.0, if active { tokens.accent } else { tokens.border })
        .hover_fill(tokens.hover)
        .child(txt(
            label,
            if active {
                tokens.accent
            } else {
                tokens.text_secondary
            },
            10.0,
            500.0,
        ))
        .child(txt(count.to_string(), tokens.text_muted, 10.0, 600.0))
        .on_press(move |s: &mut AppState| {
            dispatch(s, Action::PluginStatusFilterToggle(filter));
        })
}

pub(super) fn menu_item(
    tokens: AdloTokens,
    key: String,
    label: String,
    glyph: Option<&'static rune::Icon>,
    enabled: bool,
    danger: bool,
    on_press: Option<MenuHandler>,
) -> El {
    let mut item = row()
        .key(key)
        .role("menuitem")
        .label(label.clone())
        .aria_disabled(!enabled)
        .h(30.0)
        .min_h(30.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(4.0)
        .fill(rune::Color::TRANSPARENT)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled { 1.0 } else { 0.42 });
    if let Some(glyph) = glyph {
        item = item.child(icon(glyph, 13.0).color(if danger {
            tokens.danger
        } else if enabled {
            tokens.text_secondary
        } else {
            tokens.text_muted
        }));
    }
    item = item.child(
        txt(
            label,
            if danger && enabled {
                tokens.danger
            } else if enabled {
                tokens.text
            } else {
                tokens.text_muted
            },
            12.0,
            400.0,
        )
        .grow(1.0)
        .min_w(0.0)
        .truncate(),
    );
    if enabled && let Some(handler) = on_press {
        item = item
            .focusable(true)
            .on_press(move |s: &mut AppState, tx: &mut rune::Tx| handler(s, tx));
    } else {
        item = item
            .focusable(false)
            .aria_disabled_pressable(true)
            .on_press(|_s: &mut AppState| {});
    }
    item
}

pub(super) fn menu_separator(tokens: AdloTokens) -> El {
    row()
        .w_full()
        .h(1.0)
        .my(4.0)
        .mx(4.0)
        .fill(tokens.border_subtle)
}

pub(super) fn scrim(
    key: &str,
    tokens: AdloTokens,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let _ = tokens;
    el().key(key)
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(handler)
}

pub(super) fn category_menu_overlay(state: &AppState, tokens: AdloTokens) -> Vec<El> {
    let language = state.language;
    let Some(category_id) = state.plugins.category_menu.as_ref() else {
        return Vec::new();
    };
    let is_default = category_id == DEFAULT_PLUGIN_CATEGORY;
    let category_id_for_new = category_id.clone();
    let category_id_for_add = category_id.clone();
    let category_id_for_rename = category_id.clone();
    let category_id_for_delete = category_id.clone();
    let menu = col()
        .key("plugins-category-menu")
        .role("menu")
        .label(t(language, "plugins.category.menu").to_string())
        .anchored(
            format!("plugins-category-{category_id}"),
            rune::Side::Bottom,
            rune::Align::Start,
            2.0,
        )
        .w(196.0)
        .padding(4.0)
        .gap(0.0)
        .radius(6.0)
        .fill(tokens.card)
        .border(1.0, tokens.border)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35))
        .child(menu_item(
            tokens,
            "plugins-category-new".to_string(),
            t(language, "plugins.category.newSubcategory").to_string(),
            Some(&icons::FOLDER_PLUS),
            true,
            false,
            Some(Box::new(move |s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(
                    s,
                    Action::PluginCategoryDialogOpen(
                        crate::features::plugins::CategoryDialogState {
                            mode: CategoryDialogMode::Create {
                                parent: Some(Some(category_id_for_new.clone())),
                            },
                        },
                    ),
                );
            }) as MenuHandler),
        ))
        .child(menu_item(
            tokens,
            "plugins-category-add-plugin".to_string(),
            t(language, "plugins.category.addPluginHere").to_string(),
            Some(&icons::PLUS),
            true,
            false,
            Some(Box::new(move |s: &mut AppState, tx: &mut rune::Tx| {
                let target = category_id_for_add.clone();
                dispatch(s, Action::PluginCategorySelect(Some(target.clone())));
                dispatch(s, Action::PluginCloseCategoryMenu);
                open_import_dialog(s, tx, Some(target));
            }) as MenuHandler),
        ))
        .child(menu_separator(tokens))
        .child(menu_item(
            tokens,
            "plugins-category-rename".to_string(),
            t(language, "plugins.category.rename").to_string(),
            Some(&icons::EDIT),
            !is_default,
            false,
            (!is_default).then(|| {
                Box::new(move |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(
                        s,
                        Action::PluginCategoryDialogOpen(
                            crate::features::plugins::CategoryDialogState {
                                mode: CategoryDialogMode::Rename {
                                    category_id: category_id_for_rename.clone(),
                                },
                            },
                        ),
                    );
                }) as MenuHandler
            }),
        ))
        .child(menu_item(
            tokens,
            "plugins-category-delete".to_string(),
            t(language, "plugins.category.delete").to_string(),
            Some(&icons::TRASH),
            !is_default,
            true,
            (!is_default).then(|| {
                Box::new(move |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(
                        s,
                        Action::PluginCategoryDeleteRequested(category_id_for_delete.clone()),
                    );
                }) as MenuHandler
            }),
        ));
    vec![
        scrim("plugins-category-menu-scrim", tokens, |s| {
            dispatch(s, Action::PluginCloseCategoryMenu);
        }),
        menu,
    ]
}

pub(super) fn plugin_menu_overlay(state: &AppState, tokens: AdloTokens) -> Vec<El> {
    let language = state.language;
    let Some(plugin_id) = state.plugins.plugin_menu.as_ref() else {
        return Vec::new();
    };
    let Some(plugin) = state.plugins.plugin(plugin_id) else {
        return Vec::new();
    };
    let status = plugin.status;
    let menu_id = plugin_id.clone();
    let make_status = |key: &'static str,
                       label_key: &'static str,
                       glyph: &'static rune::Icon,
                       target: PluginStatus,
                       enabled: bool| {
        let id = menu_id.clone();
        menu_item(
            tokens,
            format!("plugins-plugin-menu-{key}"),
            t(language, label_key).to_string(),
            Some(glyph),
            enabled,
            false,
            enabled.then(|| {
                Box::new(move |s: &mut AppState, _tx: &mut rune::Tx| {
                    dispatch(&mut *s, Action::PluginClosePluginMenu);
                    dispatch(&mut *s, Action::PluginSelect(id.clone()));
                    dispatch(
                        &mut *s,
                        Action::PluginSetStatus {
                            id: id.clone(),
                            status: target,
                        },
                    );
                }) as MenuHandler
            }),
        )
    };
    let id_copy = menu_id.clone();
    let id_clear = menu_id.clone();
    let id_uninstall = menu_id.clone();
    let menu = col()
        .key("plugins-plugin-menu")
        .role("menu")
        .label(t(language, "plugins.moreActions").to_string())
        .anchored(
            format!("plugin-row-{plugin_id}"),
            rune::Side::Bottom,
            rune::Align::End,
            2.0,
        )
        .w(196.0)
        .padding(4.0)
        .gap(0.0)
        .radius(6.0)
        .fill(tokens.card)
        .border(1.0, tokens.border)
        .shadow(10.0, 15.0, rune::Color::BLACK.alpha(0.35))
        .child(make_status(
            "enable",
            "plugins.action.enable",
            &icons::POWER,
            PluginStatus::Enabled,
            status != PluginStatus::Enabled,
        ))
        .child(make_status(
            "stop",
            "plugins.action.stop",
            &icons::PANEL_LEFT,
            PluginStatus::Stopped,
            status != PluginStatus::Stopped,
        ))
        .child(make_status(
            "disable",
            "plugins.action.disable",
            &icons::CLOSE,
            PluginStatus::Disabled,
            status != PluginStatus::Disabled,
        ))
        .child(menu_separator(tokens))
        .child(menu_item(
            tokens,
            "plugins-plugin-menu-copy-id".to_string(),
            t(language, "plugins.action.copyId").to_string(),
            Some(&icons::CLIPBOARD),
            true,
            false,
            Some(Box::new(move |s: &mut AppState, tx: &mut rune::Tx| {
                dispatch(s, Action::PluginClosePluginMenu);
                tx.copy(id_copy.clone());
                s.push_toast(
                    crate::app::state::ToastKind::Info,
                    t(s.language, "plugins.action.idCopied").to_string(),
                );
            }) as MenuHandler),
        ))
        .child(menu_separator(tokens))
        .child(menu_item(
            tokens,
            "plugins-plugin-menu-clear-data".to_string(),
            t(language, "plugins.clearData").to_string(),
            Some(&icons::REFRESH),
            true,
            false,
            Some(Box::new(move |s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(&mut *s, Action::PluginClosePluginMenu);
                dispatch(&mut *s, Action::PluginSelect(id_clear.clone()));
                dispatch(&mut *s, Action::PluginClearDataRequested(id_clear.clone()));
            }) as MenuHandler),
        ))
        .child(menu_item(
            tokens,
            "plugins-plugin-menu-uninstall".to_string(),
            t(language, "plugins.uninstall").to_string(),
            Some(&icons::TRASH),
            true,
            true,
            Some(Box::new(move |s: &mut AppState, _tx: &mut rune::Tx| {
                dispatch(&mut *s, Action::PluginClosePluginMenu);
                dispatch(&mut *s, Action::PluginSelect(id_uninstall.clone()));
                dispatch(
                    &mut *s,
                    Action::PluginUninstallRequested(id_uninstall.clone()),
                );
            }) as MenuHandler),
        ));
    vec![
        scrim("plugins-plugin-menu-scrim", tokens, |s| {
            dispatch(s, Action::PluginClosePluginMenu);
        }),
        menu,
    ]
}

pub(super) fn category_dialog_overlay(state: &AppState, tokens: AdloTokens) -> Vec<El> {
    let language = state.language;
    let Some(dialog) = state.plugins.category_dialog.as_ref() else {
        return Vec::new();
    };
    let title = t(
        language,
        match &dialog.mode {
            CategoryDialogMode::Create { .. } => "plugins.category.new",
            CategoryDialogMode::Rename { .. } => "plugins.category.rename",
        },
    )
    .to_string();
    let input = text_input(
        &state.plugins.category_dialog_input,
        TextStyle::new(12.0, 400.0),
    )
    .key("plugins-category-dialog-input")
    .label(title.clone())
    .w_full()
    .h(32.0)
    .min_h(32.0)
    .px(8.0)
    .radius(4.0)
    .fill(tokens.bg)
    .border(1.0, tokens.border)
    .color(tokens.text)
    .placeholder(
        t(language, "plugins.category.namePlaceholder"),
        tokens.text_muted,
    )
    .on_edit(|s: &mut AppState| &mut s.plugins.category_dialog_input)
    .on_submit(|s: &mut AppState, _tx: &mut rune::Tx| {
        dispatch(s, Action::PluginCategoryDialogSubmit);
    })
    .on_input_key(
        |s: &mut AppState, event: &rune::KeyEvent, _tx: &mut rune::Tx| {
            if event.key == rune::Key::Escape {
                dispatch(s, Action::PluginCategoryDialogCancel);
                true
            } else {
                false
            }
        },
    )
    .on_mount(|_s: &mut AppState, tx: &mut rune::Tx| {
        tx.focus("plugins-category-dialog-input", true);
    });
    let panel = col()
        .key("plugins-category-dialog")
        .role("dialog")
        .label(title.clone())
        .a11y_modal()
        .anchored(
            "plugins-toolbar",
            rune::Side::Bottom,
            rune::Align::Center,
            8.0,
        )
        .w(320.0)
        .padding(14.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(12.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .child(txt(title, tokens.text, 13.0, 600.0))
        .child(input)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .justify_end()
                .child(button_sm::<AppState>(
                    tokens,
                    "plugins-category-dialog-cancel",
                    t(language, "common.cancel"),
                    false,
                    true,
                    |s| dispatch(s, Action::PluginCategoryDialogCancel),
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "plugins-category-dialog-confirm",
                    t(language, "common.confirm"),
                    true,
                    true,
                    |s| dispatch(s, Action::PluginCategoryDialogSubmit),
                )),
        );
    vec![
        scrim("plugins-category-dialog-scrim", tokens, |s| {
            dispatch(s, Action::PluginCategoryDialogCancel);
        }),
        panel,
    ]
}

pub(super) fn delete_confirm_overlay(state: &AppState, tokens: AdloTokens) -> Vec<El> {
    let language = state.language;
    let Some(category_id) = state.plugins.pending_delete_category.as_ref() else {
        return Vec::new();
    };
    let name = state
        .plugins
        .categories
        .iter()
        .find(|category| &category.id == category_id)
        .map(|category| category.name.clone())
        .unwrap_or_else(|| category_id.clone());
    let affected = plugin_category_cascade_ids(&state.plugins.categories, category_id).len();
    let title = t(language, "plugins.category.deleteConfirmTitle").to_string();
    let panel = col()
        .key("plugins-category-delete-confirm")
        .role("alertdialog")
        .label(title.clone())
        .a11y_modal()
        .anchored(
            "plugins-toolbar",
            rune::Side::Bottom,
            rune::Align::Center,
            8.0,
        )
        .w(340.0)
        .padding(14.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(12.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .child(txt(title, tokens.text, 13.0, 600.0))
        .child(
            txt(
                t(language, "plugins.category.deleteConfirmMessage"),
                tokens.text_secondary,
                12.0,
                400.0,
            )
            .wrap(),
        )
        .child(
            txt(
                format!(
                    "{} · {}",
                    name,
                    crate::i18n::format_t(
                        language,
                        "plugins.category.deleteAffected",
                        &[("count", &affected.to_string())],
                    )
                ),
                tokens.text,
                12.0,
                600.0,
            )
            .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .justify_end()
                .child(button_sm::<AppState>(
                    tokens,
                    "plugins-category-delete-cancel",
                    t(language, "common.cancel"),
                    false,
                    true,
                    |s| dispatch(s, Action::PluginCategoryDeleteCancelled),
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "plugins-category-delete-confirm-button",
                    t(language, "plugins.category.delete"),
                    true,
                    true,
                    |s| dispatch(s, Action::PluginCategoryDeleteConfirmed),
                )),
        );
    let _ = name;
    vec![
        scrim("plugins-category-delete-scrim", tokens, |s| {
            dispatch(s, Action::PluginCategoryDeleteCancelled);
        }),
        panel,
    ]
}

pub(super) fn restore_confirm_overlay(state: &AppState, tokens: AdloTokens) -> Vec<El> {
    let language = state.language;
    let Some(plugin_id) = state.plugins.confirm_restore.as_ref() else {
        return Vec::new();
    };
    let Some(entry) = state
        .plugins
        .tombstones()
        .into_iter()
        .find(|entry| &entry.id == plugin_id)
        .cloned()
    else {
        return Vec::new();
    };
    let title = t(language, "plugins.restoreConfirm.title").to_string();
    let panel = col()
        .key("plugins-restore-confirm")
        .role("alertdialog")
        .label(title.clone())
        .a11y_modal()
        .anchored(
            "plugins-toolbar",
            rune::Side::Bottom,
            rune::Align::Center,
            8.0,
        )
        .w(340.0)
        .padding(14.0)
        .gap(10.0)
        .radius(8.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .shadow(12.0, 24.0, rune::Color::BLACK.alpha(0.35))
        .child(txt(title, tokens.text, 13.0, 600.0))
        .child(
            txt(
                t(language, "plugins.restoreConfirm.message"),
                tokens.text_secondary,
                12.0,
                400.0,
            )
            .wrap(),
        )
        .child(
            txt(
                format!("{} · v{}", entry.name, entry.version),
                tokens.text,
                12.0,
                600.0,
            )
            .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .justify_end()
                .child(button_sm::<AppState>(
                    tokens,
                    "plugins-restore-cancel",
                    t(language, "common.cancel"),
                    false,
                    true,
                    |s| dispatch(s, Action::PluginRestoreCancelled),
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "plugins-restore-confirm-button",
                    t(language, "plugins.action.restoreShort"),
                    true,
                    true,
                    |s| dispatch(s, Action::PluginRestoreConfirmed),
                )),
        );
    vec![
        scrim("plugins-restore-scrim", tokens, |s| {
            dispatch(s, Action::PluginRestoreCancelled);
        }),
        panel,
    ]
}

pub(super) fn drag_ghost_overlay(state: &AppState, tokens: AdloTokens) -> Option<El> {
    let drag = state.plugins.drag.as_ref()?;
    if !drag.active {
        return None;
    }
    let pointer = drag.pointer;
    Some(
        row()
            .key("plugins-drag-ghost")
            .role("status")
            .label(drag.payload.id.clone())
            .anchored_rect(
                [pointer[0] + 8.0, pointer[1] + 8.0, 0.0, 0.0],
                rune::Side::Bottom,
                rune::Align::Start,
                0.0,
            )
            .px(8.0)
            .py(4.0)
            .radius(4.0)
            .fill(tokens.card)
            .border(1.0, tokens.border)
            .shadow(6.0, 12.0, rune::Color::BLACK.alpha(0.3))
            .child(txt(drag.payload.id.clone(), tokens.text, 11.0, 500.0)),
    )
}
