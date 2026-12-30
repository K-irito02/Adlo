//! Peripheral panels for the Rune shell: clipboard history overlay, system
//! monitor overlay and the plugin list tool panel (Slice 7).
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use rune::tok::type_;
use rune::{El, col, el, row};

use crate::State;
use crate::default_browser::DefaultBrowserStatus;
use crate::i18n::{Lang, t_lang};
use crate::periph::{
    AppInfoView, ClipboardItemView, ContentScriptDecisionView, PeripheralOp, PeripheralUpdate,
    PluginView, SysmonView, WslDetectionView,
};
use crate::shell::ToastKind;
use crate::theme::Theme;
use crate::update::UpdateCheckView;

fn raw_text(value: impl Into<String>) -> El {
    rune::text(crate::i18n::tr_live(&value.into()))
}

fn label(lang: Lang, key: &str) -> String {
    t_lang(lang, key)
}

#[derive(Default)]
pub struct PeripheralUiState {
    pub app_info: Option<AppInfoView>,
    pub prefs_applied: bool,
    pub clipboard: Vec<ClipboardItemView>,
    pub sysmon: Option<SysmonView>,
    pub plugins: Vec<PluginView>,
    pub content_scripts: Vec<ContentScriptDecisionView>,
    pub default_browser: Option<DefaultBrowserStatus>,
    pub default_browser_error: Option<String>,
    pub update_check: Option<UpdateCheckView>,
    pub wsl: Option<WslDetectionView>,
    pub wsl_error: Option<String>,
    pub media_session_note: Option<String>,
    pub media_session_error: Option<String>,
    pub plugin_doc_error: Option<String>,
    pub port_scan: Vec<crate::port_scan::PortScanEntry>,
    pub port_scan_error: Option<String>,
    pub error: Option<String>,
    pub clipboard_open: bool,
    pub sysmon_open: bool,
}

pub fn apply_update(state: &mut State, update: PeripheralUpdate) {
    match update {
        PeripheralUpdate::AppInfo(Ok(info)) => {
            if !state.periph.prefs_applied {
                state.periph.prefs_applied = true;
                if let Some(theme) =
                    info.theme_mode.as_deref().and_then(crate::theme::ThemeMode::from_config_str)
                {
                    state.theme_mode = theme;
                }
                if let Some(lang) = info.language.as_deref().and_then(crate::i18n::Lang::from_code)
                {
                    state.lang = lang;
                }
            }
            let version = info.version.clone();
            state.periph.app_info = Some(info);
            state.periph.error = None;
            if state.periph.update_check.is_none() && !version.is_empty() {
                let data_root =
                    state.snapshot().map(|snap| snap.data_dir.clone()).unwrap_or_default();
                if !data_root.is_empty() {
                    request(
                        state,
                        PeripheralOp::LoadStagedUpdate { data_root, current_version: version },
                    );
                }
            }
        },
        PeripheralUpdate::AppInfo(Err(error)) => {
            state.periph.error = Some(error);
        },
        PeripheralUpdate::Clipboard(Ok(items)) => {
            state.periph.clipboard = items;
            state.periph.error = None;
        },
        PeripheralUpdate::Clipboard(Err(error)) => {
            state.periph.error = Some(error.clone());
            state.shell.push_toast(error, ToastKind::Error);
        },
        PeripheralUpdate::Sysmon(Ok(view)) => {
            state.periph.sysmon = Some(view);
            state.periph.error = None;
        },
        PeripheralUpdate::Sysmon(Err(error)) => {
            state.periph.error = Some(error.clone());
            state.shell.push_toast(error, ToastKind::Error);
        },
        PeripheralUpdate::Plugins(Ok(plugins)) => {
            state.periph.plugins = plugins;
            state.periph.error = None;
        },
        PeripheralUpdate::Plugins(Err(error)) => {
            state.periph.error = Some(error.clone());
            state.shell.push_toast(error, ToastKind::Error);
        },
        PeripheralUpdate::ContentScripts(Ok(decisions)) => {
            state.periph.content_scripts = decisions;
            state.periph.error = None;
        },
        PeripheralUpdate::ContentScripts(Err(error)) => {
            state.periph.error = Some(error.clone());
            state.shell.push_toast(error, ToastKind::Error);
        },
        PeripheralUpdate::DefaultBrowser(Ok(status)) => {
            state.periph.default_browser = Some(status);
            state.periph.default_browser_error = None;
        },
        PeripheralUpdate::DefaultBrowser(Err(error)) => {
            state.periph.default_browser_error = Some(error.clone());
            state.shell.push_toast(error, ToastKind::Error);
        },
        PeripheralUpdate::Update(Ok(view)) => {
            state.periph.update_check = Some(view);
        },
        PeripheralUpdate::Update(Err(error)) => {
            state.shell.push_toast(error, ToastKind::Error);
        },
        PeripheralUpdate::Wsl(Ok(view)) => {
            state.terminals.reconcile_wsl_profiles(&view.distros);
            state.periph.wsl = Some(view);
            state.periph.wsl_error = None;
        },
        PeripheralUpdate::Wsl(Err(error)) => {
            state.periph.wsl_error = Some(error.clone());
            state.shell.push_toast(error, ToastKind::Error);
        },
        PeripheralUpdate::MediaSession(Ok(note)) => {
            state.periph.media_session_note = Some(note);
            state.periph.media_session_error = None;
        },
        PeripheralUpdate::MediaSession(Err(error)) => {
            state.periph.media_session_error = Some(error.clone());
            state.shell.push_toast(error, ToastKind::Error);
        },
        PeripheralUpdate::LocalSpec(Ok(path)) => {
            state.periph.plugin_doc_error = None;
            let path = std::path::Path::new(&path);
            match (path.parent(), path.file_name().and_then(|name| name.to_str())) {
                (Some(parent), Some(name)) => crate::workspace_ui::open_file(
                    state,
                    parent.to_string_lossy().into_owned(),
                    name.to_string(),
                ),
                _ => {
                    state.periph.plugin_doc_error =
                        Some(label(state.lang, "pluginDevDocOpenFailed"));
                },
            }
        },
        PeripheralUpdate::LocalSpec(Err(error)) => {
            state.periph.plugin_doc_error = Some(error.clone());
            state.shell.push_toast(error, ToastKind::Error);
        },
        PeripheralUpdate::PortScan(Ok(entries)) => {
            state.periph.port_scan = entries;
            state.periph.port_scan_error = None;
        },
        PeripheralUpdate::PortScan(Err(error)) => {
            state.periph.port_scan_error = Some(error.clone());
            state.shell.push_toast(error, ToastKind::Error);
        },
    }
}

