//! Patch review panel for the Rune shell Changes view (Slice 3).
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use rune::tok::type_;
use rune::{El, TextEdit, Tx, col, row, text_input};

use crate::State;
use crate::i18n::Lang;
use crate::patch::{PatchOp, PatchSetView, PatchUpdate};
use crate::theme::Theme;

fn raw_text(value: impl Into<String>) -> El {
    rune::text(crate::i18n::tr_live(&value.into()))
}

#[derive(Default)]
pub struct PatchUiState {
    pub open: bool,
    pub input: TextEdit,
    pub view: Option<PatchSetView>,
    pub error: Option<String>,
    pub note: Option<String>,
    pub loading: bool,
}

pub fn apply_update(state: &mut State, update: PatchUpdate) {
    state.patch_ui.loading = false;
    state.patch_ui.error = update.error;
    state.patch_ui.note = update.note;
    if let Some(view) = update.view {
        state.patch_ui.input = TextEdit::new(view.id.clone());
        state.patch_ui.view = Some(view);
    }
}

fn small_button(
    key: String,
    label: &'static str,
    color: rune::Color,
    on_press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    raw_text(label)
        .key(key)
        .role("button")
        .focusable(true)
        .font(type_::LABEL)
        .color(color)
        .on_press(on_press)
}

