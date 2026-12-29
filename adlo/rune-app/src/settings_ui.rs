//! Settings group content for the Rune shell (Slice 5 incremental).

use rune::tok::type_;
use rune::{Color, El, col, row};

use crate::State;
use crate::commands::{CommandId, display_keybind};
use crate::i18n::{Lang, t_lang};
use crate::model::Snapshot;
use crate::shell::SettingsGroup;
use crate::theme::{Theme, ThemeMode};

fn raw_text(value: impl Into<String>) -> El {
    rune::text(value.into())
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

fn placeholder(key: &'static str, lang: Lang, t: &Theme) -> El {
    col().key(key).gap(6.0).child(heading(label(lang, "quickSkillsComingSoon"), t))
}

pub fn group_content(
    state: &State,
    snapshot: Option<&Snapshot>,
    group: SettingsGroup,
    t: &Theme,
    lang: Lang,
) -> El {
    match group {
        SettingsGroup::General => general_view(state, t, lang),
        SettingsGroup::Shortcuts => shortcuts_view(t, lang),
        SettingsGroup::Workspace => workspace_group_view(state, t, lang),
        SettingsGroup::Storage => storage_view(snapshot, t, lang),
        SettingsGroup::Dsh => harness_view(state, SettingsGroup::Dsh, t, lang),
        SettingsGroup::Opencode => harness_view(state, SettingsGroup::Opencode, t, lang),
        SettingsGroup::About => about_view(state, t, lang),
        SettingsGroup::Browser => browser_view(state, t, lang),
        SettingsGroup::OpenMethod => open_method_view(t, lang),
        SettingsGroup::Terminal => terminal_group_view(state, t, lang),
        SettingsGroup::Network => network_view(state, t, lang),
        SettingsGroup::Environment => placeholder("settings-environment-placeholder", lang, t),
    }
}

fn browser_view(state: &State, t: &Theme, lang: Lang) -> El {
    let cef = state.snapshot().map(|snap| snap.cef.clone()).unwrap_or_default();
    col()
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
}

fn open_method_view(t: &Theme, lang: Lang) -> El {
    col()
        .key("settings-open-method")
        .w_full()
        .gap(6.0)
        .child(heading(label(lang, "settingsOpenMethod"), t))
        .child(note(label(lang, "settingsAgentDesktopOnlyHint"), t))
        .child(
            raw_text(label(lang, "quickSkillsComingSoon"))
                .key("settings-open-method-placeholder")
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
    col()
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
        )
}

fn network_view(state: &State, t: &Theme, lang: Lang) -> El {
    let (dsh_ready, dsh_note, opencode_ready, opencode_note) = state
        .snapshot()
        .map(|snap| {
            (snap.dsh_ready, snap.dsh_note.clone(), snap.opencode_ready, snap.opencode_note.clone())
        })
        .unwrap_or((false, String::new(), false, String::new()));
    col()
        .key("settings-network")
        .w_full()
        .gap(6.0)
        .child(heading(label(lang, "settingsNetwork"), t))
        .child(
            raw_text(format!("{}: {} {}", label(lang, "settingsDsh"), dsh_ready, dsh_note))
                .key("settings-network-dsh")
                .font(type_::LABEL)
                .color(t.text_secondary),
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
            raw_text(label(lang, "quickSkillsComingSoon"))
                .key("settings-network-placeholder")
                .font(type_::LABEL)
                .color(t.text_secondary),
        )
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
        .child(theme_row)
        .child(note(label(lang, "settingsLanguageDesc"), t))
        .child(language_row)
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
            raw_text(format!("{} — {}", workspace.name, workspace.path))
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
        format!("{} · {}", label(lang, "statusReady"), note_text)
    } else {
        label(lang, "approvalPendingCount")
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
            raw_text("刷新")
                .key("about-refresh")
                .role("button")
                .focusable(true)
                .font(type_::LABEL)
                .color(t.accent)
                .on_press(|state: &mut State| {
                    crate::periph_ui::request(state, crate::periph::PeripheralOp::LoadAppInfo);
                }),
        );
    view
}
