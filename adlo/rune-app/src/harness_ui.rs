//! Harness version management UI for settings DSH / OpenCode groups (Slice 5).
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use rune::tok::type_;
use rune::{El, TextEdit, col, row, text_input};

use crate::State;
use crate::harness::{HarnessBundle, HarnessId, HarnessOp, HarnessUpdate};
use crate::i18n::Lang;
use crate::theme::Theme;

fn raw_text(value: impl Into<String>) -> El {
    rune::text(value.into())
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
    if let Some(error) = &panel.error {
        view = view.child(
            raw_text(error.clone())
                .key(k("action-error"))
                .font(type_::LABEL)
                .color(t.danger)
                .wrap(),
        );
    }
    if let Some(status) = &bundle.status {
        let selected = status.current_selected.clone().unwrap_or_else(|| "未选中".to_string());
        view = view.child(
            raw_text(format!(
                "当前 {} · 已装 {} · 最新 {} · {}",
                selected,
                status.installed.len(),
                status.latest_available.clone().unwrap_or_else(|| "—".to_string()),
                if status.has_update { "有更新" } else { "已最新" }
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
                    if status.has_prerelease_update { "可尝鲜" } else { "已最新" }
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
    for (idx, error) in bundle.errors.iter().enumerate() {
        view = view.child(
            raw_text(error.clone())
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
                    .label("版本号")
                    .placeholder("输入版本号安装", t.text_secondary)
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
