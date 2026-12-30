//! Settings group content for the Rune shell (Slice 5 incremental).

use rune::tok::type_;
use rune::{Color, El, col, row, text_input};

use crate::State;
use crate::commands::{CommandId, display_keybind};
use crate::i18n::{Lang, t_lang};
use crate::model::Snapshot;
use crate::shell::SettingsGroup;
use crate::theme::{Theme, ThemeMode};

fn raw_text(value: impl Into<String>) -> El {
    rune::text(crate::i18n::tr_live(&value.into()))
}

fn label(lang: Lang, key: &str) -> String {
    t_lang(lang, key)
}

fn heading(text: String, t: &Theme) -> El {
    raw_text(text).font(type_::BODY).color(t.text)
}

fn note(text: String, t: &Theme) -> El {
    raw_text(text).font(type_::LABEL).color(t.text_secondary)
}

/// One jump target in the settings search index (Slice 5). `target_key` is
/// the key of the rendered control/row used with `Tx::scroll_into_view_in`.
#[derive(Clone, Copy, Debug)]
pub struct SettingsSearchEntry {
    pub group: SettingsGroup,
    pub anchor: &'static str,
    pub target_key: &'static str,
    pub label_key: &'static str,
}

pub const SETTINGS_SEARCH_ENTRIES: &[SettingsSearchEntry] = &[
    SettingsSearchEntry {
        group: SettingsGroup::General,
        anchor: "general.theme",
        target_key: "settings-theme-row",
        label_key: "settingsTheme",
    },
    SettingsSearchEntry {
        group: SettingsGroup::General,
        anchor: "general.language",
        target_key: "settings-language-row",
        label_key: "settingsLanguage",
    },
    SettingsSearchEntry {
        group: SettingsGroup::General,
        anchor: "general.reset",
        target_key: "settings-reset-preferences",
        label_key: "settingsGeneral",
    },
    SettingsSearchEntry {
        group: SettingsGroup::Shortcuts,
        anchor: "group.shortcuts",
        target_key: "settings-shortcuts",
        label_key: "settingsShortcuts",
    },
    SettingsSearchEntry {
        group: SettingsGroup::Workspace,
        anchor: "group.workspace",
        target_key: "settings-workspace-group",
        label_key: "settingsWorkspace",
    },
    SettingsSearchEntry {
        group: SettingsGroup::Storage,
        anchor: "group.storage",
        target_key: "settings-storage",
        label_key: "storageTitle",
    },
    SettingsSearchEntry {
        group: SettingsGroup::Terminal,
        anchor: "terminal.layout",
        target_key: "settings-terminal-layout",
        label_key: "settingsTerminal",
    },
    SettingsSearchEntry {
        group: SettingsGroup::Terminal,
        anchor: "terminal.wsl",
        target_key: "settings-terminal-wsl-row",
        label_key: "settingsTerminal",
    },
    SettingsSearchEntry {
        group: SettingsGroup::Browser,
        anchor: "browser.default",
        target_key: "settings-browser-default-actions",
        label_key: "settingsBrowser",
    },
    SettingsSearchEntry {
        group: SettingsGroup::Browser,
        anchor: "browser.media",
        target_key: "settings-browser-media-session-row",
        label_key: "settingsBrowser",
    },
    SettingsSearchEntry {
        group: SettingsGroup::Browser,
        anchor: "browser.agent",
        target_key: "settings-browser-agent-intercept",
        label_key: "settingsAgentDesktopOnlyHint",
    },
    SettingsSearchEntry {
        group: SettingsGroup::OpenMethod,
        anchor: "group.openMethod",
        target_key: "settings-open-method",
        label_key: "settingsOpenMethod",
    },
    SettingsSearchEntry {
        group: SettingsGroup::Dsh,
        anchor: "dsh.runtime",
        target_key: "settings-dsh-runtime-row",
        label_key: "settingsDsh",
    },
    SettingsSearchEntry {
        group: SettingsGroup::Opencode,
        anchor: "group.opencode",
        target_key: "settings-opencode",
        label_key: "settingsOpencode",
    },
    SettingsSearchEntry {
        group: SettingsGroup::Network,
        anchor: "group.network",
        target_key: "settings-network",
        label_key: "settingsNetwork",
    },
    SettingsSearchEntry {
        group: SettingsGroup::Environment,
        anchor: "group.environment",
        target_key: "settings-environment",
        label_key: "settingsEnvironment",
    },
    SettingsSearchEntry {
        group: SettingsGroup::Environment,
        anchor: "environment.node",
        target_key: "env-dep-node",
        label_key: "settingsEnvironment",
    },
    SettingsSearchEntry {
        group: SettingsGroup::About,
        anchor: "group.about",
        target_key: "settings-about",
        label_key: "settingsAbout",
    },
];

/// Filter the settings search index by translated label, group label or anchor id.
pub fn search_settings_entries(lang: Lang, query: &str) -> Vec<&'static SettingsSearchEntry> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    SETTINGS_SEARCH_ENTRIES
        .iter()
        .filter(|entry| {
            let label = t_lang(lang, entry.label_key).to_lowercase();
            let group = t_lang(lang, entry.group.label_key()).to_lowercase();
            label.contains(&query)
                || group.contains(&query)
                || entry.anchor.to_lowercase().contains(&query)
        })
        .collect()
}

fn highlight_if(state: &State, anchor: &str, t: &Theme, el: El) -> El {
    if state.settings_highlight.as_deref() == Some(anchor) {
        el.border(1.0, t.accent).radius(6.0).fill(t.bg_active)
    } else {
        el
    }
}

fn choice_button(
    key: String,
    text: String,
    active: bool,
    t: &Theme,
    on_press: impl Fn(&mut State, &mut rune::Tx) + 'static,
) -> El {
    let accessible = text.clone();
    raw_text(text)
        .key(key)
        .role("button")
        .label(accessible)
        .checked(active)
        .focusable(true)
        .h(28.0)
        .px(8.0)
        .center_y()
        .radius(6.0)
        .fill(if active { t.bg_active } else { Color::TRANSPARENT })
        .hover(t.bg_hover)
        .press(t.bg_active)
        .on_press(on_press)
        .font(type_::LABEL)
        .color(if active { t.text } else { t.text_secondary })
}

pub(crate) const ENVIRONMENT_RUNBOOKS: &[(&str, &str)] = &[
    ("env-node", include_str!("../../resources/runbooks/env-node.md")),
    ("env-git-bash", include_str!("../../resources/runbooks/env-git-bash.md")),
    ("env-cef", include_str!("../../resources/runbooks/env-cef.md")),
    ("env-webview2", include_str!("../../resources/runbooks/env-webview2.md")),
    ("env-adlserver", include_str!("../../resources/runbooks/env-adlserver.md")),
    ("env-net-download", include_str!("../../resources/runbooks/env-net-download.md")),
    ("env-model-credential", include_str!("../../resources/runbooks/env-model-credential.md")),
];