pub fn request(state: &mut State, op: PeripheralOp) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if state.base_url.is_none() {
            state.periph.error = Some("adl-server 未连接".to_string());
            return;
        }
        state.last_message = Some(op.busy_label().to_string());
        state.periph_queue.push_back(op);
        start_next(state);
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (state, op);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn start_next(state: &mut State) {
    if state.periph_inflight {
        return;
    }
    let Some(base_url) = state.base_url.clone() else {
        return;
    };
    let Some(op) = state.periph_queue.pop_front() else {
        return;
    };
    state.periph_inflight = true;
    state.periph_latest.request((op, base_url), |(op, base_url)| {
        let update = crate::periph::run(&base_url, &op);
        (op, update)
    });
}

pub fn open_clipboard(state: &mut State) {
    state.periph.clipboard_open = true;
    state.periph.sysmon_open = false;
    request(state, PeripheralOp::LoadClipboard);
}

pub fn open_sysmon(state: &mut State) {
    state.periph.sysmon_open = true;
    state.periph.clipboard_open = false;
    request(state, PeripheralOp::LoadSysmon);
}

pub fn plugins_view(state: &State, t: &Theme, lang: Lang) -> El {
    let header = row()
        .key("plugins-header")
        .w_full()
        .justify_between()
        .center_y()
        .gap(6.0)
        .child(
            raw_text(label(lang, "toolPlugins"))
                .key("plugins-title")
                .font(type_::BODY)
                .color(t.text)
                .grow(1.0),
        )
        .child(
            raw_text(label(lang, "pluginDevDoc"))
                .key("plugins-dev-doc")
                .role("button")
                .focusable(true)
                .font(type_::LABEL)
                .color(t.accent)
                .on_press(|state: &mut State| request(state, PeripheralOp::LocalSpecDoc)),
        )
        .child(
            raw_text("刷新")
                .key("plugins-refresh")
                .role("button")
                .focusable(true)
                .font(type_::LABEL)
                .color(t.accent)
                .on_press(|state: &mut State| request(state, PeripheralOp::LoadPlugins)),
        );
    let mut body = col().key("plugins-panel").w_full().gap(6.0).child(header);
    if let Some(error) = &state.periph.plugin_doc_error {
        body = body.child(
            crate::dynamic_text(error.clone())
                .key("plugins-dev-doc-error")
                .font(type_::LABEL)
                .color(t.danger)
                .wrap(),
        );
    }
    if let Some(error) = &state.periph.error {
        body = body.child(
            crate::dynamic_text(error.clone())
                .key("plugins-error")
                .font(type_::LABEL)
                .color(t.danger)
                .wrap(),
        );
    }
    if state.periph.plugins.is_empty() {
        body = body.child(
            raw_text("暂无插件").key("plugins-empty").font(type_::LABEL).color(t.text_secondary),
        );
    }
    let mut list = col().key("plugins-list").w_full().gap(4.0);
    for (idx, plugin) in state.periph.plugins.iter().enumerate() {
        let detail = format!(
            "{} {} · {}{}",
            plugin.name,
            plugin.version,
            plugin.status,
            if plugin.builtin { crate::i18n::tr_live(" · 内置") } else { String::new() }
        );
        let plugin_id = plugin.id.clone();
        let toggle_id = plugin.id.clone();
        let toggle_status = if plugin.status == "enabled" { "disabled" } else { "enabled" };
        let toggle_label = if plugin.status == "enabled" { "禁用" } else { "启用" };
        let stop_id = plugin.id.clone();
        let uninstall_id = plugin.id.clone();
        list = list.child(
            col()
                .key(format!("plugin-row-{idx}"))
                .w_full()
                .gap(2.0)
                .child(
                    crate::dynamic_text(detail)
                        .key(format!("plugin-{}-{}", plugin_id, idx))
                        .font(type_::LABEL)
                        .color(t.text),
                )
                .child(
                    crate::dynamic_text(plugin.id.clone())
                        .key(format!("plugin-id-{idx}"))
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                )
                .child(
                    row()
                        .key(format!("plugin-actions-{idx}"))
                        .gap(6.0)
                        .center_y()
                        .child(
                            raw_text(toggle_label)
                                .key(format!("plugin-toggle-{idx}"))
                                .role("button")
                                .focusable(true)
                                .font(type_::LABEL)
                                .color(t.accent)
                                .on_press(move |state: &mut State| {
                                    request(
                                        state,
                                        PeripheralOp::PluginStatus {
                                            id: toggle_id.clone(),
                                            status: toggle_status.to_string(),
                                        },
                                    );
                                }),
                        )
                        .child(
                            raw_text("停止")
                                .key(format!("plugin-stop-{idx}"))
                                .role("button")
                                .focusable(true)
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .on_press(move |state: &mut State| {
                                    request(
                                        state,
                                        PeripheralOp::PluginStatus {
                                            id: stop_id.clone(),
                                            status: "stopped".to_string(),
                                        },
                                    );
                                }),
                        )
                        .child(
                            raw_text("卸载")
                                .key(format!("plugin-uninstall-{idx}"))
                                .role("button")
                                .focusable(true)
                                .font(type_::LABEL)
                                .color(t.danger)
                                .on_press(move |state: &mut State| {
                                    request(
                                        state,
                                        PeripheralOp::PluginUninstall { id: uninstall_id.clone() },
                                    );
                                }),
                        ),
                ),
        );
    }
    let tab_url = crate::browser_snapshot(state).tab_url;
    let check_url = tab_url.clone();
    let mut content = col()
        .key("plugins-content-scripts")
        .w_full()
        .gap(4.0)
        .child(
            row()
                .key("plugins-content-scripts-header")
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    raw_text("内容脚本判定")
                        .key("plugins-content-scripts-title")
                        .font(type_::LABEL)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(
                    raw_text("判定当前页")
                        .key("plugins-content-scripts-check")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(if tab_url.is_empty() { t.text_muted } else { t.accent })
                        .on_press(move |state: &mut State| {
                            let url = check_url.clone();
                            if url.is_empty() {
                                return;
                            }
                            let ids: Vec<String> =
                                state.periph.plugins.iter().map(|p| p.id.clone()).collect();
                            state.last_message = Some(crate::i18n::tr_live("判定插件内容脚本"));
                            request(state, PeripheralOp::ContentScripts { url, ids });
                        }),
                ),
        )
        .child(
            raw_text(if tab_url.is_empty() {
                "当前没有活动浏览器标签页".to_string()
            } else {
                format!("目标页面：{tab_url}")
            })
            .key("plugins-content-scripts-url")
            .font(type_::LABEL)
            .color(t.text_secondary)
            .truncate(),
        );
    for (idx, decision) in state.periph.content_scripts.iter().enumerate() {
        let detail = if decision.injected {
            format!(
                "{} · {}",
                decision.plugin_id,
                crate::i18n::tr_live(&format!("可注入 {} 段脚本", decision.evals.len()))
            )
        } else {
            format!(
                "{} · {}",
                decision.plugin_id,
                crate::i18n::tr_live(&format!(
                    "跳过（{}）",
                    decision.reason.clone().unwrap_or_else(|| "unknown".to_string())
                ))
            )
        };
        let evals = decision.evals.clone();
        let eval_count = decision.evals.len();
        content = content.child(
            row()
                .key(format!("plugin-content-script-row-{idx}"))
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    crate::dynamic_text(detail)
                        .key(format!("plugin-content-script-{idx}"))
                        .font(type_::LABEL)
                        .color(if decision.injected { t.text } else { t.text_secondary })
                        .grow(1.0),
                )
                .child(
                    raw_text("注入")
                        .key(format!("plugin-content-script-inject-{idx}"))
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(if decision.injected && eval_count > 0 {
                            t.accent
                        } else {
                            t.text_muted
                        })
                        .on_press(move |state: &mut State| {
                            let Some(client) = &state.browser else {
                                state.shell.push_toast(
                                    crate::i18n::tr_live("浏览器引擎未连接，无法注入内容脚本"),
                                    ToastKind::Error,
                                );
                                return;
                            };
                            for eval in &evals {
                                client.cdp_call(
                                    "Runtime.evaluate".to_string(),
                                    serde_json::json!({ "expression": eval }),
                                );
                            }
                            state.shell.push_toast(
                                crate::i18n::tr_live(&format!("已发送 {} 段内容脚本", evals.len())),
                                ToastKind::Success,
                            );
                        }),
                ),
        );
    }
    let mut scroll_body = col().key("plugins-scroll").w_full().gap(8.0);
    scroll_body = scroll_body.child(list).child(content);
    body.child(scroll_body.scroll(rune::ScrollSpec { stick_bottom: false }))
}

