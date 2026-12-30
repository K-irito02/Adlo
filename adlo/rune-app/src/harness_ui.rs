//! Harness version management UI for settings DSH / OpenCode groups (Slice 5).
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use rune::tok::type_;
use rune::{El, TextEdit, col, row, text_input};

use crate::State;
use crate::harness::{HarnessBundle, HarnessId, HarnessOp, HarnessUpdate};
use crate::i18n::Lang;
use crate::theme::Theme;

fn raw_text(value: impl Into<String>) -> El {
    rune::text(crate::i18n::tr_live(&value.into()))
}

#[derive(Default)]
pub struct HarnessPanel {
    pub bundle: HarnessBundle,
    pub error: Option<String>,
    pub loaded: bool,
}

#[derive(Default)]
pub struct HarnessUiState {
    pub dsh: HarnessPanel,
    pub opencode: HarnessPanel,
    pub version_input: TextEdit,
    pub mirror_input: TextEdit,
    pub test_url_input: TextEdit,
}

impl HarnessUiState {
    pub fn panel(&self, id: HarnessId) -> &HarnessPanel {
        match id {
            HarnessId::Dsh => &self.dsh,
            HarnessId::Opencode => &self.opencode,
        }
    }

    pub fn panel_mut(&mut self, id: HarnessId) -> &mut HarnessPanel {
        match id {
            HarnessId::Dsh => &mut self.dsh,
            HarnessId::Opencode => &mut self.opencode,
        }
    }
}

pub fn apply_update(state: &mut State, update: HarnessUpdate) {
    let panel = state.harness.panel_mut(update.id);
    panel.loaded = true;
    panel.bundle = update.bundle;
    panel.error = update.error;
}

fn action_button(
    key: String,
    label: &'static str,
    color: rune::Color,
    on_press: impl Fn(&mut State, &mut rune::Tx) + 'static,
) -> El {
    raw_text(label)
        .key(key)
        .role("button")
        .focusable(true)
        .font(type_::LABEL)
        .color(color)
        .on_press(on_press)
}