pub(crate) fn environment_diagnostic_report(snapshot: &Snapshot) -> String {
    let mut lines = vec!["Adlo 环境诊断报告".to_string()];
    lines.push(format!("dataDir: {}", snapshot.data_dir));
    if let Some(port) = snapshot.health_port {
        lines.push(format!("healthPort: {port}"));
    }
    if let Some(task) = &snapshot.task {
        let percent = task.percent.map(|value| format!("{value}%")).unwrap_or_else(|| "—".into());
        lines.push(format!(
            "task: kind={} phase={} percent={} error={}",
            task.kind,
            task.phase,
            percent,
            task.error.as_deref().unwrap_or("none")
        ));
    }
    for (dep, key) in [
        ("node", "environmentDepNode"),
        ("git", "environmentDepGit"),
        ("bash", "environmentDepBash"),
        ("cef", "environmentDepCef"),
        ("webview2", "environmentDepWebview2"),
        ("adlserver", "environmentDepAdlserver"),
    ] {
        let summary = snapshot.dep(dep);
        lines.push(format!(
            "{key} ({dep}): {} path={}",
            summary.display_line(),
            summary.path.as_deref().unwrap_or("—")
        ));
    }
    lines.push(format!(
        "dsh: ready={} note={}",
        snapshot.dsh_ready,
        if snapshot.dsh_note.is_empty() { "—" } else { snapshot.dsh_note.as_str() }
    ));
    lines.push(format!(
        "opencode: ready={} note={}",
        snapshot.opencode_ready,
        if snapshot.opencode_note.is_empty() { "—" } else { snapshot.opencode_note.as_str() }
    ));
    for (name, body) in ENVIRONMENT_RUNBOOKS {
        lines.push(format!("## 排障手册：{name}\n{}", body.trim()));
    }
    lines.join("\n")
}

#[allow(clippy::too_many_lines)]
fn environment_view(state: &State, snapshot: Option<&Snapshot>, t: &Theme, lang: Lang) -> El {
    use crate::transport::Op;
    let mut view = col()
        .key("settings-environment")
        .w_full()
        .gap(8.0)
        .child(heading(label(lang, "settingsEnvironment"), t));
    if let Some(snap) = snapshot {
        if !snap.data_dir.is_empty() {
            view = view.child(note(format!("数据根：{}", snap.data_dir), t));
        }
        if let Some(task) = &snap.task {
            let progress = task
                .percent
                .map(|percent| format!("{percent}%"))
                .unwrap_or_else(|| "…".to_string());
            let detail = match &task.error {
                Some(error) => format!("环境任务 {} · {} · 失败：{error}", task.kind, task.phase),
                None => format!("环境任务 {} · {} · {progress}", task.kind, task.phase),
            };
            view = view.child(
                raw_text(detail)
                    .key("env-task")
                    .font(type_::LABEL)
                    .color(if task.error.is_some() { t.danger } else { t.text }),
            );
        }
        view = view.child(
            raw_text(format!(
                "{}：{} {}",
                label(lang, "settingsDsh"),
                snap.dsh_ready,
                snap.dsh_note
            ))
            .key("env-dsh-status")
            .font(type_::LABEL)
            .color(t.text_secondary)
            .wrap(),
        );
        view = view.child(
            raw_text(format!(
                "{}：{} {}",
                label(lang, "settingsOpencode"),
                snap.opencode_ready,
                snap.opencode_note
            ))
            .key("env-opencode-status")
            .font(type_::LABEL)
            .color(t.text_secondary)
            .wrap(),
        );
        view = view.child(
            raw_text("网络探测与模型凭据不计入环境就绪")
                .key("env-diagnostics-note")
                .font(type_::LABEL)
                .color(t.text_muted),
        );
    }
    let deps: [(&str, &str, &[&str], bool); 6] = [
        ("node", "environmentDepNode", &["auto", "system", "host", "custom"], true),
        ("git", "environmentDepGit", &["auto", "system", "host", "custom"], true),
        ("bash", "environmentDepBash", &["auto", "system", "host", "custom"], false),
        ("cef", "environmentDepCef", &["host"], true),
        ("webview2", "environmentDepWebview2", &["auto", "system"], false),
        ("adlserver", "environmentDepAdlserver", &["auto", "system"], false),
    ];
    let ready_count = snapshot
        .map(|snap| {
            deps.iter()
                .filter(|(dep, ..)| {
                    let summary = snap.dep(dep);
                    summary.meets_baseline || summary.effective == "system"
                })
                .count()
        })
        .unwrap_or(0);
    view = view.child(
        row()
            .key("env-actions")
            .w_full()
            .center_y()
            .gap(8.0)
            .child(
                raw_text(format!("环境就绪 {ready_count}/{}", deps.len()))
                    .key("env-aggregate-ready")
                    .font(type_::LABEL)
                    .color(if ready_count == deps.len() { t.success } else { t.text_secondary }),
            )
            .child(
                raw_text(label(lang, "refresh"))
                    .key("settings-env-refresh")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State| crate::request_probe(state, false)),
            )
            .child(
                raw_text("恢复默认")
                    .key("settings-env-reset-defaults")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .on_press(|state: &mut State, _tx: &mut rune::Tx| {
                        crate::request_op(
                            state,
                            Op::ResetEnvironment {
                                deps: vec![
                                    "node".to_string(),
                                    "git".to_string(),
                                    "bash".to_string(),
                                    "webview2".to_string(),
                                    "adlserver".to_string(),
                                ],
                            },
                        );
                    }),
            ),
    );
    if let Some(snap) = snapshot {
        let mut diagnostic_actions = col()
            .key("env-diagnostic-actions")
            .w_full()
            .gap(4.0)
            .child(
                raw_text(label(lang, "environmentCopyForAgentNote"))
                    .key("env-diagnostic-copy")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                        if let Some(snap) = state.snapshot() {
                            tx.copy(environment_diagnostic_report(snap));
                            state.env_report_note = Some(label(lang, "firstRunCopySuccess"));
                        }
                    }),
            )
            .child(
                raw_text(if state.env_report_open {
                    label(lang, "firstRunClose")
                } else {
                    label(lang, "firstRunPreview")
                })
                .key("env-diagnostic-preview-toggle")
                .role("button")
                .focusable(true)
                .font(type_::LABEL)
                .color(t.text_secondary)
                .on_press(|state: &mut State, _tx: &mut rune::Tx| {
                    state.env_report_open = !state.env_report_open;
                }),
            );
        if let Some(note) = &state.env_report_note {
            diagnostic_actions = diagnostic_actions.child(
                raw_text(note.clone())
                    .key("env-diagnostic-copy-note")
                    .font(type_::LABEL)
                    .color(t.success),
            );
        }
        view = view.child(diagnostic_actions);
        if state.env_report_open {
            view = view.child(
                crate::dynamic_text(environment_diagnostic_report(snap))
                    .key("env-diagnostic-preview")
                    .font(type_::LABEL.mono())
                    .color(t.text_secondary)
                    .wrap(),
            );
        }
    }
    let unmet = deps.len().saturating_sub(ready_count);
    if snapshot.is_some() && unmet > 0 {
        view = view.child(
            row()
                .key("env-wizard-resume-row")
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    raw_text(format!("首启准备仍有 {unmet} 项未就绪"))
                        .key("env-wizard-resume-banner")
                        .font(type_::LABEL)
                        .color(t.warning)
                        .grow(1.0),
                )
                .child(
                    raw_text("继续准备")
                        .key("env-wizard-resume")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(|state: &mut State, _tx: &mut rune::Tx| {
                            crate::reopen_wizard(state);
                        }),
                ),
        );
    }
    for (dep, label_key, modes, installable) in deps {
        let summary = snapshot.map(|snap| snap.dep(dep).clone()).unwrap_or_default();
        let mut dep_card =
            col().key(format!("env-dep-{dep}")).w_full().gap(4.0).padding(2.0).child(
                raw_text(format!("{}: {}", label(lang, label_key), summary.display_line()))
                    .key(format!("env-dep-line-{dep}"))
                    .font(type_::LABEL)
                    .color(if summary.meets_baseline || summary.effective == "system" {
                        t.success
                    } else {
                        t.text_secondary
                    })
                    .wrap(),
            );
        if let Some(path) = &summary.path {
            dep_card = dep_card.child(
                crate::dynamic_text(path.clone())
                    .key(format!("env-dep-path-{dep}"))
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .truncate(),
            );
        }
        let mut actions = row().key(format!("env-dep-actions-{dep}")).w_full().center_y().gap(6.0);
        for mode in modes {
            let active = summary.mode == *mode;
            let dep_owned = dep.to_string();
            let mode_owned = (*mode).to_string();
            actions = actions.child(
                raw_text(*mode)
                    .key(format!("env-mode-{dep}-{mode}"))
                    .role("button")
                    .label(*mode)
                    .checked(active)
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(if active { t.text } else { t.accent })
                    .on_press(move |state: &mut State, _tx: &mut rune::Tx| {
                        crate::request_op(
                            state,
                            Op::SelectSource { dep: dep_owned.clone(), mode: mode_owned.clone() },
                        );
                    }),
            );
        }
        let dep_owned = dep.to_string();
        actions = actions.child(
            raw_text(label(lang, "refresh"))
                .key(format!("env-refresh-{dep}"))
                .role("button")
                .focusable(true)
                .font(type_::LABEL)
                .color(t.text_secondary)
                .on_press(move |state: &mut State, _tx: &mut rune::Tx| {
                    crate::request_recheck(state, Some(dep_owned.clone()));
                }),
        );
        if installable {
            let dep_owned = dep.to_string();
            actions = actions.child(
                raw_text("卸载")
                    .key(format!("env-uninstall-{dep}"))
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.danger)
                    .on_press(move |state: &mut State, _tx: &mut rune::Tx| {
                        crate::request_op(state, Op::Uninstall { dep: dep_owned.clone() });
                    }),
            );
        }
        dep_card = dep_card.child(actions);
        let dep_anchor = format!("environment.{dep}");
        view = view.child(highlight_if(state, &dep_anchor, t, dep_card));
    }
    view = view.child(
        row()
            .key("env-custom-row")
            .w_full()
            .center_y()
            .gap(6.0)
            .child(
                text_input(&state.env_custom_input, type_::LABEL.mono())
                    .key("env-custom-input")
                    .label(crate::i18n::tr_live("自定义路径"))
                    .placeholder(crate::i18n::tr_live("输入自定义可执行文件路径"), t.text_secondary)
                    .color(t.text)
                    .grow(1.0)
                    .h(32.0)
                    .padding(6.0)
                    .radius(6.0)
                    .fill(t.bg_input)
                    .on_edit(|state: &mut State| &mut state.env_custom_input),
            )
            .child(
                raw_text("保存到 node")
                    .key("env-custom-save-node")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State, _tx: &mut rune::Tx| {
                        let path = state.env_custom_input.text.trim().to_string();
                        crate::request_op(
                            state,
                            Op::SetCustomPath { dep: "node".to_string(), path },
                        );
                    }),
            )
            .child(
                raw_text("保存到 git")
                    .key("env-custom-save-git")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State, _tx: &mut rune::Tx| {
                        let path = state.env_custom_input.text.trim().to_string();
                        crate::request_op(
                            state,
                            Op::SetCustomPath { dep: "git".to_string(), path },
                        );
                    }),
            )
            .child(
                raw_text("保存到 bash")
                    .key("env-custom-save-bash")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State, _tx: &mut rune::Tx| {
                        let path = state.env_custom_input.text.trim().to_string();
                        crate::request_op(
                            state,
                            Op::SetCustomPath { dep: "bash".to_string(), path },
                        );
                    }),
            ),
    );
    view
}

