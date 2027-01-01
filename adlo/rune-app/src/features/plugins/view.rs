//! R7a right-panel Plugins tool: toolbar, grouped plugin navigator, detail
//! view with lifecycle/grants/storage/uninstall actions, built-in tombstones
//! and a truthful unavailable placeholder for the web sandbox surface (R5).

use adlo_protocol::{Language, PluginBuiltin, PluginStatus, PluginSummary};
use rune::{El, FileDialogOptions, ScrollSpec, col, el, icon, row};

use crate::app::state::{AppState, ToolId};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::features::plugins::{
    CAPABILITY_PANEL_UI, DEFAULT_PLUGIN_CATEGORY, capability_description_key, capability_label_key,
    status_label_key,
};
use crate::i18n::{format_t, t};
use crate::icons;
use crate::kit::widgets::{Tone, badge, button_sm, hint, section_title, txt};

fn open_import_dialog(state: &mut AppState, tx: &mut rune::Tx) {
    let title = t(state.language, "plugins.importTitle").to_string();
    tx.open_folder(
        FileDialogOptions {
            title,
            ..Default::default()
        },
        |state: &mut AppState, result: rune::FileDialogResult, _tx: &mut rune::Tx| match result {
            Ok(Some(path)) => dispatch(
                state,
                Action::PluginImport(path.to_string_lossy().into_owned()),
            ),
            Ok(None) => {}
            Err(error) => dispatch(state, Action::PluginImportFailed(error.to_string())),
        },
    );
}

