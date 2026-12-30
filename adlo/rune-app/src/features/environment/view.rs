//! Environment settings page and pure presentation helpers.

pub mod wizard;

use adlo_protocol::{EnvDepStatus, EnvTask, Language, SourceMode, TaskStatus};
use rune::{El, TextStyle, col, el, row, text_input};

use crate::app::state::{AppState, dep_label};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::features::environment::model::{
    mode_label_key, source_modes, status_label_key, status_tone, task_status_label_key,
};
use crate::i18n::t;
use crate::kit::widgets::{Tone, badge, button_sm, card, hint, section_title, txt};

/// Environment settings page.
pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let language = state.language;
    let env = &state.environment;
    let mut page = col()
        .key("settings-environment")
        .role("region")
        .label(t(language, "settings.group.environment").to_string())
        .w_full()
        .gap(10.0)
        .padding(12.0);

    page = page
        .child(section_title(tokens, t(language, "env.title")))
        .child(
            button_sm::<AppState>(
                tokens,
                "env-recheck-all",
                t(language, "env.recheckAll"),
                false,
                true,
                |s| dispatch(s, Action::Recheck(None)),
            )
            .w_full(),
        )
        .child(
            button_sm::<AppState>(
                tokens,
                "env-open-wizard",
                t(language, "env.openWizard"),
                false,
                true,
                |s| dispatch(s, Action::OpenWizard),
            )
            .w_full(),
        );

    if env.loading && env.deps.is_empty() {
        page = page.child(
            col()
                .key("env-loading")
                .role("status")
                .label(t(language, "env.loading").to_string())
                .w_full()
                .child(hint(tokens, t(language, "env.loading"))),
        );
    }
    if let Some(error) = &env.error {
        page = page.child(
            card(tokens, "env-error-banner")
                .child(txt(t(language, "common.error"), tokens.danger, 12.0, 600.0))
                .child(hint(tokens, error.clone()))
                .child(button_sm::<AppState>(
                    tokens,
                    "env-retry-all",
                    t(language, "common.retry"),
                    false,
                    true,
                    |s| dispatch(s, Action::Recheck(None)),
                )),
        );
    }
    if env.deps.is_empty() && !env.loading && env.error.is_none() {
        page = page.child(
            col()
                .key("env-empty")
                .role("status")
                .label(t(language, "env.empty").to_string())
                .child(hint(tokens, t(language, "env.empty"))),
        );
    }
    for dep in &env.deps {
        page = page.child(dep_row(state, tokens, dep, language));
    }
    page
}

