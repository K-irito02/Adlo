use super::*;

pub(super) fn sandbox_section(
    state: &AppState,
    tokens: AdloTokens,
    plugin: &PluginSummary,
) -> Option<El> {
    let language = state.language;
    let entry = plugin.panel_entry.as_ref()?;
    let granted = plugin
        .grants
        .iter()
        .any(|grant| grant == CAPABILITY_PANEL_UI);
    if plugin.status == PluginStatus::Enabled && granted {
        let plugin_id = plugin.id.clone();
        let ready = t(language, "plugins.panelReady");
        return Some(
            col()
                .key("plugin-sandbox")
                .w_full()
                .gap(6.0)
                .child(section_title(tokens, t(language, "plugins.surface")))
                .child(
                    row()
                        .key("plugin-sandbox-ready")
                        .role("status")
                        .label(ready.to_string())
                        .w_full()
                        .padding(8.0)
                        .gap(6.0)
                        .items_center()
                        .radius(4.0)
                        .fill(tokens.success_soft)
                        .border(1.0, tokens.success)
                        .child(icon(&icons::GLOBE, 14.0).color(tokens.success))
                        .child(
                            txt(ready, tokens.success, 11.0, 500.0)
                                .grow(1.0)
                                .min_w(0.0)
                                .wrap(),
                        ),
                )
                .child(text_button(
                    tokens,
                    "plugin-panel-open",
                    t(language, "plugins.panelOpen"),
                    false,
                    true,
                    move |s: &mut AppState| dispatch(s, Action::PluginOpenPanel(plugin_id.clone())),
                ))
                .child(meta_row(
                    tokens,
                    "plugin-sandbox-entry",
                    t(language, "plugins.surfaceEntry"),
                    entry.clone(),
                )),
        );
    }
    let unavailable = t(language, "plugins.sandboxUnavailable");
    let mut state_note = None;
    if plugin.status == PluginStatus::Disabled {
        state_note = Some(t(language, "plugins.sandboxDisabled"));
    } else if !granted {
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