fn toolbar_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static rune::Icon,
    label: &str,
    active: bool,
    enabled: bool,
    handler: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    let button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .size(28.0, 28.0)
        .items_center()
        .justify_center()
        .radius(4.0)
        .fill(if active {
            tokens.accent_soft
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(glyph, 14.0).color(if !enabled {
            tokens.text_muted
        } else if active {
            tokens.accent
        } else {
            tokens.text_secondary
        }));
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

fn text_button(
    tokens: AdloTokens,
    key: &str,
    label: &str,
    danger: bool,
    enabled: bool,
    handler: impl Fn(&mut AppState) + 'static,
) -> El {
    let fill = if danger {
        tokens.danger_soft
    } else {
        tokens.surface
    };
    let border = if danger { tokens.danger } else { tokens.border };
    let color = if !enabled {
        tokens.text_muted
    } else if danger {
        tokens.danger
    } else {
        tokens.text
    };
    let button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .h(30.0)
        .min_h(30.0)
        .px(10.0)
        .items_center()
        .justify_center()
        .radius(4.0)
        .fill(fill)
        .border(1.0, border)
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(txt(label, color, 12.0, 500.0));
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

fn toolbar(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let online = state.base_url.is_some();
    let navigator_label = t(language, "plugins.navigatorToggle");
    let import_label = t(language, "plugins.import");
    let refresh_label = t(language, "plugins.refresh");
    row()
        .key("plugins-toolbar")
        .role("toolbar")
        .label(t(language, "tool.plugins").to_string())
        .w_full()
        .h(40.0)
        .min_h(40.0)
        .padding(8.0)
        .gap(4.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(toolbar_button(
            tokens,
            "plugins-nav-toggle",
            &icons::PANEL_LEFT,
            navigator_label,
            !state.plugins.navigator_collapsed,
            true,
            |s, _tx| dispatch(s, Action::PluginNavigatorToggle),
        ))
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(icon(&icons::PLUG, 15.0).color(tokens.text_secondary))
                .child(txt(t(language, "tool.plugins"), tokens.text, 12.0, 600.0)),
        )
        .child(el().grow(1.0))
        .child(toolbar_button(
            tokens,
            "plugin-import",
            &icons::PLUS,
            import_label,
            false,
            online && !state.plugins.import_pending,
            open_import_dialog,
        ))
        .child(toolbar_button(
            tokens,
            "plugin-refresh",
            &icons::REFRESH,
            refresh_label,
            false,
            online,
            |s, _tx| dispatch(s, Action::PluginRefresh),
        ))
}

fn plugin_row(state: &AppState, tokens: AdloTokens, plugin: &PluginSummary) -> El {
    let selected = state.plugins.selected.as_deref() == Some(plugin.id.as_str());
    let status_color = match plugin.status {
        PluginStatus::Enabled => tokens.success,
        PluginStatus::Stopped => tokens.warning,
        PluginStatus::Disabled => tokens.text_muted,
    };
    let id = plugin.id.clone();
    let mut element = row()
        .key(format!("plugin-row-{}", plugin.id))
        .role("button")
        .label(plugin.name.clone())
        .help(format!("{} · v{}", plugin.id, plugin.version))
        .focusable(true)
        .w_full()
        .h(36.0)
        .min_h(36.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .fill(if selected {
            tokens.accent_soft
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed);
    if let Some(pixels) = state.plugins.icons.get(&plugin.id) {
        element = element.child(
            el().size(18.0, 18.0)
                .radius(3.0)
                .pixels_fit(pixels, rune::SurfaceFit::Fit),
        );
    } else {
        element = element.child(icon(&icons::PLUG, 14.0).color(if selected {
            tokens.accent
        } else {
            tokens.text_secondary
        }));
    }
    element
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    txt(
                        plugin.name.clone(),
                        if selected {
                            tokens.text
                        } else {
                            tokens.text_secondary
                        },
                        12.0,
                        if selected { 600.0 } else { 400.0 },
                    )
                    .truncate(),
                )
                .child(
                    txt(
                        format!("v{}", plugin.version),
                        tokens.text_muted,
                        10.0,
                        400.0,
                    )
                    .truncate(),
                ),
        )
        .child(el().size(6.0, 6.0).radius(3.0).fill(status_color))
        .on_press(move |s: &mut AppState| dispatch(s, Action::PluginSelect(id.clone())))
}

fn tombstone_row(state: &AppState, tokens: AdloTokens, entry: &PluginBuiltin) -> El {
    let language = state.language;
    let selected = state.plugins.selected.as_deref() == Some(entry.id.as_str());
    let id = entry.id.clone();
    row()
        .key(format!("plugin-tombstone-{}", entry.id))
        .role("button")
        .label(entry.name.clone())
        .help(format!(
            "{} · {}",
            entry.id,
            t(language, "plugins.status.uninstalled")
        ))
        .focusable(true)
        .w_full()
        .h(34.0)
        .min_h(34.0)
        .px(8.0)
        .gap(6.0)
        .items_center()
        .fill(if selected {
            tokens.accent_soft
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(icon(&icons::TRASH, 13.0).color(tokens.text_muted))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    txt(
                        entry.name.clone(),
                        if selected {
                            tokens.text
                        } else {
                            tokens.text_muted
                        },
                        11.0,
                        400.0,
                    )
                    .truncate(),
                )
                .child(
                    txt(
                        t(language, "plugins.status.uninstalled"),
                        tokens.text_muted,
                        10.0,
                        400.0,
                    )
                    .truncate(),
                ),
        )
        .on_press(move |s: &mut AppState| dispatch(s, Action::PluginSelect(id.clone())))
}

fn navigator(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let mut list = col()
        .key("plugins-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0)
        .scroll(ScrollSpec::default());
    for (category, plugins) in state.plugins.grouped_plugins() {
        let default_group = category == DEFAULT_PLUGIN_CATEGORY;
        let group_key = if default_group {
            "plugins-group-default".to_string()
        } else {
            format!("plugins-group-{category}")
        };
        let label = if default_group {
            t(language, "plugins.category.default").to_string()
        } else {
            category.clone()
        };
        let mut group = col().key(group_key).w_full().gap(0.0);
        group = group.child(
            row()
                .key(format!("{}-header", group_key_for_header(&category)))
                .w_full()
                .h(24.0)
                .min_h(24.0)
                .px(8.0)
                .items_center()
                .child(txt(label, tokens.text_secondary, 10.0, 600.0).truncate()),
        );
        for plugin in plugins {
            group = group.child(plugin_row(state, tokens, plugin));
        }
        list = list.child(group);
    }
    let tombstones = state.plugins.tombstones();
    if !tombstones.is_empty() {
        let mut group = col().key("plugins-group-tombstones").w_full().gap(0.0);
        group = group.child(
            row()
                .key("plugins-group-tombstones-header")
                .w_full()
                .h(24.0)
                .min_h(24.0)
                .px(8.0)
                .items_center()
                .child(
                    txt(
                        t(language, "plugins.group.builtinTombstones"),
                        tokens.text_secondary,
                        10.0,
                        600.0,
                    )
                    .truncate(),
                ),
        );
        for entry in tombstones {
            group = group.child(tombstone_row(state, tokens, entry));
        }
        list = list.child(group);
    }
    col()
        .key("plugins-navigator")
        .w(176.0)
        .h_full()
        .min_h(0.0)
        .gap(0.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(
            row()
                .key("plugins-navigator-header")
                .w_full()
                .h(32.0)
                .min_h(32.0)
                .px(8.0)
                .gap(4.0)
                .items_center()
                .child(
                    txt(
                        t(language, "plugins.navigatorTitle"),
                        tokens.text,
                        12.0,
                        600.0,
                    )
                    .grow(1.0)
                    .truncate(),
                )
                .child(
                    txt(
                        state.plugins.plugins.len().to_string(),
                        tokens.text_muted,
                        11.0,
                        400.0,
                    )
                    .key("plugins-count"),
                ),
        )
        .child(list)
}

fn group_key_for_header(category: &str) -> String {
    if category == DEFAULT_PLUGIN_CATEGORY {
        "plugins-group-default".to_string()
    } else {
        format!("plugins-group-{category}")
    }
}

fn icon_tile(state: &AppState, tokens: AdloTokens, plugin: &PluginSummary) -> El {
    let language = state.language;
    if let Some(pixels) = state.plugins.icons.get(&plugin.id) {
        el().key("plugin-icon")
            .size(40.0, 40.0)
            .radius(6.0)
            .pixels_fit(pixels, rune::SurfaceFit::Fit)
    } else {
        row()
            .key("plugin-icon-fallback")
            .role("img")
            .label(t(language, "plugins.icon").to_string())
            .size(40.0, 40.0)
            .items_center()
            .justify_center()
            .radius(6.0)
            .fill(tokens.accent_soft)
            .border(1.0, tokens.border)
            .child(icon(&icons::PLUG, 20.0).color(tokens.accent))
    }
}

fn status_tone(status: PluginStatus) -> Tone {
    match status {
        PluginStatus::Enabled => Tone::Success,
        PluginStatus::Stopped => Tone::Warning,
        PluginStatus::Disabled => Tone::Neutral,
    }
}

fn meta_row(tokens: AdloTokens, key: &str, label: &str, value: String) -> El {
    row()
        .key(key)
        .w_full()
        .gap(6.0)
        .items_center()
        .child(txt(format!("{label}:"), tokens.text_muted, 11.0, 500.0))
        .child(
            txt(value, tokens.text_secondary, 11.0, 400.0)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
}

fn lifecycle_section(state: &AppState, tokens: AdloTokens, plugin: &PluginSummary) -> El {
    let language = state.language;
    let pending = state.plugins.pending("status");
    let mut control = row()
        .key("plugin-status-control")
        .role("radiogroup")
        .label(t(language, "plugins.lifecycle").to_string())
        .gap(4.0)
        .items_center();
    for status in [
        PluginStatus::Enabled,
        PluginStatus::Stopped,
        PluginStatus::Disabled,
    ] {
        let active = plugin.status == status;
        let label = t(language, status_label_key(status)).to_string();
        let id = plugin.id.clone();
        let (fill, text_color, border) = if active {
            match status {
                PluginStatus::Enabled => (tokens.success_soft, tokens.success, tokens.success),
                PluginStatus::Stopped => (tokens.warning_soft, tokens.warning, tokens.warning),
                PluginStatus::Disabled => (tokens.accent_soft, tokens.accent, tokens.accent),
            }
        } else {
            (tokens.surface, tokens.text_secondary, tokens.border)
        };
        let button = row()
            .key(format!("plugin-status-{}", status.as_str()))
            .role("radio")
            .label(label.clone())
            .a11y_selected(active)
            .checked(active)
            .focusable(!pending)
            .disabled(pending)
            .h(28.0)
            .min_h(28.0)
            .px(10.0)
            .items_center()
            .justify_center()
            .radius(4.0)
            .fill(fill)
            .border(1.0, border)
            .hover_fill(tokens.hover)
            .press_fill(tokens.pressed)
            .child(txt(
                label,
                text_color,
                11.0,
                if active { 600.0 } else { 400.0 },
            ));
        let button = if pending {
            button
        } else {
            button.on_press(move |s: &mut AppState| {
                dispatch(
                    s,
                    Action::PluginSetStatus {
                        id: id.clone(),
                        status,
                    },
                )
            })
        };
        control = control.child(button);
    }
    let mut section = col()
        .key("plugin-lifecycle")
        .w_full()
        .gap(6.0)
        .child(section_title(tokens, t(language, "plugins.lifecycle")))
        .child(control);
    if pending {
        section = section.child(
            txt(
                t(language, "plugins.statusPending"),
                tokens.text_muted,
                11.0,
                400.0,
            )
            .key("plugin-status-pending"),
        );
    }
    section
}

fn switch_track(tokens: AdloTokens, checked: bool) -> El {
    if checked {
        row()
            .w(34.0)
            .h(18.0)
            .min_w(34.0)
            .padding(2.0)
            .items_center()
            .justify_end()
            .radius(9.0)
            .fill(tokens.accent)
            .child(el().size(14.0, 14.0).radius(7.0).fill(tokens.on_accent))
    } else {
        row()
            .w(34.0)
            .h(18.0)
            .min_w(34.0)
            .padding(2.0)
            .items_center()
            .justify_start()
            .radius(9.0)
            .fill(tokens.border_strong)
            .child(el().size(14.0, 14.0).radius(7.0).fill(tokens.surface))
    }
}

fn grant_switch(
    state: &AppState,
    tokens: AdloTokens,
    plugin: &PluginSummary,
    capability: &str,
) -> El {
    let language = state.language;
    let granted = plugin.grants.iter().any(|grant| grant == capability);
    let pending = state.plugins.pending("grants");
    let label = t(language, capability_label_key(capability)).to_string();
    let description = t(language, capability_description_key(capability)).to_string();
    let grants: Vec<String> = plugin
        .capabilities
        .iter()
        .filter(|declared| {
            if declared.as_str() == capability {
                !granted
            } else {
                plugin.grants.iter().any(|grant| grant == *declared)
            }
        })
        .cloned()
        .collect();
    let id = plugin.id.clone();
    let element = row()
        .key(format!("plugin-grant-{}", capability))
        .role("switch")
        .label(format!("{label}: {description}"))
        .checked(granted)
        .focusable(!pending)
        .disabled(pending)
        .w_full()
        .padding(8.0)
        .gap(8.0)
        .items_center()
        .radius(4.0)
        .fill(if granted {
            tokens.accent_soft
        } else {
            tokens.surface
        })
        .border(
            1.0,
            if granted {
                tokens.accent
            } else {
                tokens.border
            },
        )
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .child(switch_track(tokens, granted))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(txt(label, tokens.text, 12.0, 500.0))
                .child(txt(description, tokens.text_secondary, 11.0, 400.0).wrap()),
        );
    if pending {
        element
    } else {
        element.on_press(move |s: &mut AppState| {
            dispatch(
                s,
                Action::PluginSetGrants {
                    id: id.clone(),
                    grants: grants.clone(),
                },
            )
        })
    }
}

fn capabilities_section(state: &AppState, tokens: AdloTokens, plugin: &PluginSummary) -> El {
    let language = state.language;
    let mut section = col()
        .key("plugin-capabilities")
        .w_full()
        .gap(6.0)
        .child(section_title(tokens, t(language, "plugins.capabilities")));
    if plugin.capabilities.is_empty() {
        section = section.child(hint(tokens, t(language, "plugins.noCapabilities")));
    } else {
        if state.plugins.pending("grants") {
            section = section.child(
                txt(
                    t(language, "plugins.grantsPending"),
                    tokens.text_muted,
                    11.0,
                    400.0,
                )
                .key("plugin-grants-pending"),
            );
        }
        for capability in &plugin.capabilities {
            section = section.child(grant_switch(state, tokens, plugin, capability));
        }
    }
    section
}

fn sandbox_section(state: &AppState, tokens: AdloTokens, plugin: &PluginSummary) -> Option<El> {
    let language = state.language;
    let entry = plugin.panel_entry.as_ref()?;
    let unavailable = t(language, "plugins.sandboxUnavailable");
    let mut state_note = None;
    if plugin.status == PluginStatus::Disabled {
        state_note = Some(t(language, "plugins.sandboxDisabled"));
    } else if !plugin
        .grants
        .iter()
        .any(|grant| grant == CAPABILITY_PANEL_UI)
    {
        state_note = Some(t(language, "plugins.sandboxUngranted"));
    }
    let mut section = col()
        .key("plugin-sandbox")
        .w_full()
        .gap(6.0)
        .child(section_title(tokens, t(language, "plugins.surface")))
        .child(
            row()
                .key("plugin-sandbox-unavailable")
                .role("status")
                .label(unavailable.to_string())
                .w_full()
                .padding(8.0)
                .gap(6.0)
                .items_center()
                .radius(4.0)
                .fill(tokens.warning_soft)
                .border(1.0, tokens.warning)
                .child(icon(&icons::GLOBE, 14.0).color(tokens.warning))
                .child(
                    txt(unavailable, tokens.warning, 11.0, 500.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                ),
        );
    if let Some(note) = state_note {
        section = section.child(hint(tokens, note));
    }
    section = section.child(meta_row(
        tokens,
        "plugin-sandbox-entry",
        t(language, "plugins.surfaceEntry"),
        entry.clone(),
    ));
    Some(section)
}

fn storage_section(state: &AppState, tokens: AdloTokens, plugin: &PluginSummary) -> El {
    let language = state.language;
    let pending = state.plugins.pending("storage-clear");
    let confirming = state.plugins.confirm_clear.as_deref() == Some(plugin.id.as_str());
    let mut section = col()
        .key("plugin-storage")
        .w_full()
        .gap(6.0)
        .child(section_title(tokens, t(language, "plugins.data")))
        .child(hint(tokens, t(language, "plugins.dataHint")));
    if confirming {
        section = section.child(
            col()
                .key("plugin-storage-clear-confirm")
                .role("alertdialog")
                .label(t(language, "plugins.clearConfirm").to_string())
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(6.0)
                .fill(tokens.warning_soft)
                .border(1.0, tokens.warning)
                .child(
                    txt(
                        t(language, "plugins.clearConfirm"),
                        tokens.text,
                        12.0,
                        400.0,
                    )
                    .wrap(),
                )
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(button_sm::<AppState>(
                            tokens,
                            "plugin-storage-clear-cancel",
                            t(language, "common.cancel"),
                            false,
                            true,
                            |s| dispatch(s, Action::PluginClearDataCancelled),
                        ))
                        .child(button_sm::<AppState>(
                            tokens,
                            "plugin-storage-clear-confirm-button",
                            t(language, "plugins.clearConfirmAction"),
                            true,
                            true,
                            |s| dispatch(s, Action::PluginClearDataConfirmed),
                        )),
                ),
        );
    } else {
        let request_id = plugin.id.clone();
        section = section.child(text_button(
            tokens,
            "plugin-storage-clear",
            t(language, "plugins.clearData"),
            false,
            !pending && state.base_url.is_some(),
            move |s| {
                dispatch(s, Action::PluginClearDataRequested(request_id.clone()));
            },
        ));
    }
    if pending {
        section = section.child(
            txt(
                t(language, "plugins.clearPending"),
                tokens.text_muted,
                11.0,
                400.0,
            )
            .key("plugin-storage-clear-pending"),
        );
    }
    section
}

fn uninstall_section(state: &AppState, tokens: AdloTokens, plugin: &PluginSummary) -> El {
    let language = state.language;
    let pending = state.plugins.pending("uninstall");
    let confirming = state.plugins.confirm_uninstall.as_deref() == Some(plugin.id.as_str());
    let mut section = col()
        .key("plugin-uninstall-section")
        .w_full()
        .gap(6.0)
        .child(section_title(tokens, t(language, "plugins.uninstall")))
        .child(hint(tokens, t(language, "plugins.uninstallHint")));
    if confirming {
        section = section.child(
            col()
                .key("plugin-uninstall-confirm")
                .role("alertdialog")
                .label(t(language, "plugins.uninstallConfirm").replace("{name}", &plugin.name))
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(6.0)
                .fill(tokens.danger_soft)
                .border(1.0, tokens.danger)
                .child(
                    txt(
                        format_t(
                            language,
                            "plugins.uninstallConfirm",
                            &[("name", plugin.name.as_str())],
                        ),
                        tokens.text,
                        12.0,
                        400.0,
                    )
                    .wrap(),
                )
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(button_sm::<AppState>(
                            tokens,
                            "plugin-uninstall-cancel",
                            t(language, "common.cancel"),
                            false,
                            true,
                            |s| dispatch(s, Action::PluginUninstallCancelled),
                        ))
                        .child(text_button(
                            tokens,
                            "plugin-uninstall-confirm-button",
                            t(language, "plugins.uninstallConfirmAction"),
                            true,
                            true,
                            |s| dispatch(s, Action::PluginUninstallConfirmed),
                        )),
                ),
        );
    } else {
        let request_id = plugin.id.clone();
        section = section.child(text_button(
            tokens,
            "plugin-uninstall",
            t(language, "plugins.uninstall"),
            true,
            !pending && state.base_url.is_some(),
            move |s| {
                dispatch(s, Action::PluginUninstallRequested(request_id.clone()));
            },
        ));
    }
    if pending {
        section = section.child(
            txt(
                t(language, "plugins.uninstallPending"),
                tokens.text_muted,
                11.0,
                400.0,
            )
            .key("plugin-uninstall-pending"),
        );
    }
    section
}

fn action_error(state: &AppState, tokens: AdloTokens) -> Option<El> {
    let error = state.plugins.action_error.as_ref()?;
    Some(
        row()
            .key("plugins-action-error")
            .role("alert")
            .w_full()
            .padding(8.0)
            .radius(4.0)
            .fill(tokens.danger_soft)
            .border(1.0, tokens.danger)
            .child(txt(error.clone(), tokens.danger, 11.0, 400.0).wrap()),
    )
}

fn installed_detail(state: &AppState, tokens: AdloTokens, plugin: &PluginSummary) -> El {
    let language = state.language;
    let status_label = t(language, status_label_key(plugin.status));
    let description = plugin
        .description
        .clone()
        .unwrap_or_else(|| t(language, "plugins.noDescription").to_string());
    let author = plugin
        .author
        .clone()
        .unwrap_or_else(|| t(language, "plugins.unknownAuthor").to_string());
    let mut header = row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(icon_tile(state, tokens, plugin))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    txt(plugin.name.clone(), tokens.text, 14.0, 600.0)
                        .key("plugin-detail-name")
                        .truncate(),
                )
                .child(
                    txt(plugin.id.clone(), tokens.text_muted, 11.0, 400.0)
                        .key("plugin-detail-id")
                        .truncate(),
                ),
        )
        .child(badge(
            tokens,
            "plugin-detail-status",
            status_label.to_string(),
            status_tone(plugin.status),
        ));
    if plugin.builtin {
        header = header.child(badge(
            tokens,
            "plugin-detail-builtin",
            t(language, "plugins.builtin").to_string(),
            Tone::Accent,
        ));
    }
    let mut content = col()
        .key("plugin-detail")
        .role("region")
        .label(plugin.name.clone())
        .w_full()
        .padding(12.0)
        .gap(12.0)
        .child(header)
        .child(
            txt(description, tokens.text_secondary, 12.0, 400.0)
                .key("plugin-detail-description")
                .wrap(),
        )
        .child(
            col()
                .key("plugin-detail-meta")
                .w_full()
                .gap(4.0)
                .child(meta_row(
                    tokens,
                    "plugin-detail-version",
                    t(language, "plugins.version"),
                    plugin.version.clone(),
                ))
                .child(meta_row(
                    tokens,
                    "plugin-detail-author",
                    t(language, "plugins.author"),
                    author,
                ))
                .child(meta_row(
                    tokens,
                    "plugin-detail-source",
                    t(language, "plugins.sourcePath"),
                    plugin.source_path.clone(),
                ))
                .child(meta_row(
                    tokens,
                    "plugin-detail-installed",
                    t(language, "plugins.installedPath"),
                    plugin.installed_path.clone(),
                )),
        );
    if let Some(error) = action_error(state, tokens) {
        content = content.child(error);
    }
    content = content
        .child(lifecycle_section(state, tokens, plugin))
        .child(capabilities_section(state, tokens, plugin));
    if let Some(section) = sandbox_section(state, tokens, plugin) {
        content = content.child(section);
    }
    content = content
        .child(storage_section(state, tokens, plugin))
        .child(uninstall_section(state, tokens, plugin));
    col()
        .key("plugin-detail-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(content)
}

fn tombstone_detail(state: &AppState, tokens: AdloTokens, entry: &PluginBuiltin) -> El {
    let language = state.language;
    let pending = state.plugins.pending("restore");
    let id = entry.id.clone();
    let mut content = col()
        .key("plugin-detail")
        .role("region")
        .label(entry.name.clone())
        .w_full()
        .padding(12.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(
                    row()
                        .key("plugin-icon-fallback")
                        .size(40.0, 40.0)
                        .items_center()
                        .justify_center()
                        .radius(6.0)
                        .fill(tokens.accent_soft)
                        .border(1.0, tokens.border)
                        .child(icon(&icons::PLUG, 20.0).color(tokens.accent)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            txt(entry.name.clone(), tokens.text, 14.0, 600.0)
                                .key("plugin-detail-name")
                                .truncate(),
                        )
                        .child(
                            txt(entry.id.clone(), tokens.text_muted, 11.0, 400.0)
                                .key("plugin-detail-id")
                                .truncate(),
                        ),
                )
                .child(badge(
                    tokens,
                    "plugin-detail-status",
                    t(language, "plugins.status.uninstalled").to_string(),
                    Tone::Neutral,
                )),
        )
        .child(
            txt(
                t(language, "plugins.tombstoneDescription"),
                tokens.text_secondary,
                12.0,
                400.0,
            )
            .key("plugin-detail-description")
            .wrap(),
        )
        .child(meta_row(
            tokens,
            "plugin-detail-version",
            t(language, "plugins.version"),
            entry.version.clone(),
        ));
    if let Some(error) = action_error(state, tokens) {
        content = content.child(error);
    }
    content = content.child(button_sm::<AppState>(
        tokens,
        "plugin-restore",
        t(language, "plugins.restore"),
        true,
        !pending && state.base_url.is_some(),
        move |s| dispatch(s, Action::PluginRestore(id.clone())),
    ));
    if pending {
        content = content.child(
            txt(
                t(language, "plugins.restorePending"),
                tokens.text_muted,
                11.0,
                400.0,
            )
            .key("plugin-restore-pending"),
        );
    }
    col()
        .key("plugin-detail-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(content)
}

fn surface(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let offline =
        state.plugins.unavailable.is_some() || (state.base_url.is_none() && !state.plugins.loaded);
    if offline {
        let message = state
            .plugins
            .unavailable
            .clone()
            .unwrap_or_else(|| t(language, "plugins.offline").to_string());
        let retry = state.base_url.is_some().then_some("plugins-retry");
        return state_panel_id(
            language,
            tokens,
            "plugins-unavailable",
            "plugins.unavailableTitle",
            message,
            retry,
        );
    }
    if state.plugins.loading && !state.plugins.loaded {
        return state_panel_id(
            language,
            tokens,
            "plugins-loading",
            "plugins.loadingTitle",
            t(language, "plugins.loading").to_string(),
            None,
        );
    }
    if let Some(error) = &state.plugins.error {
        return state_panel_id(
            language,
            tokens,
            "plugins-error",
            "plugins.errorTitle",
            error.clone(),
            Some("plugins-retry"),
        );
    }
    if state.plugins.loaded
        && state.plugins.plugins.is_empty()
        && state.plugins.tombstones().is_empty()
    {
        return state_panel_id(
            language,
            tokens,
            "plugins-empty",
            "plugins.emptyTitle",
            t(language, "plugins.emptyHint").to_string(),
            None,
        );
    }
    if let Some(plugin) = state.plugins.selected_plugin() {
        return installed_detail(state, tokens, plugin);
    }
    if let Some(entry) = state.plugins.selected_tombstone() {
        return tombstone_detail(state, tokens, entry);
    }
    state_panel_id(
        language,
        tokens,
        "plugins-no-selection",
        "tool.plugins",
        t(language, "plugins.noSelection").to_string(),
        None,
    )
}

fn state_panel_id(
    language: Language,
    tokens: AdloTokens,
    key: &'static str,
    title_key: &'static str,
    message: String,
    retry_key: Option<&'static str>,
) -> El {
    let mut panel = col()
        .key(key)
        .role("status")
        .label(t(language, title_key).to_string())
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(16.0)
        .gap(8.0)
        .items_center()
        .justify_center()
        .child(section_title(tokens, t(language, title_key)))
        .child(hint(tokens, message));
    if let Some(key) = retry_key {
        panel = panel.child(button_sm::<AppState>(
            tokens,
            key,
            t(language, "common.retry"),
            false,
            true,
            |s| dispatch(s, Action::PluginRefresh),
        ));
    }
    panel
}

/// Right-panel Plugins tool view.
pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let toolbar_collapsed = state.shell.toolbar_is_collapsed(ToolId::Plugins);
    let mut root = col()
        .key("plugins-panel")
        .role("region")
        .label(t(language, "tool.plugins").to_string())
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(tokens.bg);
    if !toolbar_collapsed {
        root = root.child(toolbar(state, tokens));
    }
    let mut body = row()
        .key("plugins-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(0.0);
    if !state.plugins.navigator_collapsed {
        body = body.child(navigator(state, tokens));
    }
    let mut main = col()
        .key("plugins-main")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0);
    if state.plugins.selected_plugin().is_none()
        && state.plugins.selected_tombstone().is_none()
        && let Some(error) = action_error(state, tokens)
    {
        main = main.child(error);
    }
    main = main.child(surface(state, tokens));
    body = body.child(main);
    root.child(body)
}