fn overlay_shell(key: &'static str, close_key: &'static str, t: &Theme, card: El) -> El {
    el().key(key).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(t.bg_overlay).center().child(
        card.child(
            row().key(close_key).w_full().justify_end().child(
                raw_text("关闭")
                    .key(format!("{close_key}-button"))
                    .role("button")
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(t.accent)
                    .on_press(|state: &mut State| {
                        state.periph.clipboard_open = false;
                        state.periph.sysmon_open = false;
                    }),
            ),
        ),
    )
}

pub fn clipboard_overlay(state: &State, t: &Theme, _lang: Lang) -> El {
    let mut card = col()
        .key("clipboard-overlay-card")
        .role("dialog")
        .label(crate::i18n::tr_live("剪贴板历史"))
        .w(520.0)
        .padding(18.0)
        .gap(8.0)
        .radius(12.0)
        .fill(t.surface_raised)
        .border(1.0, t.border)
        .child(
            row()
                .key("clipboard-overlay-header")
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    raw_text(format!("剪贴板历史（{}）", state.periph.clipboard.len()))
                        .key("clipboard-title")
                        .font(type_::BODY)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(
                    raw_text("刷新")
                        .key("clipboard-refresh")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(|state: &mut State| {
                            request(state, PeripheralOp::LoadClipboard);
                        }),
                )
                .child(
                    raw_text("清空")
                        .key("clipboard-clear")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.text_secondary)
                        .on_press(|state: &mut State| {
                            request(state, PeripheralOp::ClipboardClear);
                        }),
                ),
        );
    if state.periph.clipboard.is_empty() {
        card = card.child(
            raw_text("暂无剪贴板记录")
                .key("clipboard-empty")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    let mut list = col().key("clipboard-list").w_full().gap(4.0);
    for (idx, item) in state.periph.clipboard.iter().enumerate() {
        let source = item.source_app.clone().unwrap_or_default();
        let detail = if source.is_empty() {
            format!("[{}] {}", item.kind, item.preview)
        } else {
            format!("[{}] {} · {}", item.kind, item.preview, source)
        };
        let write_id = item.id.clone();
        let remove_id = item.id.clone();
        list = list.child(
            row()
                .key(format!("clipboard-row-{idx}"))
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    crate::dynamic_text(detail)
                        .key(format!("clipboard-item-{idx}"))
                        .font(type_::LABEL)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(
                    raw_text("写回")
                        .key(format!("clipboard-write-{idx}"))
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(move |state: &mut State| {
                            request(state, PeripheralOp::ClipboardWrite { id: write_id.clone() });
                        }),
                )
                .child(
                    raw_text("移除")
                        .key(format!("clipboard-remove-{idx}"))
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.text_secondary)
                        .on_press(move |state: &mut State| {
                            request(state, PeripheralOp::ClipboardRemove { id: remove_id.clone() });
                        }),
                ),
        );
    }
    card = card.child(list.scroll(rune::ScrollSpec { stick_bottom: false }));
    overlay_shell("clipboard-overlay", "clipboard-close", t, card)
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.1} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub fn sysmon_overlay(state: &State, t: &Theme, _lang: Lang) -> El {
    let mut card = col()
        .key("sysmon-overlay-card")
        .role("dialog")
        .label(crate::i18n::tr_live("系统监控"))
        .w(520.0)
        .padding(18.0)
        .gap(8.0)
        .radius(12.0)
        .fill(t.surface_raised)
        .border(1.0, t.border)
        .child(
            row()
                .key("sysmon-overlay-header")
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    raw_text("系统监控")
                        .key("sysmon-title")
                        .font(type_::BODY)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(
                    raw_text("刷新")
                        .key("sysmon-refresh")
                        .role("button")
                        .focusable(true)
                        .font(type_::LABEL)
                        .color(t.accent)
                        .on_press(|state: &mut State| {
                            request(state, PeripheralOp::LoadSysmon);
                        }),
                ),
        );
    if let Some(view) = &state.periph.sysmon {
        let summary = format!(
            "CPU {:.1}% · 内存 {} / {} · Swap {} / {} · 运行 {}s",
            view.cpu_total,
            format_bytes(view.memory_used),
            format_bytes(view.memory_total),
            format_bytes(view.swap_used),
            format_bytes(view.swap_total),
            view.uptime_secs
        );
        card = card.child(raw_text(summary).key("sysmon-summary").font(type_::LABEL).color(t.text));
        let mut proc_list = col().key("sysmon-processes").w_full().gap(2.0);
        for (idx, proc_item) in view.processes.iter().take(10).enumerate() {
            proc_list = proc_list.child(
                raw_text(format!(
                    "{} ({}) · CPU {:.1}% · {}",
                    proc_item.name,
                    proc_item.pid,
                    proc_item.cpu_usage,
                    format_bytes(proc_item.memory)
                ))
                .key(format!("sysmon-process-{idx}"))
                .font(type_::LABEL)
                .color(t.text_secondary),
            );
        }
        card = card.child(proc_list);
        for (idx, disk) in view.disks.iter().enumerate() {
            card = card.child(
                raw_text(format!(
                    "磁盘 {} · 可用 {} / {}",
                    disk.mount,
                    format_bytes(disk.available),
                    format_bytes(disk.total)
                ))
                .key(format!("sysmon-disk-{idx}"))
                .font(type_::LABEL)
                .color(t.text_secondary),
            );
        }
        for (idx, net) in view.networks.iter().take(4).enumerate() {
            card = card.child(
                raw_text(format!(
                    "网络 {} · ↓ {}/s · ↑ {}/s",
                    net.name,
                    format_bytes(net.rx_bps),
                    format_bytes(net.tx_bps)
                ))
                .key(format!("sysmon-net-{idx}"))
                .font(type_::LABEL)
                .color(t.text_secondary),
            );
        }
    } else {
        card = card.child(
            raw_text("暂无监控数据").key("sysmon-empty").font(type_::LABEL).color(t.text_secondary),
        );
    }
    overlay_shell("sysmon-overlay", "sysmon-close", t, card)
}