pub fn patch_review_view(state: &State, t: &Theme, _lang: Lang) -> El {
    if !state.patch_ui.open {
        return raw_text("补丁审查")
            .key("changes-patch-review-toggle")
            .role("button")
            .focusable(true)
            .font(type_::LABEL)
            .color(t.accent)
            .on_press(|state: &mut State, _tx: &mut Tx| state.patch_ui.open = true);
    }
    let mut view = col()
        .key("patch-review")
        .w_full()
        .gap(6.0)
        .child(
            row()
                .key("patch-review-header")
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    raw_text("补丁审查")
                        .key("patch-review-title")
                        .font(type_::LABEL)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(small_button(
                    "patch-review-close".to_string(),
                    "收起",
                    t.text_secondary,
                    |state: &mut State, _tx: &mut Tx| state.patch_ui.open = false,
                )),
        )
        .child(
            row()
                .key("patch-review-load-row")
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    text_input(&state.patch_ui.input, type_::LABEL.mono())
                        .key("patch-id-input")
                        .label(crate::i18n::tr_live("补丁集 ID"))
                        .placeholder(crate::i18n::tr_live("输入补丁集 ID"), t.text_secondary)
                        .color(t.text)
                        .grow(1.0)
                        .h(30.0)
                        .padding(6.0)
                        .radius(6.0)
                        .fill(t.bg_input)
                        .on_edit(|state: &mut State| &mut state.patch_ui.input),
                )
                .child(small_button(
                    "patch-load".to_string(),
                    "加载",
                    t.accent,
                    |state: &mut State, _tx: &mut Tx| {
                        let id = state.patch_ui.input.text.trim().to_string();
                        if id.is_empty() {
                            return;
                        }
                        state.patch_ui.loading = true;
                        state.patch_ui.error = None;
                        state.patch_ui.note = None;
                        crate::request_patch(state, PatchOp::Get { id });
                    },
                )),
        );
    if state.patch_ui.loading {
        view = view.child(
            raw_text("加载中…").key("patch-loading").font(type_::LABEL).color(t.text_secondary),
        );
    }
    if let Some(error) = &state.patch_ui.error {
        view = view.child(
            crate::dynamic_text(error.clone())
                .key("patch-error")
                .font(type_::LABEL)
                .color(t.danger)
                .wrap(),
        );
    }
    if let Some(note) = &state.patch_ui.note {
        view = view.child(
            crate::dynamic_text(note.clone()).key("patch-note").font(type_::LABEL).color(t.success),
        );
    }
    let Some(set) = &state.patch_ui.view else {
        return view;
    };
    let set_id = set.id.clone();
    view = view.child(
        crate::dynamic_text(format!("{} · {} · {}", set.title, set.id, set.status))
            .key("patch-title")
            .font(type_::LABEL)
            .color(t.text)
            .wrap(),
    );
    if !set.summary.is_empty() {
        view = view.child(
            crate::dynamic_text(set.summary.clone())
                .key("patch-summary")
                .font(type_::LABEL)
                .color(t.text_secondary)
                .wrap(),
        );
    }
    view = view.child(
        row()
            .key("patch-actions")
            .w_full()
            .center_y()
            .gap(6.0)
            .child(small_button("patch-apply".to_string(), "应用", t.accent, {
                let set_id = set_id.clone();
                move |state: &mut State, _tx: &mut Tx| {
                    state.patch_ui.loading = true;
                    crate::request_patch(state, PatchOp::Apply { id: set_id.clone() });
                }
            }))
            .child(small_button("patch-rollback".to_string(), "回滚", t.danger, {
                let set_id = set_id.clone();
                move |state: &mut State, _tx: &mut Tx| {
                    state.patch_ui.loading = true;
                    crate::request_patch(state, PatchOp::Rollback { id: set_id.clone() });
                }
            })),
    );
    for (fi, file) in set.files.iter().enumerate() {
        let mut file_col = col().key(format!("patch-file-{fi}")).w_full().gap(2.0).child(
            crate::dynamic_text(file.relative_path.clone())
                .key(format!("patch-file-path-{fi}"))
                .font(type_::LABEL)
                .color(t.text)
                .truncate(),
        );
        for (hi, hunk) in file.hunks.iter().enumerate() {
            let hunk_id = hunk.id.clone();
            let patch_set_id = set.id.clone();
            let accepted_id = patch_set_id.clone();
            let rejected_id = patch_set_id.clone();
            let pending_id = patch_set_id.clone();
            let accepted_hunk = hunk_id.clone();
            let rejected_hunk = hunk_id.clone();
            let pending_hunk = hunk_id.clone();
            let detail = if hunk.preview.is_empty() {
                format!(
                    "hunk {} · {} ({} → {})",
                    hunk.id, hunk.decision, hunk.before_text, hunk.after_text
                )
            } else {
                format!("hunk {} · {} · {}", hunk.id, hunk.decision, hunk.preview)
            };
            file_col = file_col.child(
                col()
                    .key(format!("patch-hunk-{fi}-{hi}"))
                    .w_full()
                    .gap(2.0)
                    .child(
                        crate::dynamic_text(detail)
                            .key(format!("patch-hunk-detail-{fi}-{hi}"))
                            .font(type_::LABEL)
                            .color(t.text_secondary)
                            .wrap(),
                    )
                    .child(
                        row()
                            .key(format!("patch-hunk-actions-{fi}-{hi}"))
                            .gap(6.0)
                            .center_y()
                            .child(small_button(
                                format!("patch-hunk-accept-{fi}-{hi}"),
                                "接受",
                                t.success,
                                move |state: &mut State, _tx: &mut Tx| {
                                    crate::request_patch(
                                        state,
                                        PatchOp::Decide {
                                            patch_set_id: accepted_id.clone(),
                                            hunk_id: accepted_hunk.clone(),
                                            decision: "accepted".to_string(),
                                        },
                                    );
                                },
                            ))
                            .child(small_button(
                                format!("patch-hunk-reject-{fi}-{hi}"),
                                "拒绝",
                                t.danger,
                                move |state: &mut State, _tx: &mut Tx| {
                                    crate::request_patch(
                                        state,
                                        PatchOp::Decide {
                                            patch_set_id: rejected_id.clone(),
                                            hunk_id: rejected_hunk.clone(),
                                            decision: "rejected".to_string(),
                                        },
                                    );
                                },
                            ))
                            .child(small_button(
                                format!("patch-hunk-pending-{fi}-{hi}"),
                                "待定",
                                t.text_secondary,
                                move |state: &mut State, _tx: &mut Tx| {
                                    crate::request_patch(
                                        state,
                                        PatchOp::Decide {
                                            patch_set_id: pending_id.clone(),
                                            hunk_id: pending_hunk.clone(),
                                            decision: "pending".to_string(),
                                        },
                                    );
                                },
                            )),
                    ),
            );
        }
        view = view.child(file_col);
    }
    view
}