pub fn group_content(
    state: &State,
    snapshot: Option<&Snapshot>,
    group: SettingsGroup,
    t: &Theme,
    lang: Lang,
) -> El {
    let content = match group {
        SettingsGroup::General => general_view(state, t, lang),
        SettingsGroup::Shortcuts => shortcuts_view(t, lang),
        SettingsGroup::Workspace => workspace_group_view(state, t, lang),
        SettingsGroup::Storage => storage_view(snapshot, t, lang),
        SettingsGroup::Dsh => harness_view(state, SettingsGroup::Dsh, t, lang),
        SettingsGroup::Opencode => harness_view(state, SettingsGroup::Opencode, t, lang),
        SettingsGroup::About => about_view(state, t, lang),
        SettingsGroup::Browser => browser_view(state, t, lang),
        SettingsGroup::OpenMethod => open_method_view(state, t, lang),
        SettingsGroup::Terminal => terminal_group_view(state, t, lang),
        SettingsGroup::Network => network_view(state, t, lang),
        SettingsGroup::Environment => environment_view(state, snapshot, t, lang),
    };
    let group_anchor = format!("group.{}", group.id());
    highlight_if(state, &group_anchor, t, content)
}

fn browser_view(state: &State, t: &Theme, lang: Lang) -> El {
    let cef = state.snapshot().map(|snap| snap.cef.clone()).unwrap_or_default();
    let mut view = col()
        .key("settings-browser")
        .w_full()
        .gap(6.0)
        .child(heading(label(lang, "settingsBrowser"), t))
        .child(
            raw_text(format!("{}: {}", label(lang, "environmentDepCef"), cef.display_line()))
                .key("settings-browser-cef")
                .font(type_::LABEL)
                .color(if cef.is_host_ready() { t.success } else { t.text_secondary }),
        )
        .child(
            raw_text(label(lang, "refresh"))
                .key("settings-browser-refresh")
                .role("button")
                .focusable(true)
                .font(type_::LABEL)
                .color(t.accent)
                .on_press(|state: &mut State| crate::request_probe(state, false)),
        )
        .child({
            let intercept = state
                .periph
                .app_info
                .as_ref()
                .and_then(|info| info.agent_link_intercept)
                .unwrap_or(true);
            raw_text(format!("Agent 链接拦截：{}", if intercept { "开" } else { "关" }))
                .key("settings-browser-agent-intercept")
                .role("button")
                .label(crate::i18n::tr_live("Agent 链接拦截"))
                .checked(intercept)
                .focusable(true)
                .font(type_::LABEL)
                .color(t.accent)
                .on_press(move |state: &mut State, _tx: &mut rune::Tx| {
                    crate::periph_ui::request(
                        state,
                        crate::periph::PeripheralOp::SavePreferences {
                            language: None,
                            theme_mode: None,
                            link_open_method: None,
                            agent_link_intercept: Some(!intercept),
                        },
                    );
                })
        });
    let default_summary = state
        .periph
        .default_browser
        .as_ref()
        .map(|status| status.summary())
        .unwrap_or_else(|| "默认浏览器：尚未检测".to_string());
    view = view
        .child(
            raw_text(default_summary)
                .key("settings-browser-default-summary")
                .font(type_::LABEL)
                .color(t.text_secondary)
                .wrap(),
        )
        .child(
            row()
                .key("settings-browser-default-actions")
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    raw_text("检测")
                        .key("settings-browser-default-check")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(|state: &mut State| {
                            crate::periph_ui::request(
                                state,
                                crate::periph::PeripheralOp::DefaultBrowserStatus,
                            );
                        }),
                )
                .child(
                    raw_text("注册并打开默认应用设置")
                        .key("settings-browser-default-register")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(|state: &mut State| {
                            crate::periph_ui::request(
                                state,
                                crate::periph::PeripheralOp::DefaultBrowserRegister,
                            );
                        }),
                ),
        );
    if let Some(error) = &state.periph.default_browser_error {
        view = view.child(
            raw_text(error.clone())
                .key("settings-browser-default-error")
                .font(type_::LABEL)
                .color(t.danger)
                .wrap(),
        );
    }
    view = view.child(
        row()
            .key("settings-browser-media-session-row")
            .w_full()
            .center_y()
            .gap(6.0)
            .child(
                raw_text("系统媒体卡片")
                    .key("settings-browser-media-session-label")
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            )
            .child(
                raw_text("播放")
                    .key("settings-browser-media-play")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State| {
                        crate::periph_ui::request(
                            state,
                            crate::periph::PeripheralOp::MediaSessionUpdate {
                                title: "Adlo 媒体会话".to_string(),
                                status: "playing".to_string(),
                            },
                        );
                    }),
            )
            .child(
                raw_text("暂停")
                    .key("settings-browser-media-pause")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State| {
                        crate::periph_ui::request(
                            state,
                            crate::periph::PeripheralOp::MediaSessionUpdate {
                                title: "Adlo 媒体会话".to_string(),
                                status: "paused".to_string(),
                            },
                        );
                    }),
            )
            .child(
                raw_text("清除")
                    .key("settings-browser-media-clear")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .on_press(|state: &mut State| {
                        crate::periph_ui::request(
                            state,
                            crate::periph::PeripheralOp::MediaSessionClear,
                        );
                    }),
            )
            .child(
                raw_text("回调")
                    .key("settings-browser-media-commands")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .on_press(|state: &mut State| {
                        crate::periph_ui::request(
                            state,
                            crate::periph::PeripheralOp::MediaSessionCommands,
                        );
                    }),
            ),
    );
    if let Some(note) = &state.periph.media_session_note {
        view = view.child(
            raw_text(note.clone())
                .key("settings-browser-media-session-note")
                .font(type_::LABEL)
                .color(t.success)
                .wrap(),
        );
    }
    if let Some(error) = &state.periph.media_session_error {
        view = view.child(
            raw_text(error.clone())
                .key("settings-browser-media-session-error")
                .font(type_::LABEL)
                .color(t.danger)
                .wrap(),
        );
    }
    view = view.child(
        row()
            .key("settings-browser-port-scan-row")
            .w_full()
            .center_y()
            .gap(6.0)
            .child(
                raw_text("本地端口扫描（3080 / 5173 / 9333）")
                    .key("settings-browser-port-scan-label")
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .grow(1.0),
            )
            .child(
                raw_text("扫描")
                    .key("settings-browser-port-scan")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State| {
                        crate::periph_ui::request(
                            state,
                            crate::periph::PeripheralOp::PortScan {
                                ports: crate::port_scan::default_ports(),
                            },
                        );
                    }),
            ),
    );
    if !state.periph.port_scan.is_empty() {
        let summary = state
            .periph
            .port_scan
            .iter()
            .map(|entry| format!("{} {}", entry.port, crate::i18n::tr_live(&entry.detail)))
            .collect::<Vec<_>>()
            .join(" · ");
        view = view.child(
            crate::dynamic_text(summary)
                .key("settings-browser-port-scan-result")
                .font(type_::LABEL)
                .color(t.text_secondary)
                .wrap(),
        );
    }
    if let Some(error) = &state.periph.port_scan_error {
        view = view.child(
            raw_text(error.clone())
                .key("settings-browser-port-scan-error")
                .font(type_::LABEL)
                .color(t.danger)
                .wrap(),
        );
    }
    let mut background_row = row()
        .key("settings-browser-background-row")
        .w_full()
        .center_y()
        .gap(6.0)
        .child(
            raw_text("自定义背景素材（JPG/PNG/GIF/MP4/WebM）")
                .key("settings-browser-background-label")
                .font(type_::LABEL)
                .color(t.text_secondary)
                .grow(1.0),
        )
        .child(
            raw_text("选择文件")
                .key("settings-browser-background-pick")
                .role("button")
                .focusable(true)
                .font(type_::LABEL)
                .color(t.accent)
                .on_press(move |state: &mut State, tx: &mut rune::Tx| {
                    let Some(data_dir) = state
                        .snapshot()
                        .map(|snap| snap.data_dir.trim().to_string())
                        .filter(|dir| !dir.is_empty())
                    else {
                        state.browser_background_note = Some(crate::i18n::tr_live("数据根不可用"));
                        return;
                    };
                    let options = rune::FileDialogOptions {
                        title: label(lang, "browserBgSettings"),
                        ..Default::default()
                    }
                    .filter("Image", &["jpg", "jpeg", "png", "gif"])
                    .filter("Video", &["mp4", "webm"]);
                    tx.open_file(options, move |state: &mut State, result, _tx| match result {
                        Ok(Some(path)) => {
                            match crate::background_asset::import_background_file(
                                std::path::Path::new(&data_dir),
                                &path,
                            ) {
                                Ok(asset) => {
                                    state.browser_background_path = Some(asset.path.clone());
                                    state.browser_background_note = Some(crate::i18n::tr_live(
                                        &format!("已导入背景素材：{}", asset.file_name),
                                    ));
                                },
                                Err(error) => {
                                    state.browser_background_note = Some(crate::i18n::tr_live(
                                        &format!("背景素材加载失败：{error}"),
                                    ));
                                },
                            }
                        },
                        Ok(None) => {},
                        Err(error) => {
                            state.browser_background_note =
                                Some(crate::i18n::tr_live(&format!("背景素材加载失败：{error}")));
                        },
                    });
                }),
        );
    if state.browser_background_path.is_some() {
        background_row = background_row.child(
            raw_text("移除文件")
                .key("settings-browser-background-clear")
                .role("button")
                .focusable(true)
                .font(type_::LABEL)
                .color(t.danger)
                .on_press(|state: &mut State| {
                    state.browser_background_path = None;
                    state.browser_background_note = None;
                }),
        );
    }
    view = view.child(background_row);
    if let Some(path) = &state.browser_background_path {
        view = view.child(
            raw_text(format!("当前背景素材：{path}"))
                .key("settings-browser-background-path")
                .font(type_::LABEL)
                .color(t.text_secondary)
                .wrap(),
        );
    }
    if let Some(note) = &state.browser_background_note {
        view = view.child(
            crate::dynamic_text(note.clone())
                .key("settings-browser-background-note")
                .font(type_::LABEL)
                .color(t.text_secondary)
                .wrap(),
        );
    }
    view
}

