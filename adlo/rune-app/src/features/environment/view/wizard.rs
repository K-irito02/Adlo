//! First-run environment provisioning wizard overlay, sharing the same
//! environment status/task data as the settings page.

use adlo_protocol::{TaskStatus, WizardState};
use rune::{El, col, row};

use crate::app::state::{AppState, DEP_ORDER, WizardRunState, dep_label};
use crate::app::update::{Action, dispatch};
use crate::design::theme::AdloTokens;
use crate::features::environment::model::{status_label_key, status_tone, task_status_label_key};
use crate::i18n::t;
use crate::kit::widgets::{badge, button_lg, button_sm, card, divider, hint, section_title, txt};

/// Full-window scrim plus dialog. Rendered after the shell so it sits on top.
pub fn overlay(state: &AppState, tokens: AdloTokens, width: f32, height: f32) -> El {
    let language = state.language;
    let env = &state.environment;
    let dialog_width = (width - 24.0).clamp(280.0, 680.0);
    let dialog_max_height = (height - 24.0).max(200.0);
    let mut dialog = col()
        .key("wizard-root")
        .role("dialog")
        .label(t(language, "wizard.title").to_string())
        .w(dialog_width)
        .max_h(dialog_max_height)
        .gap(10.0)
        .padding(16.0)
        .radius(8.0)
        .fill(tokens.surface_raised)
        .border(1.0, tokens.border_strong)
        .scroll(rune::ScrollSpec::default())
        .child(section_title(tokens, t(language, "wizard.title")))
        .child(hint(tokens, t(language, "wizard.intro")));

    if let Some(error) = &env.wizard_run.error {
        dialog = dialog.child(
            txt(error.clone(), tokens.danger, 12.0, 500.0)
                .key("wizard-run-error")
                .wrap(),
        );
    }
    if env.loading && env.deps.is_empty() {
        dialog = dialog.child(hint(tokens, t(language, "common.loading")));
    } else if env.deps.is_empty() {
        dialog = dialog.child(hint(tokens, t(language, "wizard.noData")));
    }

    // Fixed provisioning order node -> git -> bash -> cef -> dsh -> opencode.
    for key in DEP_ORDER {
        let Some(dep) = env.dep(key) else { continue };
        let task = env.task(key);
        let language = state.language;
        let busy = env.is_busy(key);
        let mut step = row()
            .key(format!("wizard-step-{key}"))
            .role("listitem")
            .label(dep_label(language, key).to_string())
            .w_full()
            .gap(6.0)
            .padding(6.0)
            .items_center()
            .radius(4.0)
            .fill(tokens.surface)
            .border(1.0, tokens.border);
        step = step.child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(2.0)
                .child(txt(dep_label(language, key), tokens.text, 13.0, 600.0))
                .child(
                    txt(
                        format!(
                            "{}{}",
                            dep.version.as_deref().unwrap_or("-"),
                            if dep.baseline.is_empty() {
                                String::new()
                            } else {
                                format!(" / {}", dep.baseline)
                            }
                        ),
                        tokens.text_secondary,
                        11.0,
                        400.0,
                    )
                    .truncate(),
                )
                .child(
                    row().items_start().child(
                        badge(
                            tokens,
                            format!("wizard-status-{key}"),
                            t(language, status_label_key(dep.status)),
                            status_tone(dep.status),
                        )
                        .key(format!("wizard-status-{key}")),
                    ),
                ),
        );
        if let Some(task) = task {
            let percent = (task.progress.clamp(0.0, 1.0) * 100.0).round() as u32;
            step = step.child(
                txt(
                    format!(
                        "{} {}%",
                        t(language, task_status_label_key(task.status)),
                        percent
                    ),
                    if task.status == TaskStatus::Failed {
                        tokens.danger
                    } else {
                        tokens.text_secondary
                    },
                    11.0,
                    500.0,
                )
                .key(format!("wizard-progress-{key}")),
            );
        }
        if let Some(error) = env.row_errors.get(key).or(dep.error.as_ref()) {
            step = step.child(
                txt(error.clone(), tokens.danger, 11.0, 400.0)
                    .key(format!("wizard-error-{key}"))
                    .max_w(180.0)
                    .wrap(),
            );
        }
        if dep.status != adlo_protocol::EnvStatusKind::Ready {
            let dep_key = key.to_string();
            step = step.child(button_sm::<AppState>(
                tokens,
                &format!("wizard-retry-{key}"),
                t(language, "common.retry"),
                false,
                !busy && !env.wizard_run.running,
                move |s| dispatch(s, Action::RetryDep(dep_key.clone())),
            ));
        }
        dialog = dialog.child(step);
    }

    if !env.wizard_run.failed.is_empty() {
        let mut summary = card(tokens, "wizard-summary")
            .child(section_title(tokens, t(language, "wizard.summary")));
        let mut badges = row().w_full().gap(4.0);
        for key in &env.wizard_run.failed {
            badges = badges.child(badge(
                tokens,
                format!("wizard-failed-{key}"),
                dep_label(language, key),
                crate::kit::widgets::Tone::Danger,
            ));
        }
        summary = summary
            .child(badges)
            .child(hint(tokens, t(language, "wizard.notReady")));
        dialog = dialog.child(summary);
    } else if !env.loading && !env.deps.is_empty() && !env.wizard_run.running {
        dialog = dialog.child(
            txt(t(language, "wizard.allGood"), tokens.success, 12.0, 500.0).key("wizard-all-ready"),
        );
    }

    let mut footer = row().w_full().gap(6.0).items_center();
    if env.wizard_run.running {
        let awaiting = env.wizard_run.awaiting_dep.clone();
        footer = footer.child(
            txt(
                t(language, "wizard.provisioning"),
                tokens.accent,
                12.0,
                500.0,
            )
            .key("wizard-running")
            .grow(1.0),
        );
        if let Some(dep) = awaiting {
            footer = footer.child(button_sm::<AppState>(
                tokens,
                "wizard-cancel-task",
                t(language, "common.cancel"),
                false,
                true,
                move |s| dispatch(s, Action::Cancel(dep.clone())),
            ));
        }
    } else {
        footer = footer
            .child(
                button_lg::<AppState>(
                    tokens,
                    "wizard-start",
                    t(language, "wizard.start"),
                    true,
                    !env.loading,
                    |s| dispatch(s, Action::WizardStart),
                )
                .grow(1.0),
            )
            .child(button_sm::<AppState>(
                tokens,
                "wizard-close",
                t(language, "wizard.close"),
                false,
                true,
                |s| dispatch(s, Action::CloseWizard),
            ))
            .child(button_sm::<AppState>(
                tokens,
                "wizard-complete",
                t(language, "wizard.complete"),
                false,
                true,
                |s| dispatch(s, Action::CompleteWizard),
            ));
    }
    dialog = dialog
        .child(divider(tokens, "wizard-footer-divider"))
        .child(footer);

    col()
        .key("wizard-overlay")
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .items_center()
        .justify_center()
        .fill(tokens.scrim)
        .child(dialog)
}

#[allow(dead_code)]
fn _wizard_fixture_marker(_: &WizardState, _: &WizardRunState) {}