fn dep_row(state: &AppState, tokens: AdloTokens, dep: &EnvDepStatus, language: Language) -> El {
    let env = &state.environment;
    let key = dep.key.clone();
    let busy = env.is_busy(&dep.key);
    let task = env.task(&dep.key).cloned();
    let has_error = env.row_errors.get(&dep.key);
    let mut row_card = card(tokens, &format!("env-row-{}", dep.key))
        .child(
            row()
                .key(format!("env-row-header-{}", dep.key))
                .w_full()
                .items_center()
                .justify_between()
                .gap(4.0)
                .child(txt(dep_label(language, &dep.key), tokens.text, 14.0, 600.0))
                .child(
                    badge(
                        tokens,
                        format!("env-status-{}", dep.key),
                        t(language, status_label_key(dep.status)),
                        status_tone(dep.status),
                    )
                    .key(format!("env-status-{}", dep.key)),
                ),
        )
        .child(detail_line(
            tokens,
            &format!("env-version-{}", dep.key),
            version_text(dep, language),
        ))
        .child(detail_line(
            tokens,
            &format!("env-source-line-{}", dep.key),
            match dep.effective {
                Some(effective) => format!(
                    "{}: {}",
                    t(language, "env.source"),
                    t(language, mode_label_key(effective))
                ),
                None => format!(
                    "{}: {}",
                    t(language, "env.source"),
                    t(language, "env.status.missing")
                ),
            },
        ));
    if let Some(path) = &dep.path {
        row_card = row_card.child(
            txt(path.clone(), tokens.text_muted, 11.0, 400.0)
                .key(format!("env-path-{}", dep.key))
                .truncate(),
        );
    }
    if let Some(error) = &dep.error {
        row_card = row_card.child(
            txt(error.clone(), tokens.danger, 12.0, 400.0)
                .key(format!("env-dep-error-{}", dep.key))
                .wrap(),
        );
    }

    // Source dropdown trigger plus four option rows when open.
    let mode_label = t(language, mode_label_key(dep.mode));
    let source_trigger = button_sm::<AppState>(
        tokens,
        &format!("env-source-{}", dep.key),
        format!("{}: {} ▾", t(language, "env.source"), mode_label),
        false,
        true,
        {
            let key = key.clone();
            move |s| dispatch(s, Action::ToggleSourceMenu(key.clone()))
        },
    )
    .w_full();
    row_card = row_card.child(source_trigger);
    if env.source_menu_open.as_deref() == Some(dep.key.as_str()) {
        let mut menu = col()
            .key(format!("env-source-menu-{}", dep.key))
            .role("listbox")
            .label(format!(
                "{} {}",
                dep_label(language, &dep.key),
                t(language, "env.source")
            ))
            .w_full()
            .gap(2.0)
            .padding(4.0)
            .radius(4.0)
            .fill(tokens.surface)
            .border(1.0, tokens.border);
        for mode in source_modes() {
            let key = key.clone();
            let label = t(language, mode_label_key(mode));
            let selected = dep.mode == mode;
            menu = menu.child(
                row()
                    .key(format!("env-source-option-{}-{}", dep.key, mode.as_str()))
                    .role("option")
                    .label(label.to_string())
                    .checked(selected)
                    .focusable(true)
                    .w_full()
                    .h(26.0)
                    .padding(6.0)
                    .items_center()
                    .radius(2.0)
                    .fill(if selected {
                        tokens.accent_soft
                    } else {
                        tokens.surface
                    })
                    .hover_fill(tokens.hover)
                    .press_fill(tokens.pressed)
                    .child(txt(
                        label,
                        if selected { tokens.accent } else { tokens.text },
                        12.0,
                        if selected { 600.0 } else { 400.0 },
                    ))
                    .on_press(move |s: &mut AppState| {
                        dispatch(
                            s,
                            Action::SelectSource {
                                dep: key.clone(),
                                mode,
                            },
                        );
                    }),
            );
        }
        row_card = row_card.child(menu);
    }

    // Editable custom path. The draft for every dependency is created when
    // status data syncs, so the input can be focused and typed before saving.
    if dep.mode == SourceMode::Custom
        || dep.custom_path.is_some()
        || env.source_menu_open.as_deref() == Some(dep.key.as_str())
    {
        let draft = env.drafts.get(&dep.key).unwrap_or(&state.gallery_input);
        let edit_key = key.clone();
        let input = text_input(draft, TextStyle::new(12.0, 400.0))
            .key(format!("env-custom-input-{}", dep.key))
            .label(format!(
                "{} {}",
                t(language, "env.customPath"),
                dep_label(language, &dep.key)
            ))
            .w_full()
            .h(30.0)
            .padding(6.0)
            .radius(4.0)
            .fill(tokens.input_bg)
            .border(1.0, tokens.border)
            .color(tokens.text)
            .placeholder(t(language, "env.pathHint"), tokens.text_muted)
            .on_edit(move |s: &mut AppState| s.environment.draft_mut(&edit_key));
        let save_key = key.clone();
        row_card = row_card
            .child(txt(
                t(language, "env.customPath"),
                tokens.text_secondary,
                12.0,
                500.0,
            ))
            .child(input)
            .child(
                button_sm::<AppState>(
                    tokens,
                    &format!("env-save-custom-{}", dep.key),
                    t(language, "env.savePath"),
                    false,
                    !busy,
                    move |s| {
                        dispatch(
                            s,
                            Action::SaveCustomPath {
                                dep: save_key.clone(),
                            },
                        )
                    },
                )
                .w_full(),
            );
    }

    // Per-row action errors (invalid path, unavailable server, task conflict).
    if let Some(error) = has_error {
        row_card = row_card.child(
            txt(error.clone(), tokens.danger, 12.0, 500.0)
                .key(format!("env-error-{}", dep.key))
                .wrap(),
        );
    }

    // Task status, progress and retry/cancel semantics.
    if let Some(task) = &task {
        row_card = row_card.child(task_block(tokens, task, language));
    }

    let mut actions = col()
        .w_full()
        .gap(4.0)
        .key(format!("env-actions-{}", dep.key));
    actions = actions.child(
        button_sm::<AppState>(
            tokens,
            &format!("env-recheck-{}", dep.key),
            t(language, "common.refresh"),
            false,
            true,
            {
                let key = key.clone();
                move |s| dispatch(s, Action::Recheck(Some(key.clone())))
            },
        )
        .w_full(),
    );
    actions = actions.child(
        button_sm::<AppState>(
            tokens,
            &format!("env-install-{}", dep.key),
            t(language, "env.install"),
            false,
            !busy,
            {
                let key = key.clone();
                move |s| dispatch(s, Action::Install(key.clone()))
            },
        )
        .w_full(),
    );
    actions = actions.child(
        button_sm::<AppState>(
            tokens,
            &format!("env-uninstall-{}", dep.key),
            t(language, "env.uninstall"),
            false,
            !busy,
            {
                let key = key.clone();
                move |s| dispatch(s, Action::Uninstall(key.clone()))
            },
        )
        .w_full(),
    );
    if busy {
        actions = actions.child(
            button_sm::<AppState>(
                tokens,
                &format!("env-cancel-{}", dep.key),
                t(language, "common.cancel"),
                false,
                true,
                {
                    let key = key.clone();
                    move |s| dispatch(s, Action::Cancel(key.clone()))
                },
            )
            .w_full(),
        );
    }
    if dep.mode != SourceMode::Auto {
        actions = actions.child(
            button_sm::<AppState>(
                tokens,
                &format!("env-reset-source-{}", dep.key),
                t(language, "env.resetDefault"),
                false,
                !busy,
                {
                    let key = key.clone();
                    move |s| dispatch(s, Action::ResetSource(key.clone()))
                },
            )
            .w_full(),
        );
    }
    row_card.child(actions)
}