fn open_method_view(state: &State, t: &Theme, lang: Lang) -> El {
    let current = state
        .periph
        .app_info
        .as_ref()
        .and_then(|info| info.link_open_method.clone())
        .unwrap_or_else(|| "middle".to_string());
    let mut modes = row().key("settings-open-method-modes").w_full().center_y().gap(6.0);
    for (value, label) in [("middle", "中心标签"), ("panel", "右侧浏览器面板")] {
        let value_owned = value.to_string();
        modes = modes.child(choice_button(
            format!("open-method-{value}"),
            label.to_string(),
            current == value,
            t,
            move |state, _tx| {
                crate::periph_ui::request(
                    state,
                    crate::periph::PeripheralOp::SavePreferences {
                        language: None,
                        theme_mode: None,
                        link_open_method: Some(value_owned.clone()),
                        agent_link_intercept: None,
                    },
                );
            },
        ));
    }
    col()
        .key("settings-open-method")
        .w_full()
        .gap(6.0)
        .child(heading(label(lang, "settingsOpenMethod"), t))
        .child(note(label(lang, "settingsAgentDesktopOnlyHint"), t))
        .child(modes)
        .child(
            raw_text(format!("当前：{current}"))
                .key("settings-open-method-current")
                .font(type_::LABEL)
                .color(t.text_secondary),
        )
}

