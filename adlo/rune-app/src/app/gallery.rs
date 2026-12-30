//! The M0 component gallery: every base component plus explicit interaction
//! states, rendered for either theme through the same token layer.

use rune::{El, ScrollSpec, TextStyle, col, el, row, text_input};

use crate::app::state::AppState;
use crate::design::theme::AdloTokens;
use crate::kit::widgets::{
    Tone, badge, button_sm, card, divider, hint, icon_button, section_title, txt,
};

pub fn view(state: &AppState, tokens: AdloTokens) -> El {
    let mut page = col()
        .key("gallery-root")
        .role("region")
        .label("Component Gallery".to_string())
        .w_full()
        .h_full()
        .padding(16.0)
        .gap(14.0)
        .fill(tokens.bg)
        .scroll(ScrollSpec::default())
        .child(txt("Adlo Component Gallery", tokens.text, 22.0, 700.0).key("gallery-title"))
        .child(hint(
            tokens,
            "Buttons, inputs, selection, surfaces, overlays, trees, tables and explicit interaction states.",
        ))
        .child(divider(tokens, "gallery-divider"));

    // Interaction states are shown with explicit token-driven tiles, so the
    // gallery communicates default/hover/press/focus/disabled without needing
    // a pointer for the screenshot.
    let mut states = row().key("gallery-states").w_full().gap(8.0);
    for (key, label, fill, border, text_color) in [
        (
            "gallery-state-default",
            "default",
            tokens.surface,
            tokens.border,
            tokens.text,
        ),
        (
            "gallery-state-hover",
            "hover",
            tokens.hover,
            tokens.border,
            tokens.text,
        ),
        (
            "gallery-state-press",
            "press",
            tokens.pressed,
            tokens.border_strong,
            tokens.text,
        ),
        (
            "gallery-state-focus",
            "focus",
            tokens.surface,
            tokens.accent,
            tokens.text,
        ),
        (
            "gallery-state-disabled",
            "disabled",
            tokens.bg,
            tokens.border,
            tokens.text_muted,
        ),
    ] {
        states = states.child(
            col()
                .key(key)
                .role("group")
                .label(format!("State {label}"))
                .w(104.0)
                .h(54.0)
                .padding(8.0)
                .justify_center()
                .radius(6.0)
                .fill(fill)
                .border(
                    if key == "gallery-state-focus" {
                        2.0
                    } else {
                        1.0
                    },
                    border,
                )
                .child(txt(label, text_color, 12.0, 600.0))
                .child(txt(
                    if key == "gallery-state-disabled" {
                        "not focusable"
                    } else {
                        "interactive"
                    },
                    tokens.text_muted,
                    10.0,
                    400.0,
                )),
        );
    }
    page = page
        .child(section_title(tokens, "Interaction states"))
        .child(states);

    // Buttons and icon buttons.
    page = page.child(section_title(tokens, "Buttons")).child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(button_sm::<AppState>(
                tokens,
                "gallery-button",
                "Button",
                false,
                true,
                |_| {},
            ))
            .child(button_sm::<AppState>(
                tokens,
                "gallery-button-primary",
                "Primary",
                true,
                true,
                |_| {},
            ))
            .child(button_sm::<AppState>(
                tokens,
                "gallery-button-disabled",
                "Disabled",
                false,
                false,
                |_| {},
            ))
            .child(icon_button::<AppState>(
                tokens,
                "gallery-icon-button",
                "+",
                "Add",
                false,
                true,
                30.0,
                false,
                |_| {},
            )),
    );

    // Input.
    let input = text_input(&state.gallery_input, TextStyle::new(13.0, 400.0))
        .key("gallery-input")
        .label("Input")
        .w(260.0)
        .h(32.0)
        .padding(8.0)
        .radius(4.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .color(tokens.text)
        .placeholder("Type here", tokens.text_muted)
        .on_edit(|s: &mut AppState| &mut s.gallery_input);
    page = page
        .child(section_title(tokens, "Input"))
        .child(row().w_full().gap(8.0).items_center().child(input));

    // Select (combobox trigger).
    let select = row()
        .key("gallery-select")
        .role("combobox")
        .label("Select")
        .focusable(true)
        .w(180.0)
        .h(32.0)
        .padding(8.0)
        .gap(6.0)
        .items_center()
        .justify_between()
        .radius(4.0)
        .fill(tokens.input_bg)
        .border(1.0, tokens.border)
        .hover_fill(tokens.hover)
        .child(txt("Auto", tokens.text, 12.0, 400.0))
        .child(txt("v", tokens.text_muted, 12.0, 400.0));
    page = page.child(row().w_full().gap(8.0).items_center().child(select));

    // Checkbox / radio / switch.
    let choice_row = row()
        .key("gallery-choice-row")
        .w_full()
        .gap(18.0)
        .items_center()
        .child(
            row()
                .key("gallery-checkbox")
                .role("checkbox")
                .label("Checkbox")
                .checked(true)
                .focusable(true)
                .gap(6.0)
                .items_center()
                .child(marker(tokens, true, true))
                .child(txt("Checkbox", tokens.text, 12.0, 400.0)),
        )
        .child(
            row()
                .key("gallery-radio")
                .role("radio")
                .label("Radio")
                .checked(true)
                .focusable(true)
                .gap(6.0)
                .items_center()
                .child(marker(tokens, false, true))
                .child(txt("Radio", tokens.text, 12.0, 400.0)),
        )
        .child(
            row()
                .key("gallery-switch")
                .role("switch")
                .label("Switch")
                .checked(true)
                .focusable(true)
                .gap(6.0)
                .items_center()
                .child(
                    row()
                        .w(34.0)
                        .h(18.0)
                        .padding(2.0)
                        .items_center()
                        .justify_end()
                        .radius(9.0)
                        .fill(tokens.accent)
                        .child(el().size(14.0, 14.0).radius(7.0).fill(tokens.on_accent)),
                )
                .child(txt("Switch", tokens.text, 12.0, 400.0)),
        );
    page = page
        .child(section_title(tokens, "Selection"))
        .child(choice_row);

    // Badges and cards.
    page = page
        .child(section_title(tokens, "Badges & Cards"))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(badge(tokens, "gallery-badge", "Badge", Tone::Accent))
                .child(badge(
                    tokens,
                    "gallery-badge-success",
                    "Success",
                    Tone::Success,
                ))
                .child(badge(
                    tokens,
                    "gallery-badge-warning",
                    "Warning",
                    Tone::Warning,
                ))
                .child(badge(
                    tokens,
                    "gallery-badge-danger",
                    "Danger",
                    Tone::Danger,
                )),
        )
        .child(
            card(tokens, "gallery-card")
                .w(280.0)
                .child(section_title(tokens, "Card"))
                .child(hint(
                    tokens,
                    "A raised surface with a subtle border and radius.",
                ))
                .child(button_sm::<AppState>(
                    tokens,
                    "gallery-card-action",
                    "Action",
                    false,
                    true,
                    |_| {},
                )),
        );

    // Dialog, Menu, Tooltip, Toast as contained overlay previews.
    let dialog = col()
        .key("gallery-dialog")
        .role("dialog")
        .label("Dialog")
        .w(220.0)
        .padding(10.0)
        .gap(6.0)
        .radius(8.0)
        .fill(tokens.surface_raised)
        .border(1.0, tokens.border_strong)
        .child(txt("Dialog", tokens.text, 13.0, 600.0))
        .child(txt(
            "Overlay title and content.",
            tokens.text_secondary,
            12.0,
            400.0,
        ))
        .child(button_sm::<AppState>(
            tokens,
            "gallery-dialog-action",
            "OK",
            true,
            true,
            |_| {},
        ));
    let menu = col()
        .key("gallery-menu")
        .role("menu")
        .label("Menu")
        .w(160.0)
        .padding(4.0)
        .gap(2.0)
        .radius(6.0)
        .fill(tokens.surface_raised)
        .border(1.0, tokens.border)
        .child(menu_item(tokens, "gallery-menu-new", "New"))
        .child(menu_item(tokens, "gallery-menu-open", "Open"))
        .child(menu_item(tokens, "gallery-menu-save", "Save"));
    let tooltip = row()
        .key("gallery-tooltip")
        .role("tooltip")
        .label("Tooltip")
        .padding(8.0)
        .radius(4.0)
        .fill(tokens.text)
        .child(txt("Tooltip text", tokens.bg, 12.0, 400.0));
    let toast = row()
        .key("gallery-toast")
        .role("status")
        .label("Toast")
        .w_full()
        .padding(10.0)
        .gap(6.0)
        .items_center()
        .radius(6.0)
        .fill(tokens.success_soft)
        .border(1.0, tokens.success)
        .child(txt("Toast: preferences saved", tokens.success, 12.0, 500.0));
    page = page
        .child(section_title(tokens, "Overlays"))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .items_start()
                .child(dialog)
                .child(col().gap(8.0).child(menu).child(tooltip)),
        )
        .child(toast);

    // Tree and table.
    let tree = col()
        .key("gallery-tree")
        .role("tree")
        .label("Tree")
        .w(260.0)
        .padding(8.0)
        .gap(4.0)
        .radius(6.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .child(tree_row(tokens, "gallery-tree-src", "src", 0, true))
        .child(tree_row(tokens, "gallery-tree-main", "main.rs", 1, false))
        .child(tree_row(
            tokens,
            "gallery-tree-cargo",
            "Cargo.toml",
            0,
            false,
        ));
    let table = col()
        .key("gallery-table")
        .role("table")
        .label("Table")
        .w(320.0)
        .padding(8.0)
        .gap(2.0)
        .radius(6.0)
        .fill(tokens.surface)
        .border(1.0, tokens.border)
        .child(
            row()
                .key("gallery-table-header")
                .role("row")
                .w_full()
                .gap(8.0)
                .padding(4.0)
                .child(table_cell(tokens, "gallery-table-h-name", "Name", true))
                .child(table_cell(tokens, "gallery-table-h-state", "State", true)),
        )
        .child(divider(tokens, "gallery-table-divider"))
        .child(
            row()
                .key("gallery-table-row-1")
                .role("row")
                .w_full()
                .gap(8.0)
                .padding(4.0)
                .child(table_cell(tokens, "gallery-table-c-node", "node", false))
                .child(table_cell(tokens, "gallery-table-c-ready", "ready", false)),
        )
        .child(
            row()
                .key("gallery-table-row-2")
                .role("row")
                .w_full()
                .gap(8.0)
                .padding(4.0)
                .child(table_cell(tokens, "gallery-table-c-cef", "cef", false))
                .child(table_cell(
                    tokens,
                    "gallery-table-c-missing",
                    "missing",
                    false,
                )),
        );
    page = page.child(section_title(tokens, "Tree & Table")).child(
        row()
            .w_full()
            .gap(16.0)
            .items_start()
            .child(tree)
            .child(table),
    );

    page
}