fn detail_line(tokens: AdloTokens, key: &str, value: String) -> El {
    txt(value, tokens.text_secondary, 12.0, 400.0)
        .key(key.to_string())
        .wrap()
}

fn version_text(dep: &EnvDepStatus, language: Language) -> String {
    let version = match &dep.version {
        Some(version) => format!("{} {}", t(language, "env.version"), version),
        None if dep.baseline.trim().is_empty() => t(language, "env.versionless").to_string(),
        None => format!("{} -", t(language, "env.version")),
    };
    if dep.baseline.trim().is_empty() {
        version
    } else {
        format!(
            "{version} · {} {}",
            t(language, "env.baseline"),
            dep.baseline
        )
    }
}

fn task_block(tokens: AdloTokens, task: &EnvTask, language: Language) -> El {
    let action = match task.action {
        adlo_protocol::TaskAction::Install => "env.task.install",
        adlo_protocol::TaskAction::Uninstall => "env.task.uninstall",
    };
    let percent = (task.progress.clamp(0.0, 1.0) * 100.0).round() as u32;
    let mut block = col()
        .key(format!("env-task-{}", task.dep))
        .role("status")
        .label(format!(
            "{} {} {} {}%",
            t(language, action),
            task_status_label_key(task.status),
            t(language, "env.task.progress"),
            percent
        ))
        .w_full()
        .gap(3.0)
        .padding(6.0)
        .radius(4.0)
        .fill(tokens.hover);
    block = block.child(
        row()
            .w_full()
            .justify_between()
            .items_center()
            .child(txt(
                format!(
                    "{} · {}",
                    t(language, action),
                    t(language, task_status_label_key(task.status))
                ),
                tokens.text_secondary,
                11.0,
                500.0,
            ))
            .child(txt(format!("{percent}%"), tokens.text_muted, 11.0, 400.0)),
    );
    if task.status == TaskStatus::Running {
        let fill_width = (120.0 * task.progress.clamp(0.0, 1.0)).max(1.0);
        block = block.child(
            el().key(format!("env-progress-track-{}", task.dep))
                .w_full()
                .h(4.0)
                .radius(2.0)
                .fill(tokens.border)
                .child(
                    el().key(format!("env-progress-{}", task.dep))
                        .w(fill_width)
                        .h(4.0)
                        .radius(2.0)
                        .fill(tokens.accent),
                ),
        );
    }
    if let Some(error) = &task.error {
        block = block.child(
            txt(error.clone(), tokens.danger, 11.0, 400.0)
                .key(format!("env-task-error-{}", task.dep))
                .wrap(),
        );
    }
    if matches!(task.status, TaskStatus::Failed | TaskStatus::Cancelled) {
        block = block.child(
            button_sm::<AppState>(
                tokens,
                &format!("env-retry-{}", task.dep),
                t(language, "common.retry"),
                false,
                !matches!(task.status, TaskStatus::Running),
                {
                    let dep = task.dep.clone();
                    move |s| dispatch(s, Action::RetryDep(dep.clone()))
                },
            )
            .w_full(),
        );
    }
    block
}

#[allow(dead_code)]
fn _tone_marker(_: Tone) {}