fn terminal_group_view(state: &State, t: &Theme, lang: Lang) -> El {
    let mut shells = row()
        .key("settings-terminal-shells")
        .w_full()
        .center_y()
        .gap(6.0)
        .child(note(label(lang, "settingsTerminal"), t));
    for (shell, label_text) in [
        ("default", "Default"),
        ("powershell", "PowerShell"),
        ("cmd", "cmd"),
        ("bash", "Bash"),
        ("wsl", "WSL"),
    ] {
        let active = state.terminals.shell == shell;
        shells = shells.child(choice_button(
            format!("settings-terminal-shell-{shell}"),
            label_text.to_string(),
            active,
            t,
            move |state, _tx| state.terminals.shell = shell.to_string(),
        ));
    }
    let layout = state.terminals.layout;
    let mut view = col()
        .key("settings-terminal")
        .w_full()
        .gap(8.0)
        .child(heading(label(lang, "settingsTerminal"), t))
        .child(shells)
        .child(
            row()
                .key("settings-terminal-layout")
                .w_full()
                .center_y()
                .gap(6.0)
                .child(note(label(lang, "terminalLayoutModeLabel"), t))
                .child(
                    raw_text(label(lang, "terminalLayoutModeLabel"))
                        .key("settings-terminal-layout-single")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(if layout == crate::terminal_ui::TerminalLayout::Single {
                            t.accent
                        } else {
                            t.text_secondary
                        })
                        .on_press(|state: &mut State| {
                            state.terminals.layout = crate::terminal_ui::TerminalLayout::Single
                        }),
                )
                .child(
                    raw_text(label(lang, "terminalSplitRight"))
                        .key("settings-terminal-layout-split-v")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(if layout == crate::terminal_ui::TerminalLayout::SplitV {
                            t.accent
                        } else {
                            t.text_secondary
                        })
                        .on_press(|state: &mut State| {
                            state.terminals.layout = crate::terminal_ui::TerminalLayout::SplitV
                        }),
                )
                .child(
                    raw_text(label(lang, "terminalSplitDown"))
                        .key("settings-terminal-layout-split-h")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(if layout == crate::terminal_ui::TerminalLayout::SplitH {
                            t.accent
                        } else {
                            t.text_secondary
                        })
                        .on_press(|state: &mut State| {
                            state.terminals.layout = crate::terminal_ui::TerminalLayout::SplitH
                        }),
                ),
        );
    let active_default = state.terminals.default_profile.clone();
    let mut default_row = row()
        .key("settings-terminal-default-profile")
        .w_full()
        .center_y()
        .gap(6.0)
        .child(note("默认终端".to_string(), t));
    for (profile, label_text) in [("powershell", "PowerShell"), ("bash", "Bash"), ("cmd", "cmd")] {
        let active = active_default == profile;
        default_row = default_row.child(choice_button(
            format!("settings-terminal-default-{profile}"),
            label_text.to_string(),
            active,
            t,
            move |state, _tx| state.terminals.default_profile = profile.to_string(),
        ));
    }
    for (idx, profile) in state
        .terminals
        .injected_wsl_profiles
        .iter()
        .filter(|profile| profile.in_menus && profile.status == "active")
        .enumerate()
    {
        let profile_id = format!("wsl:{}", profile.name);
        let active = active_default == profile_id;
        let profile_id_owned = profile_id.clone();
        default_row = default_row.child(choice_button(
            format!("settings-terminal-default-wsl-{idx}"),
            profile.name.clone(),
            active,
            t,
            move |state, _tx| state.terminals.default_profile = profile_id_owned.clone(),
        ));
    }
    view = view.child(default_row);
    let bash_ready = state
        .snapshot()
        .map(|snap| {
            let dep = snap.dep("bash");
            !dep.effective.is_empty() && dep.effective != "none"
        })
        .unwrap_or(false);
    let wsl_status = match &state.periph.wsl {
        Some(wsl) if !wsl.supported => crate::i18n::tr_live("WSL 不可用"),
        Some(wsl) if wsl.distros.is_empty() => crate::i18n::tr_live("WSL 无发行版"),
        Some(wsl) => crate::i18n::tr_live(&format!("WSL {} 个发行版", wsl.distros.len())),
        None => crate::i18n::tr_live("WSL 未检测"),
    };
    let windows_shell = crate::i18n::tr_live(if cfg!(windows) { "可用" } else { "不可用" });
    let bash_status = crate::i18n::tr_live(if bash_ready { "可用" } else { "未就绪" });
    view = view.child(
        raw_text(format!(
            "终端可用性：PowerShell {windows_shell} · cmd {windows_shell} · Bash {bash_status} · {wsl_status}"
        ))
        .key("settings-terminal-availability")
        .font(type_::LABEL)
        .color(t.text_secondary)
        .wrap(),
    );
    view = view.child(
        row()
            .key("settings-terminal-wsl-row")
            .w_full()
            .center_y()
            .gap(6.0)
            .child(
                raw_text("检测 WSL 发行版")
                    .key("settings-terminal-wsl-detect")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State| {
                        crate::periph_ui::request(state, crate::periph::PeripheralOp::WslDetect);
                    }),
            )
            .child(
                raw_text("重置 WSL 发行版")
                    .key("terminal-wsl-reset")
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .on_press(|state: &mut State, _tx: &mut rune::Tx| {
                        state.terminals.reset_wsl_profiles();
                    }),
            ),
    );
    if let Some(error) = &state.periph.wsl_error {
        view = view.child(
            raw_text(error.clone())
                .key("settings-terminal-wsl-error")
                .font(type_::LABEL)
                .color(t.danger)
                .wrap(),
        );
    }
    let mut detected_names: Vec<String> = Vec::new();
    if let Some(wsl) = &state.periph.wsl {
        let summary = if !wsl.supported {
            crate::i18n::tr_live("WSL：不可用（仅 Windows 且安装 wsl.exe 时支持）")
        } else {
            crate::i18n::tr_live(&format!("WSL 发行版（{}）", wsl.distros.len()))
        };
        view = view.child(
            crate::dynamic_text(summary)
                .key("settings-terminal-wsl-summary")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
        for (idx, distro) in wsl.distros.iter().enumerate() {
            detected_names.push(distro.name.clone());
            let mut line = format!("{} · WSL{}", distro.name, distro.version);
            if distro.is_default {
                line.push_str(&crate::i18n::tr_live(" · 默认"));
            }
            if distro.duplicate_count > 1 {
                line.push_str(&crate::i18n::tr_live(&format!(
                    " · 同名 ×{}",
                    distro.duplicate_count
                )));
            }
            let injected = state
                .terminals
                .injected_wsl_profiles
                .iter()
                .any(|p| p.name == distro.name && p.status == "active" && p.in_menus);
            let name = distro.name.clone();
            let version = Some(distro.version);
            view = view.child(
                row()
                    .key(format!("settings-terminal-wsl-distro-{idx}"))
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(
                        crate::dynamic_text(line)
                            .key(format!("settings-terminal-wsl-distro-label-{idx}"))
                            .font(type_::LABEL)
                            .color(t.text)
                            .grow(1.0),
                    )
                    .child(
                        raw_text(if injected { "已注入" } else { "注入" })
                            .key(format!("terminal-wsl-toggle-{idx}"))
                            .role("button")
                            .focusable(true)
                            .font(type_::LABEL)
                            .color(if injected { t.success } else { t.accent })
                            .on_press(move |state: &mut State, _tx: &mut rune::Tx| {
                                state.terminals.set_wsl_profile_injected(&name, version, !injected);
                            }),
                    ),
            );
        }
    }
    for (idx, profile) in state
        .terminals
        .injected_wsl_profiles
        .iter()
        .filter(|profile| profile.status != "active" || !detected_names.contains(&profile.name))
        .enumerate()
    {
        let status_label =
            crate::i18n::tr_live(if profile.status == "invalid" { "无效" } else { "已删除" });
        let name = profile.name.clone();
        view = view.child(
            row()
                .key(format!("settings-terminal-wsl-stale-{idx}"))
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    crate::dynamic_text(format!("{} · {status_label}", profile.name))
                        .key(format!("settings-terminal-wsl-stale-label-{idx}"))
                        .font(type_::LABEL)
                        .color(t.warning)
                        .grow(1.0),
                )
                .child(
                    raw_text("移除")
                        .key(format!("terminal-wsl-remove-{idx}"))
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.danger)
                        .on_press(move |state: &mut State, _tx: &mut rune::Tx| {
                            state.terminals.remove_injected_wsl_profile(&name);
                        }),
                ),
        );
    }
    view
}