fn marker(tokens: AdloTokens, square: bool, checked: bool) -> El {
    let fill = if checked {
        tokens.accent
    } else {
        tokens.surface
    };
    el().size(14.0, 14.0)
        .radius(if square { 3.0 } else { 7.0 })
        .fill(fill)
        .border(
            1.0,
            if checked {
                tokens.accent
            } else {
                tokens.border_strong
            },
        )
}

fn menu_item(tokens: AdloTokens, key: &str, label: &str) -> El {
    row()
        .key(key)
        .role("menuitem")
        .label(label.to_string())
        .w_full()
        .h(24.0)
        .padding(6.0)
        .items_center()
        .radius(2.0)
        .hover_fill(tokens.hover)
        .child(txt(label, tokens.text, 12.0, 400.0))
}

fn tree_row(tokens: AdloTokens, key: &str, label: &str, indent: usize, expanded: bool) -> El {
    row()
        .key(key)
        .role("treeitem")
        .label(label.to_string())
        .expanded(expanded)
        .focusable(true)
        .w_full()
        .h(24.0)
        .padding(4.0)
        .items_center()
        .radius(2.0)
        .hover_fill(tokens.hover)
        .child(txt(
            format!(
                "{}{} {}",
                " ".repeat(indent * 3),
                if expanded { "v" } else { "-" },
                label
            ),
            tokens.text,
            12.0,
            400.0,
        ))
}

fn table_cell(tokens: AdloTokens, key: &str, label: &str, header: bool) -> El {
    row()
        .key(key)
        .role("gridcell")
        .label(label.to_string())
        .grow(1.0)
        .padding(2.0)
        .child(txt(
            label,
            if header {
                tokens.text
            } else {
                tokens.text_secondary
            },
            12.0,
            if header { 600.0 } else { 400.0 },
        ))
}
