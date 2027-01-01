use super::*;

pub(super) fn open_workspace_dialog(state: &mut AppState, tx: &mut rune::Tx) {
    let title = t(state.language, "workspace.pickFolder").to_string();
    tx.open_folder(
        FileDialogOptions {
            title,
            ..Default::default()
        },
        |state: &mut AppState, result: rune::FileDialogResult, _tx: &mut rune::Tx| match result {
            Ok(Some(path)) => dispatch(
                state,
                Action::WorkspaceOpen(path.to_string_lossy().into_owned()),
            ),
            Ok(None) => {}
            Err(error) => dispatch(state, Action::WorkspaceFailed(error.to_string())),
        },
    );
}

pub(super) fn view_button(
    tokens: AdloTokens,
    key: &str,
    label: &str,
    primary: bool,
    enabled: bool,
    handler: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    let fill = if primary {
        tokens.accent
    } else {
        tokens.surface
    };
    let hover = if primary {
        tokens.accent_hover
    } else {
        tokens.hover
    };
    let press = if primary {
        tokens.accent_hover
    } else {
        tokens.pressed
    };
    let border = if primary {
        tokens.accent
    } else {
        tokens.border
    };
    let color = if !enabled {
        tokens.text_muted
    } else if primary {
        tokens.on_accent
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
        .gap(4.0)
        .items_center()
        .justify_center()
        .radius(4.0)
        .fill(fill)
        .border(1.0, border)
        .hover_fill(hover)
        .press_fill(press)
        .layer_opacity(if enabled { 1.0 } else { 0.45 })
        .child(txt(label.to_string(), color, 12.0, 500.0).truncate());
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn icon_button(
    tokens: AdloTokens,
    key: &str,
    glyph: &'static rune::Icon,
    label: &str,
    active: bool,
    enabled: bool,
    size: f32,
    handler: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    let button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(enabled)
        .disabled(!enabled)
        .size(size, size)
        .items_center()
        .justify_center()
        .radius(2.0)
        .fill(if active {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled { 1.0 } else { 0.4 })
        .checked(active)
        .child(icon(glyph, 14.0).color(tokens.text_secondary));
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

pub(super) fn text_toggle(
    tokens: AdloTokens,
    key: &str,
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
        .w(40.0)
        .min_w(40.0)
        .h(28.0)
        .min_h(28.0)
        .px(8.0)
        .items_center()
        .justify_center()
        .radius(2.0)
        .fill(if active {
            tokens.pressed
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(tokens.hover)
        .press_fill(tokens.pressed)
        .layer_opacity(if enabled { 1.0 } else { 0.4 })
        .checked(active)
        .child(txt(label.to_string(), tokens.text_secondary, 11.0, 500.0));
    if enabled {
        button.on_press(handler)
    } else {
        button
    }
}

pub(super) fn join_full_path(root: &str, relative: &str) -> String {
    if cfg!(windows) {
        format!(
            "{}\\{}",
            root.trim_end_matches(['/', '\\']).replace('/', "\\"),
            relative.replace('/', "\\")
        )
    } else {
        format!(
            "{}/{}",
            root.trim_end_matches('/'),
            relative.trim_start_matches('/')
        )
    }
}

pub(super) fn badge(
    key: String,
    label: String,
    background: rune::Color,
    foreground: rune::Color,
) -> El {
    row()
        .key(key)
        .role("status")
        .label(label.clone())
        .min_w(18.0)
        .h(16.0)
        .px(5.0)
        .items_center()
        .justify_center()
        .radius(8.0)
        .fill(background)
        .child(txt(label, foreground, 10.0, 600.0))
}

pub(super) fn tone_colors(tokens: AdloTokens, tone: &str) -> (rune::Color, rune::Color) {
    match tone {
        "danger" => (tokens.danger_soft, tokens.danger),
        "warning" => (tokens.warning_soft, tokens.warning),
        _ => (tokens.hover, tokens.text_secondary),
    }
}

pub(super) fn change_badge(
    tokens: AdloTokens,
    key: String,
    label: &'static str,
    tone: &'static str,
) -> El {
    let (background, foreground) = tone_colors(tokens, tone);
    badge(key, label.to_string(), background, foreground)
}

pub(super) fn centered(
    tokens: AdloTokens,
    key: &str,
    title: Option<&str>,
    note: Option<&str>,
    action: Option<El>,
) -> El {
    let mut body = col()
        .key(key)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0)
        .padding(16.0)
        .items_center()
        .justify_center();
    if let Some(title) = title {
        body = body.child(
            txt(title.to_string(), tokens.text, 13.0, 600.0)
                .wrap()
                .key(format!("{key}-title")),
        );
    }
    if let Some(note) = note {
        body = body.child(
            txt(note.to_string(), tokens.text_secondary, 12.0, 400.0)
                .wrap()
                .key(format!("{key}-note")),
        );
    }
    if let Some(action) = action {
        body = body.child(action);
    }
    body
}

pub(super) fn error_banner(state: &AppState, tokens: AdloTokens, message: &str) -> El {
    let language = state.language;
    row()
        .key("changes-error-banner")
        .w_full()
        .px(8.0)
        .py(6.0)
        .gap(6.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(
            txt(message.to_string(), tokens.danger, 11.0, 400.0)
                .grow(1.0)
                .wrap(),
        )
        .child(view_button(
            tokens,
            "changes-error-retry",
            t(language, "workspace.retry"),
            false,
            state.base_url.is_some() && state.files.current.is_some(),
            |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::ChangesRefresh),
        ))
}

pub(super) fn git_error_banner(state: &AppState, tokens: AdloTokens, message: &str) -> El {
    let language = state.language;
    row()
        .key("changes-action-error")
        .w_full()
        .px(8.0)
        .py(6.0)
        .gap(6.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], tokens.border_subtle)
        .child(
            txt(
                format!("{}: {message}", t(language, "changes.actionFailed")),
                tokens.danger,
                11.0,
                400.0,
            )
            .grow(1.0)
            .wrap(),
        )
        .child(icon_button(
            tokens,
            "changes-action-error-dismiss",
            &icons::CLOSE,
            t(language, "workspace.close"),
            false,
            true,
            24.0,
            |s: &mut AppState, _tx: &mut rune::Tx| dispatch(s, Action::ChangesGitErrorDismiss),
        ))
}

pub(super) fn mono_txt(value: impl Into<String>, color: rune::Color, size: f32, weight: f32) -> El {
    rune::text(value.into())
        .font(TextStyle::new(size, weight).mono())
        .color(color)
}

pub(super) fn change_kind_key(kind: WorkspaceChangeKind) -> &'static str {
    match kind {
        WorkspaceChangeKind::Added => "changes.kindAdded",
        WorkspaceChangeKind::Modified => "changes.kindModified",
        WorkspaceChangeKind::Deleted => "changes.kindDeleted",
    }
}