pub fn harness_view(state: &State, id: HarnessId, t: &Theme, _lang: Lang) -> El {
    let seg = id.segment();
    let k = |name: &str| format!("{seg}-{name}");
    let panel = state.harness.panel(id);
    let bundle = &panel.bundle;
    let mut view = col()
        .key(k("settings"))
        .w_full()
        .gap(6.0)
        .child(
            raw_text(format!("{} 版本管理", id.label()))
                .key(k("title"))
                .font(type_::BODY)
                .color(t.text),
        )
        .child(
            row()
                .key(k("toolbar"))
                .w_full()
                .center_y()
                .gap(6.0)
                .child(action_button(k("refresh"), "刷新", t.accent, move |state, _tx| {
                    crate::request_harness(state, HarnessOp::Load { id });
                }))
                .child(action_button(k("update"), "更新", t.accent, move |state, _tx| {
                    crate::request_harness(state, HarnessOp::Update { id });
                }))
                .child(action_button(
                    k("reinstall"),
                    "重装",
                    t.text_secondary,
                    move |state, _tx| {
                        crate::request_harness(state, HarnessOp::Reinstall { id });
                    },
                )),
        );
    if id == HarnessId::Dsh {
        view = view.child(
            row()
                .key(k("runtime-row"))
                .w_full()
                .center_y()
                .gap(6.0)
                .child(action_button(k("open"), "启动 DSH", t.accent, move |state, _tx| {
                    crate::request_harness(state, HarnessOp::OpenDsh { force: false });
                }))
                .child(action_button(k("restart"), "重启 DSH", t.accent, move |state, _tx| {
                    crate::request_harness(state, HarnessOp::RestartDsh);
                })),
        );
    }
    if let Some(error) = &panel.error {
        view = view.child(
            crate::dynamic_text(error.clone())
                .key(k("action-error"))
                .font(type_::LABEL)
                .color(t.danger)
                .wrap(),
        );
    }
    if let Some(note) = &bundle.action_note {
        view = view.child(
            crate::dynamic_text(note.clone())
                .key(k("action-note"))
                .font(type_::LABEL)
                .color(t.success)
                .wrap(),
        );
    }
    if let Some(status) = &bundle.status {
        let selected =
            status.current_selected.clone().unwrap_or_else(|| crate::i18n::tr_live("未选中"));
        view = view.child(
            raw_text(format!(
                "当前 {} · 已装 {} · 最新 {} · {}",
                selected,
                status.installed.len(),
                status.latest_available.clone().unwrap_or_else(|| "—".to_string()),
                crate::i18n::tr_live(if status.has_update { "有更新" } else { "已最新" })
            ))
            .key(k("version-status"))
            .font(type_::LABEL)
            .color(t.text)
            .wrap(),
        );
        if let Some(pre) = &status.prerelease_available {
            view = view.child(
                raw_text(format!(
                    "预发布 {pre} · {}",
                    crate::i18n::tr_live(if status.has_prerelease_update {
                        "可尝鲜"
                    } else {
                        "已最新"
                    })
                ))
                .key(k("version-prerelease"))
                .font(type_::LABEL)
                .color(t.text_secondary),
            );
        }
        let mut installed = col().key(k("installed-list")).w_full().gap(2.0);
        for (idx, version) in status.installed.iter().enumerate() {
            let active = status.current_selected.as_deref() == Some(version.as_str());
            let revert_version = version.clone();
            let uninstall_version = version.clone();
            installed = installed.child(
                row()
                    .key(k(&format!("installed-row-{idx}")))
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(
                        raw_text(format!("{version}{}", if active { " · 当前" } else { "" }))
                            .key(k(&format!("installed-version-{idx}")))
                            .font(type_::LABEL)
                            .color(if active { t.text } else { t.text_secondary })
                            .grow(1.0),
                    )
                    .child(action_button(
                        k(&format!("revert-{idx}")),
                        "切换",
                        if active { t.text_muted } else { t.accent },
                        move |state, _tx| {
                            crate::request_harness(
                                state,
                                HarnessOp::Revert { id, version: revert_version.clone() },
                            );
                        },
                    ))
                    .child(action_button(
                        k(&format!("uninstall-{idx}")),
                        "卸载",
                        t.danger,
                        move |state, _tx| {
                            crate::request_harness(
                                state,
                                HarnessOp::Uninstall { id, version: uninstall_version.clone() },
                            );
                        },
                    )),
            );
        }
        view = view.child(installed);
    } else if panel.loaded {
        view = view.child(
            raw_text("暂无版本状态")
                .key(k("version-empty"))
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }
    if let Some(source) = &bundle.source {
        let mut source_col = col().key(k("source")).w_full().gap(4.0).child(
            raw_text(if id == HarnessId::Dsh {
                "下载源与运行态".to_string()
            } else {
                "版本来源".to_string()
            })
            .key(k("source-title"))
            .font(type_::LABEL)
            .color(t.text),
        );
        if let Some(mode) = &source.version_source_mode {
            source_col = source_col.child(
                raw_text(format!(
                    "来源偏好 {mode} · 实际 {} · 宿主 {}",
                    source.effective.clone().unwrap_or_else(|| "—".to_string()),
                    source.host_version.clone().unwrap_or_else(|| "—".to_string())
                ))
                .key(k("source-effective"))
                .font(type_::LABEL)
                .color(t.text_secondary),
            );
        }
        let mode_buttons_id = id;
        let mut mode_row = row().key(k("source-mode-row")).w_full().center_y().gap(6.0);
        for mode in ["auto", "system", "host"] {
            let active = source.version_source_mode.as_deref() == Some(mode);
            let mode_owned = mode.to_string();
            mode_row = mode_row.child(
                raw_text(mode)
                    .key(k(&format!("source-mode-{mode}")))
                    .role("button")
                    .label(mode)
                    .checked(active)
                    .focusable(true)
                    .font(type_::LABEL)
                    .color(if active { t.text } else { t.accent })
                    .on_press(move |state: &mut State, _tx: &mut rune::Tx| match mode_buttons_id {
                        HarnessId::Dsh => crate::request_harness(
                            state,
                            HarnessOp::SaveDshSource {
                                version_source: Some(mode_owned.clone()),
                                source_mode: None,
                                dsh_mirror: None,
                            },
                        ),
                        HarnessId::Opencode => crate::request_harness(
                            state,
                            HarnessOp::SaveOpencodeSource { mode: mode_owned.clone() },
                        ),
                    }),
            );
        }
        source_col = source_col.child(mode_row);
        if let Some(path) = &source.system_path {
            source_col = source_col.child(
                raw_text(format!(
                    "系统安装：{} {}",
                    path,
                    source.system_version.clone().unwrap_or_default()
                ))
                .key(k("source-system"))
                .font(type_::LABEL)
                .color(t.text_secondary)
                .truncate(),
            );
        }
        if let Some(running) = &source.running {
            source_col = source_col.child(
                raw_text(format!(
                    "运行中：{}{}{}",
                    running.url,
                    if running.managed { " · 宿主托管" } else { " · 外部进程" },
                    running
                        .version
                        .as_ref()
                        .map(|version| format!(" · {version}"))
                        .unwrap_or_default()
                ))
                .key(k("source-running"))
                .font(type_::LABEL)
                .color(t.success)
                .truncate(),
            );
        } else if source.starting {
            source_col = source_col.child(
                raw_text("启动中…")
                    .key(k("source-starting"))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        } else if id == HarnessId::Dsh {
            source_col = source_col.child(
                raw_text("未运行")
                    .key(k("source-not-running"))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        }
        if id == HarnessId::Dsh {
            if let Some(registry) = &source.npm_registry {
                source_col = source_col.child(
                    crate::dynamic_text(format!(
                        "registry {registry}{}",
                        if let Some(mirror) = &source.dsh_mirror {
                            format!(" · mirror {mirror}")
                        } else {
                            String::new()
                        }
                    ))
                    .key(k("source-registry"))
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .truncate(),
                );
            }
            if let Some(proxy_mode) = &source.proxy_mode {
                source_col = source_col.child(
                    raw_text(format!(
                        "代理 {proxy_mode}{}{}",
                        source
                            .proxy_endpoint
                            .as_ref()
                            .map(|endpoint| format!(" · {endpoint}"))
                            .unwrap_or_default(),
                        if source.proxy_auto_fallback { " · 已自动改为直连" } else { "" }
                    ))
                    .key(k("source-proxy"))
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .truncate(),
                );
            }
            source_col = source_col.child(
                row()
                    .key(k("mirror-row"))
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(
                        text_input(&state.harness.mirror_input, type_::LABEL.mono())
                            .key(k("mirror-input"))
                            .label(crate::i18n::tr_live("镜像地址"))
                            .placeholder(
                                crate::i18n::tr_live("dsh mirror（留空清空）"),
                                t.text_secondary,
                            )
                            .color(t.text)
                            .grow(1.0)
                            .h(30.0)
                            .padding(6.0)
                            .radius(6.0)
                            .fill(t.bg_input)
                            .on_edit(|state: &mut State| &mut state.harness.mirror_input),
                    )
                    .child(action_button(
                        k("mirror-save"),
                        "保存镜像",
                        t.accent,
                        move |state, _tx| {
                            crate::request_harness(
                                state,
                                HarnessOp::SaveDshSource {
                                    version_source: None,
                                    source_mode: None,
                                    dsh_mirror: Some(state.harness.mirror_input.text.clone()),
                                },
                            );
                        },
                    )),
            );
            source_col = source_col.child(
                row()
                    .key(k("test-row"))
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(
                        text_input(&state.harness.test_url_input, type_::LABEL.mono())
                            .key(k("test-input"))
                            .label(crate::i18n::tr_live("测试 URL"))
                            .placeholder(
                                crate::i18n::tr_live("输入要测试的下载源 URL"),
                                t.text_secondary,
                            )
                            .color(t.text)
                            .grow(1.0)
                            .h(30.0)
                            .padding(6.0)
                            .radius(6.0)
                            .fill(t.bg_input)
                            .on_edit(|state: &mut State| &mut state.harness.test_url_input),
                    )
                    .child(action_button(
                        k("test-button"),
                        "测试",
                        t.accent,
                        move |state, _tx| {
                            let url = state.harness.test_url_input.text.trim().to_string();
                            if url.is_empty() {
                                return;
                            }
                            crate::request_harness(state, HarnessOp::TestDshSource { url });
                        },
                    )),
            );
            if let Some(test) = &bundle.test_result {
                let detail = if test.reachable {
                    format!(
                        "可达 · {} ms",
                        test.latency_ms.map(|ms| ms.to_string()).unwrap_or_else(|| "—".to_string())
                    )
                } else {
                    format!(
                        "不可达{}{}",
                        test.error_kind
                            .as_ref()
                            .map(|kind| format!(" · {kind}"))
                            .unwrap_or_default(),
                        test.http_status.map(|code| format!(" · HTTP {code}")).unwrap_or_default()
                    )
                };
                source_col = source_col.child(
                    raw_text(detail)
                        .key(k("test-result"))
                        .font(type_::LABEL)
                        .color(if test.reachable { t.success } else { t.danger }),
                );
            }
            if let Some(error) = &bundle.test_error {
                source_col = source_col.child(
                    crate::dynamic_text(error.clone())
                        .key(k("test-error"))
                        .font(type_::LABEL)
                        .color(t.danger)
                        .wrap(),
                );
            }
        }
        if id == HarnessId::Opencode
            && let Some(isolated) = source.isolated_session_db
        {
            source_col = source_col.child(
                raw_text(format!(
                    "独立会话库：{}",
                    crate::i18n::tr_live(if isolated { "开" } else { "关" })
                ))
                .key(k("isolated-session-db-toggle"))
                .role("button")
                .label(crate::i18n::tr_live("独立会话库"))
                .checked(isolated)
                .focusable(true)
                .font(type_::LABEL)
                .color(t.accent)
                .on_press(move |state: &mut State, _tx: &mut rune::Tx| {
                    crate::request_harness(
                        state,
                        HarnessOp::SetIsolatedSessionDb { enabled: !isolated },
                    );
                }),
            );
        }
        view = view.child(source_col);
    }
    for (idx, error) in bundle.source_errors.iter().enumerate() {
        view = view.child(
            crate::dynamic_text(error.clone())
                .key(k(&format!("source-error-{idx}")))
                .font(type_::LABEL)
                .color(t.danger)
                .wrap(),
        );
    }
    for (idx, error) in bundle.errors.iter().enumerate() {
        view = view.child(
            crate::dynamic_text(error.clone())
                .key(k(&format!("bundle-error-{idx}")))
                .font(type_::LABEL)
                .color(t.danger)
                .wrap(),
        );
    }
    if let Some(task) = &bundle.task {
        let progress = match task.percent {
            Some(percent) => format!("{percent}%"),
            None => format!("{}/{}", task.done, task.total),
        };
        let cancelable = task.cancellable;
        let mut task_row = row().key(k("task-row")).w_full().center_y().gap(6.0).child(
            raw_text(format!("任务 {} {} · {} · {progress}", task.kind, task.version, task.phase))
                .key(k("task"))
                .font(type_::LABEL)
                .color(t.text)
                .grow(1.0),
        );
        if cancelable {
            task_row = task_row.child(action_button(
                k("task-cancel"),
                "取消",
                t.danger,
                move |state, _tx| {
                    crate::request_harness(state, HarnessOp::CancelTask { id });
                },
            ));
        }
        view = view.child(task_row);
    }
    view = view.child(
        row()
            .key(k("install-row"))
            .w_full()
            .center_y()
            .gap(6.0)
            .child(
                text_input(&state.harness.version_input, type_::LABEL.mono())
                    .key(k("install-input"))
                    .label(crate::i18n::tr_live("版本号"))
                    .placeholder(crate::i18n::tr_live("输入版本号安装"), t.text_secondary)
                    .color(t.text)
                    .grow(1.0)
                    .h(32.0)
                    .padding(6.0)
                    .radius(6.0)
                    .fill(t.bg_input)
                    .on_edit(|state: &mut State| &mut state.harness.version_input),
            )
            .child(action_button(k("install-button"), "安装", t.accent, move |state, _tx| {
                let version = state.harness.version_input.text.trim().to_string();
                if version.is_empty() {
                    return;
                }
                crate::request_harness(state, HarnessOp::Install { id, version, select: true });
            })),
    );
    if let Some(catalog) = &bundle.catalog {
        let mut list = col().key(k("catalog")).w_full().gap(3.0).child(
            raw_text(format!(
                "官方目录 · 正式 {} · 预发布 {}",
                catalog.stable.len(),
                catalog.prerelease.len()
            ))
            .key(k("catalog-title"))
            .font(type_::LABEL)
            .color(t.text),
        );
        for (bucket, versions) in [("stable", &catalog.stable), ("prerelease", &catalog.prerelease)]
        {
            for (idx, version) in versions.iter().take(6).enumerate() {
                let install_version = version.clone();
                list = list.child(
                    row()
                        .key(k(&format!("catalog-{bucket}-row-{idx}")))
                        .w_full()
                        .center_y()
                        .gap(6.0)
                        .child(
                            raw_text(format!("{bucket} · {version}"))
                                .key(k(&format!("catalog-{bucket}-{idx}")))
                                .font(type_::LABEL)
                                .color(t.text_secondary)
                                .grow(1.0),
                        )
                        .child(action_button(
                            k(&format!("catalog-install-{bucket}-{idx}")),
                            "安装",
                            t.accent,
                            move |state, _tx| {
                                crate::request_harness(
                                    state,
                                    HarnessOp::Install {
                                        id,
                                        version: install_version.clone(),
                                        select: true,
                                    },
                                );
                            },
                        )),
                );
            }
        }
        view = view.child(list);
    }
    view
}