fn network_view(state: &State, t: &Theme, lang: Lang) -> El {
    let (dsh_ready, dsh_note, opencode_ready, opencode_note) = state
        .snapshot()
        .map(|snap| {
            (snap.dsh_ready, snap.dsh_note.clone(), snap.opencode_ready, snap.opencode_note.clone())
        })
        .unwrap_or((false, String::new(), false, String::new()));
    let dsh_source = &state.harness.dsh.bundle.source;
    let opencode_source = &state.harness.opencode.bundle.source;
    let describe = |source: &Option<crate::harness::DshSourceStatusView>| -> String {
        let Some(source) = source else {
            return crate::i18n::tr_live("来源状态尚未加载");
        };
        let mut parts = Vec::new();
        if let Some(mode) = &source.version_source_mode {
            parts.push(crate::i18n::tr_live(&format!(
                "偏好 {mode} · 实际 {} · 宿主 {}",
                source.effective.clone().unwrap_or_else(|| "—".to_string()),
                source.host_version.clone().unwrap_or_else(|| "—".to_string())
            )));
        }
        if let Some(system) = &source.system_path {
            parts.push(crate::i18n::tr_live(&format!(
                "系统 {} {}",
                system,
                source.system_version.clone().unwrap_or_default()
            )));
        }
        if let Some(running) = &source.running {
            parts.push(crate::i18n::tr_live(&format!(
                "运行中 {} ({})",
                running.url,
                crate::i18n::tr_live(if running.managed { "宿主托管" } else { "外部进程" })
            )));
        }
        if let Some(registry) = &source.npm_registry {
            parts.push(crate::i18n::tr_live(&format!("registry {registry}")));
        }
        if let Some(mirror) = &source.dsh_mirror {
            parts.push(crate::i18n::tr_live(&format!("mirror {mirror}")));
        }
        if let Some(proxy_mode) = &source.proxy_mode {
            parts.push(crate::i18n::tr_live(&format!(
                "代理 {proxy_mode}{}",
                source
                    .proxy_endpoint
                    .as_ref()
                    .map(|endpoint| format!(" · {endpoint}"))
                    .unwrap_or_default()
            )));
        }
        if parts.is_empty() { crate::i18n::tr_live("无来源信息") } else { parts.join(" · ") }
    };
    let mut view = col()
        .key("settings-network")
        .w_full()
        .gap(6.0)
        .child(heading(label(lang, "settingsNetwork"), t))
        .child(
            row()
                .key("settings-network-actions")
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    raw_text(format!("{}: {} {}", label(lang, "settingsDsh"), dsh_ready, dsh_note))
                        .key("settings-network-dsh")
                        .font(type_::LABEL)
                        .color(t.text_secondary)
                        .grow(1.0),
                )
                .child(
                    raw_text(label(lang, "refresh"))
                        .key("settings-network-refresh")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(|state: &mut State| {
                            crate::request_harness(
                                state,
                                crate::harness::HarnessOp::Load {
                                    id: crate::harness::HarnessId::Dsh,
                                },
                            );
                            crate::request_harness(
                                state,
                                crate::harness::HarnessOp::Load {
                                    id: crate::harness::HarnessId::Opencode,
                                },
                            );
                        }),
                ),
        )
        .child(
            raw_text(crate::i18n::tr_live(&format!(
                "{} 来源：{}",
                label(lang, "settingsDsh"),
                describe(dsh_source)
            )))
            .key("settings-network-dsh-source")
            .font(type_::LABEL)
            .color(t.text_secondary)
            .wrap(),
        )
        .child(
            raw_text(format!(
                "{}: {} {}",
                label(lang, "settingsOpencode"),
                opencode_ready,
                opencode_note
            ))
            .key("settings-network-opencode")
            .font(type_::LABEL)
            .color(t.text_secondary),
        )
        .child(
            raw_text(crate::i18n::tr_live(&format!(
                "{} 来源：{}",
                label(lang, "settingsOpencode"),
                describe(opencode_source)
            )))
            .key("settings-network-opencode-source")
            .font(type_::LABEL)
            .color(t.text_secondary)
            .wrap(),
        );
    for error in state
        .harness
        .dsh
        .bundle
        .source_errors
        .iter()
        .chain(state.harness.dsh.bundle.errors.iter())
        .chain(state.harness.opencode.bundle.source_errors.iter())
        .chain(state.harness.opencode.bundle.errors.iter())
    {
        view = view.child(
            crate::dynamic_text(error.clone())
                .key("settings-network-error")
                .font(type_::LABEL)
                .color(t.danger)
                .wrap(),
        );
    }
    view
}

fn general_view(state: &State, t: &Theme, lang: Lang) -> El {
    let mut theme_row = row()
        .key("settings-theme-row")
        .w_full()
        .center_y()
        .gap(6.0)
        .child(note(label(lang, "settingsTheme"), t));
    for mode in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
        let active = state.theme_mode == mode;
        theme_row = theme_row.child(choice_button(
            format!("theme-mode-{mode:?}").to_ascii_lowercase(),
            label(lang, mode.label_key()),
            active,
            t,
            move |state, _tx| {
                state.theme_mode = mode;
                crate::periph_ui::request(
                    state,
                    crate::periph::PeripheralOp::SavePreferences {
                        language: None,
                        theme_mode: Some(mode.as_config_str().to_string()),
                        link_open_method: None,
                        agent_link_intercept: None,
                    },
                );
            },
        ));
    }
    let mut language_row = row()
        .key("settings-language-row")
        .w_full()
        .center_y()
        .gap(6.0)
        .child(note(label(lang, "settingsLanguage"), t));
    for (lang_value, key, label_text) in [
        (Lang::ZhCn, "language-zh", label(lang, "languageChinese")),
        (Lang::EnUs, "language-en", "English".to_string()),
    ] {
        language_row = language_row.child(choice_button(
            key.to_string(),
            label_text,
            state.lang == lang_value,
            t,
            move |state, _tx| {
                state.lang = lang_value;
                crate::periph_ui::request(
                    state,
                    crate::periph::PeripheralOp::SavePreferences {
                        language: Some(lang_value.as_code().to_string()),
                        theme_mode: None,
                        link_open_method: None,
                        agent_link_intercept: None,
                    },
                );
            },
        ));
    }
    col()
        .key("settings-general")
        .w_full()
        .gap(10.0)
        .child(heading(label(lang, "settingsGeneral"), t))
        .child(note(label(lang, "settingsThemeDesc"), t))
        .child(highlight_if(state, "general.theme", t, theme_row))
        .child(note(label(lang, "settingsLanguageDesc"), t))
        .child(highlight_if(state, "general.language", t, language_row))
        .child(highlight_if(
            state,
            "general.reset",
            t,
            raw_text("重置偏好")
                .key("settings-reset-preferences")
                .role("button")
                .focusable(true)
                .font(type_::LABEL)
                .color(t.text_secondary)
                .on_press(|state: &mut State, _tx: &mut rune::Tx| {
                    state.theme_mode = ThemeMode::System;
                    state.lang = crate::i18n::detect_lang();
                    crate::periph_ui::request(
                        state,
                        crate::periph::PeripheralOp::SavePreferences {
                            language: Some(state.lang.as_code().to_string()),
                            theme_mode: Some("system".to_string()),
                            link_open_method: Some("middle".to_string()),
                            agent_link_intercept: Some(true),
                        },
                    );
                }),
        ))
}

fn shortcuts_view(t: &Theme, lang: Lang) -> El {
    let mac = cfg!(target_os = "macos");
    let mut list = col()
        .key("settings-shortcuts")
        .w_full()
        .gap(4.0)
        .child(heading(label(lang, "settingsShortcuts"), t));
    for command in CommandId::ALL {
        let shortcut = command
            .default_keybind()
            .map(|keybind| display_keybind(keybind, mac))
            .unwrap_or_else(|| "—".to_string());
        list = list.child(
            row()
                .key(format!("shortcut-{}", command.id()))
                .w_full()
                .justify_between()
                .center_y()
                .gap(8.0)
                .child(raw_text(label(lang, command.title_key())).font(type_::LABEL).color(t.text))
                .child(raw_text(shortcut).font(type_::LABEL).color(t.text_secondary)),
        );
    }
    list
}

fn workspace_group_view(state: &State, t: &Theme, lang: Lang) -> El {
    let mut list = col()
        .key("settings-workspace-group")
        .w_full()
        .gap(6.0)
        .child(heading(label(lang, "settingsWorkspace"), t));
    let visible = state.workspace.visible_workspaces();
    if visible.is_empty() {
        list = list.child(note(label(lang, "workspaceRecentEmpty"), t));
    }
    for (idx, workspace) in visible.iter().enumerate() {
        list = list.child(
            crate::dynamic_text(format!("{} — {}", workspace.name, workspace.path))
                .key(format!("settings-workspace-{idx}"))
                .font(type_::LABEL)
                .color(t.text),
        );
    }
    list
}

fn storage_view(snapshot: Option<&Snapshot>, t: &Theme, lang: Lang) -> El {
    let data_dir = snapshot.map(|snap| snap.data_dir.clone()).unwrap_or_default();
    col()
        .key("settings-storage")
        .w_full()
        .gap(6.0)
        .child(heading(label(lang, "storageTitle"), t))
        .child(
            raw_text(format!("{}: {}", label(lang, "environmentDiagnosticDataDir"), data_dir))
                .key("storage-data-dir")
                .font(type_::LABEL)
                .color(t.text_secondary),
        )
}

fn harness_view(state: &State, group: SettingsGroup, t: &Theme, lang: Lang) -> El {
    let (id, key, title_key, ready, note_text) = match group {
        SettingsGroup::Dsh => (
            crate::harness::HarnessId::Dsh,
            "settings-dsh",
            "settingsDsh",
            state.snapshot().map(|s| s.dsh_ready).unwrap_or(false),
            state.snapshot().map(|s| s.dsh_note.clone()).unwrap_or_default(),
        ),
        _ => (
            crate::harness::HarnessId::Opencode,
            "settings-opencode",
            "settingsOpencode",
            state.snapshot().map(|s| s.opencode_ready).unwrap_or(false),
            state.snapshot().map(|s| s.opencode_note.clone()).unwrap_or_default(),
        ),
    };
    let status = if ready {
        format!("{} · {}", label(lang, "statusReady"), crate::i18n::tr_live(&note_text))
    } else if note_text.trim().is_empty() {
        crate::i18n::tr_live("未就绪")
    } else {
        format!("未就绪 · {}", crate::i18n::tr_live(&note_text))
    };
    col()
        .key(key)
        .w_full()
        .gap(6.0)
        .child(heading(label(lang, title_key), t))
        .child(raw_text(status).key(format!("{key}-status")).font(type_::LABEL).color(if ready {
            t.success
        } else {
            t.text_secondary
        }))
        .child(
            raw_text(label(lang, "refresh"))
                .key(format!("{key}-refresh"))
                .role("button")
                .focusable(true)
                .font(type_::LABEL)
                .color(t.accent)
                .on_press(move |state: &mut State| {
                    crate::request_probe(state, false);
                    crate::request_harness(state, crate::harness::HarnessOp::Load { id });
                }),
        )
        .child(crate::harness_ui::harness_view(state, id, t, lang))
}

fn about_view(state: &State, t: &Theme, lang: Lang) -> El {
    let mut view = col()
        .key("settings-about")
        .w_full()
        .gap(6.0)
        .child(heading(label(lang, "settingsAbout"), t))
        .child(note(label(lang, "aboutTagline"), t))
        .child(note(label(lang, "aboutLicenseLine"), t));
    if let Some(info) = &state.periph.app_info {
        view = view
            .child(
                raw_text(format!("{} · {}", info.app_name, info.version))
                    .key("about-version")
                    .font(type_::LABEL)
                    .color(t.text),
            )
            .child(
                raw_text(if info.shell.is_empty() {
                    format!("{} · {}", info.os, info.arch)
                } else {
                    format!("{} · {} · {}", info.shell, info.os, info.arch)
                })
                .key("about-runtime")
                .font(type_::LABEL)
                .color(t.text_secondary),
            );
        if let Some(webview) = &info.webview_version {
            view = view.child(
                raw_text(format!("WebView {webview}"))
                    .key("about-webview")
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        }
        if !info.log_dir.is_empty() {
            view = view.child(
                raw_text(format!("日志目录：{}", info.log_dir))
                    .key("about-log-dir")
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        }
    }
    view = view
        .child(
            raw_text(format!(
                "{} · {}",
                label(lang, "aboutRepository"),
                label(lang, "aboutIssues")
            ))
            .key("about-links")
            .font(type_::LABEL)
            .color(t.text_secondary),
        )
        .child(
            row()
                .key("about-actions")
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    raw_text("刷新")
                        .key("about-refresh")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(|state: &mut State| {
                            crate::periph_ui::request(
                                state,
                                crate::periph::PeripheralOp::LoadAppInfo,
                            );
                        }),
                )
                .child(
                    raw_text("检查更新")
                        .key("about-check-update")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(|state: &mut State| {
                            let current = state
                                .periph
                                .app_info
                                .as_ref()
                                .map(|info| info.version.clone())
                                .unwrap_or_else(|| "0.0.0".to_string());
                            let data_root = state
                                .snapshot()
                                .map(|snap| snap.data_dir.clone())
                                .unwrap_or_default();
                            crate::periph_ui::request(
                                state,
                                crate::periph::PeripheralOp::CheckUpdate {
                                    data_root,
                                    current_version: current,
                                },
                            );
                        }),
                )
                .child(
                    raw_text("下载更新")
                        .key("about-download-update")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(|state: &mut State| {
                            let current = state
                                .periph
                                .app_info
                                .as_ref()
                                .map(|info| info.version.clone())
                                .unwrap_or_else(|| "0.0.0".to_string());
                            let data_root = state
                                .snapshot()
                                .map(|snap| snap.data_dir.clone())
                                .unwrap_or_default();
                            crate::periph_ui::request(
                                state,
                                crate::periph::PeripheralOp::DownloadUpdate {
                                    data_root,
                                    current_version: current,
                                },
                            );
                        }),
                )
                .child(
                    raw_text("安装更新")
                        .key("about-install-update")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(|state: &mut State| {
                            let current = state
                                .periph
                                .app_info
                                .as_ref()
                                .map(|info| info.version.clone())
                                .unwrap_or_else(|| "0.0.0".to_string());
                            let data_root = state
                                .snapshot()
                                .map(|snap| snap.data_dir.clone())
                                .unwrap_or_default();
                            let log_dir = state
                                .periph
                                .app_info
                                .as_ref()
                                .map(|info| info.log_dir.clone())
                                .unwrap_or_default();
                            crate::periph_ui::request(
                                state,
                                crate::periph::PeripheralOp::InstallUpdate {
                                    data_root,
                                    current_version: current,
                                    log_dir,
                                },
                            );
                        }),
                ),
        );
    if let Some(progress) = &state.update_progress
        && progress.active
    {
        view = view.child(
            row()
                .key("about-update-progress-row")
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    raw_text(progress.label())
                        .key("about-update-progress")
                        .font(type_::LABEL)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(
                    raw_text("取消")
                        .key("about-update-cancel")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.danger)
                        .on_press(|_state: &mut State| crate::update::cancel_download()),
                ),
        );
    }
    if let Some(update) = &state.periph.update_check {
        let status = update.summary();
        view = view.child(
            raw_text(status)
                .key("about-update-status")
                .font(type_::LABEL)
                .color(if update.available { t.success } else { t.text_secondary })
                .wrap(),
        );
        if let Some(notes) = &update.notes {
            view = view.child(
                raw_text(notes.clone())
                    .key("about-update-notes")
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .wrap(),
            );
        }
        if let Some(note) = &update.action_note {
            view = view.child(
                raw_text(note.clone())
                    .key("about-update-note")
                    .font(type_::LABEL)
                    .color(t.success)
                    .wrap(),
            );
        }
        if update.available {
            let hint = if update.install_ready {
                "更新包已通过签名校验，可启动安装器"
            } else if update.downloaded {
                "更新包已下载"
            } else {
                "点击「下载更新」获取并校验签名安装包"
            };
            view = view.child(
                raw_text(hint)
                    .key("about-update-install-note")
                    .font(type_::LABEL)
                    .color(t.text_muted),
            );
        }
    }
    view
}
