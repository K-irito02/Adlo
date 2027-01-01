use super::support::*;
use crate::app::state::{AppState, BootstrapData, ToolId};
use crate::app::update::{Action, Effect, update};
use crate::features::plugins::model::{
    CategoryDialogMode, CategoryDialogState, PluginCategory, PluginNavigatorMode,
    PluginStatusFilter,
};
use adlo_protocol::{
    HealthResponse, PluginBuiltin, PluginStatus, PluginSummary, Preferences, UiState,
};
use rune::TextEdit;

fn plugin(
    id: &str,
    name: &str,
    status: PluginStatus,
    description: Option<&str>,
    author: Option<&str>,
) -> PluginSummary {
    PluginSummary {
        id: id.to_string(),
        name: name.to_string(),
        version: "1.0.0".to_string(),
        description: description.map(str::to_string),
        author: author.map(str::to_string),
        status,
        capabilities: vec!["panel.ui".into()],
        grants: vec!["panel.ui".into()],
        consented: true,
        origins: Vec::new(),
        category: None,
        panel_entry: None,
        icon: None,
        source_path: format!("E:/sources/{id}"),
        installed_path: format!("E:/data/plugins/{id}"),
        builtin: false,
        tombstone: false,
        installed_at: "1".into(),
        error: None,
    }
}

fn category(id: &str, name: &str, parent: Option<&str>) -> PluginCategory {
    PluginCategory {
        id: id.into(),
        name: name.into(),
        parent: parent.map(str::to_string),
    }
}

fn loaded_state(mut plugins: Vec<PluginSummary>, builtins: Vec<PluginBuiltin>) -> AppState {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    state.shell.active_tool = ToolId::Plugins;
    state.plugins.loaded = true;
    plugins.sort_by(|left, right| left.id.cmp(&right.id));
    state.plugins.plugins = plugins;
    state.plugins.builtins = builtins;
    state
}

fn restore_with_ui(ui: UiState) -> AppState {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    let effects = update(
        &mut state,
        Action::BootstrapLoaded(BootstrapData {
            health: HealthResponse {
                ok: true,
                protocol_version: adlo_protocol::PROTOCOL_VERSION,
                version: "test".into(),
                port: 9,
                data_dir: "fixture".into(),
            },
            preferences: Preferences::default(),
            env: adlo_protocol::EnvStatusResponse {
                deps: Vec::new(),
                tasks: Vec::new(),
                wizard: adlo_protocol::WizardState::default(),
            },
            ui_state: ui,
        }),
    );
    let _ = effects;
    state
}

fn pointer_drag(rt: &mut rune::Runtime<AppState>, from_key: &str, to: (f32, f32), release: bool) {
    let (x, y) = rt
        .find(from_key)
        .unwrap_or_else(|| panic!("missing drag source {from_key}"));
    rt.pointer_down(x, y);
    rt.frame(0.0);
    rt.pointer_move(x + 8.0, y);
    rt.frame(0.016);
    rt.pointer_move(to.0, to.1);
    rt.frame(0.032);
    if release {
        rt.pointer_up(to.0, to.1);
        rt.frame(0.048);
    }
}

#[test]
fn r7b_navigator_mode_switch_persists_and_restores_with_validation() {
    let mut state = loaded_state(
        vec![plugin(
            "dev.example.alpha",
            "Alpha",
            PluginStatus::Enabled,
            Some("Alpha description"),
            Some("Adlo"),
        )],
        Vec::new(),
    );
    state.plugins.categories = vec![
        category("work", "Work", None),
        category("sub", "Sub", Some("work")),
    ];
    state
        .plugins
        .category_by_plugin
        .insert("dev.example.alpha".into(), "sub".into());
    state.plugins.category_expanded.insert("work".into(), false);
    state
        .plugins
        .status_filter
        .insert(PluginStatusFilter::Enabled);
    state.plugins.toolbar_visible.insert(
        "dev.example.alpha".into(),
        crate::features::plugins::PluginToolbarVisibility {
            center: true,
            panel: false,
        },
    );
    state.plugins.navigator_width = 240.0;

    let effects = update(
        &mut state,
        Action::PluginNavigatorModeSelected(PluginNavigatorMode::List),
    );
    let ui = effects
        .into_iter()
        .find_map(|effect| match effect {
            Effect::PersistUiState(ui) => Some(ui),
            _ => None,
        })
        .expect("mode switch must persist ui state");
    let plugins_json = ui.plugins.as_ref().expect("plugins section persisted");
    assert_eq!(plugins_json["navigatorMode"], "list");
    assert_eq!(plugins_json["navigatorWidth"], 240.0);
    assert_eq!(plugins_json["categories"][0]["name"], "Work");
    assert_eq!(plugins_json["categoryExpanded"]["work"], false);
    assert_eq!(plugins_json["statusFilter"][0], "enabled");
    assert_eq!(
        plugins_json["toolbarVisible"]["dev.example.alpha"]["center"],
        true
    );

    let restored = restore_with_ui(ui);
    assert_eq!(restored.plugins.navigator_mode, PluginNavigatorMode::List);
    assert_eq!(restored.plugins.navigator_width, 240.0);
    assert_eq!(restored.plugins.categories.len(), 2);
    assert_eq!(
        restored.plugins.categories[1].parent.as_deref(),
        Some("work")
    );
    assert_eq!(
        restored
            .plugins
            .category_by_plugin
            .get("dev.example.alpha")
            .map(String::as_str),
        Some("sub")
    );
    assert!(!restored.plugins.is_expanded("work"));
    assert!(
        restored
            .plugins
            .status_filter
            .contains(&PluginStatusFilter::Enabled)
    );
    assert!(
        restored
            .plugins
            .toolbar_visible
            .get("dev.example.alpha")
            .is_some_and(|flags| flags.center && !flags.panel)
    );

    // Persisted stale ids/categories are validated gracefully on restore.
    let stale = restore_with_ui(UiState {
        revision: 9,
        shell: None,
        plugins: Some(serde_json::json!({
            "navigatorMode": "bogus",
            "navigatorWidth": 5.0,
            "categories": [
                {"id": "a", "name": "A", "parent": "missing"},
                {"id": "loop1", "name": "L1", "parent": "loop2"},
                {"id": "loop2", "name": "L2", "parent": "loop1"}
            ],
            "categoryByPlugin": {"p1": "ghost", "p2": "a"},
            "categoryOrder": {"ghost": ["plugin:p1"], "a": ["junk"]},
            "categoryExpanded": {"ghost": true},
            "statusFilter": ["nope"],
            "toolbarVisible": "broken"
        })),
        browser: Default::default(),
    });
    assert_eq!(stale.plugins.navigator_mode, PluginNavigatorMode::Tree);
    assert_eq!(stale.plugins.navigator_width, 180.0);
    assert_eq!(stale.plugins.categories.len(), 3);
    assert_eq!(stale.plugins.categories[0].parent, None);
    assert!(!stale.plugins.category_by_plugin.contains_key("p1"));
    assert_eq!(
        stale
            .plugins
            .category_by_plugin
            .get("p2")
            .map(String::as_str),
        Some("a")
    );
    assert!(!stale.plugins.category_order.contains_key("ghost"));
    assert!(stale.plugins.status_filter.is_empty());

    // UI mode buttons switch modes and mark selection.
    let mut state = loaded_state(
        vec![plugin(
            "dev.example.alpha",
            "Alpha",
            PluginStatus::Enabled,
            Some("Alpha description"),
            Some("Adlo"),
        )],
        Vec::new(),
    );
    state.plugins.categories = vec![category("work", "Work", None)];
    let mut rt = runtime(state, 1280.0, 900.0);
    for key in [
        "plugins-mode-tree",
        "plugins-mode-list",
        "plugins-mode-search",
        "plugin-import",
        "plugin-refresh",
        "plugins-expand-all",
        "plugins-new-category",
    ] {
        assert!(rt.find(key).is_some(), "missing navigator key {key}");
    }
    click(&mut rt, "plugins-mode-list");
    assert_eq!(rt.state.plugins.navigator_mode, PluginNavigatorMode::List);
    assert!(rt.find("plugins-list-group-default").is_some());
    assert!(rt.find("plugin-row-dev.example.alpha").is_some());
    click(&mut rt, "plugins-mode-search");
    assert_eq!(rt.state.plugins.navigator_mode, PluginNavigatorMode::Search);
    assert!(rt.find("plugins-search-input").is_some());
    click(&mut rt, "plugins-mode-tree");
    assert_eq!(rt.state.plugins.navigator_mode, PluginNavigatorMode::Tree);
    assert!(rt.find("plugins-category-default").is_some());
}

#[test]
fn r7b_tree_shows_nested_categories_counts_empty_hints_and_clears_on_blank_click() {
    let mut state = loaded_state(
        vec![
            plugin(
                "dev.example.alpha",
                "Alpha",
                PluginStatus::Enabled,
                None,
                None,
            ),
            plugin(
                "dev.example.beta",
                "Beta",
                PluginStatus::Stopped,
                None,
                None,
            ),
        ],
        Vec::new(),
    );
    state.plugins.categories = vec![
        category("work", "Work", None),
        category("sub", "Sub", Some("work")),
        category("empty", "Empty", None),
    ];
    state
        .plugins
        .category_by_plugin
        .insert("dev.example.beta".into(), "work".into());
    let mut rt = runtime(state, 1280.0, 900.0);
    for key in [
        "plugins-navigator",
        "plugins-navigator-header",
        "plugins-category-default",
        "plugins-category-toggle-default",
        "plugins-category-menu-default",
        "plugins-category-work",
        "plugins-category-toggle-work",
        "plugins-category-menu-work",
        "plugins-category-sub",
        "plugins-category-empty",
        "plugins-empty-category-empty",
        "plugin-row-dev.example.alpha",
        "plugin-row-dev.example.beta",
        "plugin-consent-dev.example.alpha",
        "plugin-status-dot-dev.example.alpha",
        "plugin-row-menu-dev.example.alpha",
        "plugins-group-default",
        "plugins-group-default-header",
        "plugins-list",
    ] {
        assert!(rt.find(key).is_some(), "missing tree key {key}");
    }
    assert!(rt.find("plugins-empty-category-work").is_none());

    click(&mut rt, "plugins-category-work");
    assert_eq!(rt.state.plugins.selected_category.as_deref(), Some("work"));
    let tree_rect = rect(&rt, "plugins-tree");
    let blank = (tree_rect[0] + 12.0, tree_rect[1] + tree_rect[3] - 12.0);
    rt.pointer_down(blank.0, blank.1);
    rt.pointer_up(blank.0, blank.1);
    rt.frame(0.0);
    assert_eq!(rt.state.plugins.selected_category, None);

    // Collapsing a category hides its descendants and persists expanded state.
    click(&mut rt, "plugins-category-toggle-work");
    assert!(!rt.state.plugins.is_expanded("work"));
    assert!(rt.find("plugin-row-dev.example.beta").is_none());
    assert!(rt.find("plugins-category-sub").is_none());
    let effects = update(&mut rt.state, Action::PluginToggleExpandAll);
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
    assert!(rt.state.plugins.is_expanded("work"));
    assert!(rt.state.plugins.is_expanded("sub"));
}

#[test]
fn r7b_category_create_rename_delete_cascade_and_default_protection() {
    let mut state = loaded_state(
        vec![
            plugin(
                "dev.example.alpha",
                "Alpha",
                PluginStatus::Enabled,
                None,
                None,
            ),
            plugin(
                "dev.example.beta",
                "Beta",
                PluginStatus::Enabled,
                None,
                None,
            ),
        ],
        Vec::new(),
    );
    state.plugins.categories = vec![
        category("work", "Work", None),
        category("sub", "Sub", Some("work")),
    ];
    state
        .plugins
        .category_by_plugin
        .insert("dev.example.alpha".into(), "work".into());
    state
        .plugins
        .category_by_plugin
        .insert("dev.example.beta".into(), "sub".into());
    state.plugins.category_order.insert(
        "default".into(),
        vec!["category:work".into(), "plugin:dev.example.alpha".into()],
    );
    let mut rt = runtime(state, 1280.0, 900.0);

    // Create subcategory under the selected category via the naming dialog.
    click(&mut rt, "plugins-category-work");
    assert_eq!(rt.state.plugins.selected_category.as_deref(), Some("work"));
    click(&mut rt, "plugins-new-category");
    assert!(rt.find("plugins-category-dialog").is_some());
    assert!(rt.find("plugins-category-dialog-input").is_some());
    rt.update(|state, _| {
        state.plugins.category_dialog_input = TextEdit::new("Nested");
    });
    rt.frame(0.0);
    click(&mut rt, "plugins-category-dialog-confirm");
    let created = rt
        .state
        .plugins
        .categories
        .iter()
        .find(|category| category.name == "Nested")
        .cloned()
        .expect("new category created");
    assert_eq!(created.parent.as_deref(), Some("work"));
    assert_eq!(
        rt.state.plugins.selected_category.as_deref(),
        Some(created.id.as_str())
    );
    assert!(rt.state.plugins.is_expanded("work"));
    assert!(rt.find("plugins-category-dialog").is_none());

    // Rename via category context menu.
    click(&mut rt, "plugins-category-menu-work");
    for key in [
        "plugins-category-menu",
        "plugins-category-new",
        "plugins-category-add-plugin",
        "plugins-category-rename",
        "plugins-category-delete",
    ] {
        assert!(rt.find(key).is_some(), "missing category menu key {key}");
    }
    click(&mut rt, "plugins-category-rename");
    assert!(rt.find("plugins-category-dialog").is_some());
    assert_eq!(rt.state.plugins.category_dialog_input.text, "Work");
    rt.update(|state, _| {
        state.plugins.category_dialog_input = TextEdit::new("Renamed");
    });
    rt.frame(0.0);
    click(&mut rt, "plugins-category-dialog-confirm");
    assert!(
        rt.state
            .plugins
            .categories
            .iter()
            .any(|category| category.id == "work" && category.name == "Renamed")
    );

    // Default category protection: menu items are disabled and reducer guards.
    click(&mut rt, "plugins-category-menu-default");
    assert!(rt.find("plugins-category-rename").is_some());
    assert!(rt.find("plugins-category-delete").is_some());
    click(&mut rt, "plugins-category-rename");
    assert!(rt.find("plugins-category-dialog").is_none());
    click(&mut rt, "plugins-category-delete");
    assert!(rt.find("plugins-category-delete-confirm").is_none());
    click(&mut rt, "plugins-category-menu-scrim");
    assert!(rt.find("plugins-category-menu").is_none());

    let before = rt.state.plugins.categories.clone();
    let effects = update(
        &mut rt.state,
        Action::PluginCategoryDialogOpen(CategoryDialogState {
            mode: CategoryDialogMode::Rename {
                category_id: "default".into(),
            },
        }),
    );
    assert!(effects.is_empty());
    assert!(rt.state.plugins.category_dialog.is_none());
    update(
        &mut rt.state,
        Action::PluginCategoryDeleteRequested("default".into()),
    );
    assert!(rt.state.plugins.pending_delete_category.is_none());
    rt.state.plugins.pending_delete_category = Some("default".into());
    update(&mut rt.state, Action::PluginCategoryDeleteConfirmed);
    assert_eq!(rt.state.plugins.categories, before);
    assert!(
        rt.state
            .plugins
            .action_error
            .as_deref()
            .is_some_and(|message| message.contains("默认分类"))
    );

    // Delete cascade confirmation moves contained plugins to default.
    click(&mut rt, "plugins-category-menu-work");
    click(&mut rt, "plugins-category-delete");
    assert!(rt.find("plugins-category-delete-confirm").is_some());
    click(&mut rt, "plugins-category-delete-cancel");
    assert!(rt.find("plugins-category-delete-confirm").is_none());
    assert!(rt.state.plugins.categories.iter().any(|c| c.id == "work"));
    click(&mut rt, "plugins-category-menu-work");
    click(&mut rt, "plugins-category-delete");
    click(&mut rt, "plugins-category-delete-confirm-button");
    assert!(!rt.state.plugins.categories.iter().any(|c| c.id == "work"));
    assert!(!rt.state.plugins.categories.iter().any(|c| c.id == "sub"));
    assert!(
        !rt.state
            .plugins
            .categories
            .iter()
            .any(|c| c.name == "Nested")
    );
    assert!(
        !rt.state
            .plugins
            .category_by_plugin
            .contains_key("dev.example.alpha")
    );
    assert!(
        !rt.state
            .plugins
            .category_by_plugin
            .contains_key("dev.example.beta")
    );
    assert!(rt.find("plugins-category-delete-confirm").is_none());
    assert!(rt.state.plugins.selected_category.is_none());
}

#[test]
fn r7b_search_mode_filters_by_query_status_and_keeps_selection() {
    let mut state = loaded_state(
        vec![
            plugin(
                "dev.example.alpha",
                "Alpha",
                PluginStatus::Enabled,
                Some("Picture tool"),
                Some("Alice"),
            ),
            plugin(
                "dev.example.beta",
                "Beta",
                PluginStatus::Stopped,
                Some("Notes tool"),
                Some("Bob"),
            ),
            plugin(
                "dev.example.gamma",
                "Gamma",
                PluginStatus::Disabled,
                Some("Picture filter"),
                Some("Carol"),
            ),
        ],
        Vec::new(),
    );
    state.plugins.selected = Some("dev.example.gamma".into());
    let mut rt = runtime(state, 1280.0, 900.0);
    click(&mut rt, "plugins-mode-search");
    assert!(rt.find("plugins-search-hint").is_some());
    assert!(rt.find("plugin-row-dev.example.alpha").is_none());
    for filter in ["enabled", "stopped", "disabled"] {
        assert!(
            rt.find(&format!("plugins-status-filter-{filter}"))
                .is_some(),
            "missing status chip {filter}"
        );
    }

    // Empty query never lists plugins even with a filter.
    click(&mut rt, "plugins-status-filter-enabled");
    assert!(
        rt.state
            .plugins
            .status_filter
            .contains(&PluginStatusFilter::Enabled)
    );
    assert!(rt.find("plugins-search-hint").is_some());

    // Description matching.
    rt.update(|state, _| {
        state.plugins.search_input = TextEdit::new("picture");
    });
    rt.frame(0.0);
    assert!(rt.find("plugin-row-dev.example.alpha").is_some());
    assert!(rt.find("plugin-row-dev.example.gamma").is_none());
    assert!(rt.find("plugin-row-dev.example.beta").is_none());

    // Author matching and query persistence across status toggle.
    click(&mut rt, "plugins-status-filter-disabled");
    rt.update(|state, _| {
        state.plugins.search_input = TextEdit::new("carol");
    });
    rt.frame(0.0);
    assert!(rt.find("plugin-row-dev.example.gamma").is_some());
    assert_eq!(
        rt.state.plugins.selected.as_deref(),
        Some("dev.example.gamma"),
        "selection is preserved while search filters change"
    );

    // No results state.
    rt.update(|state, _| {
        state.plugins.search_input = TextEdit::new("no such plugin");
    });
    rt.frame(0.0);
    assert!(rt.find("plugins-search-empty").is_some());
    assert!(rt.find("plugin-row-dev.example.gamma").is_none());

    // ID matching is case-insensitive.
    rt.update(|state, _| {
        state.plugins.search_input = TextEdit::new("BETA");
        state.plugins.status_filter.clear();
    });
    rt.frame(0.0);
    assert!(rt.find("plugin-row-dev.example.beta").is_some());
}

#[test]
fn r7b_pointer_drag_moves_plugin_and_category_with_threshold_and_invalid_rejection() {
    let mut state = loaded_state(
        vec![
            plugin(
                "dev.example.alpha",
                "Alpha",
                PluginStatus::Enabled,
                None,
                None,
            ),
            plugin(
                "dev.example.beta",
                "Beta",
                PluginStatus::Enabled,
                None,
                None,
            ),
        ],
        Vec::new(),
    );
    state.plugins.categories = vec![
        category("work", "Work", None),
        category("sub", "Sub", Some("work")),
    ];
    state
        .plugins
        .category_by_plugin
        .insert("dev.example.beta".into(), "work".into());
    let mut rt = runtime(state, 1280.0, 900.0);
    rt.frame(0.0);
    // Layout measurement fills drop-rect state.
    assert!(
        !rt.state.plugins.row_rects.is_empty(),
        "row layout callbacks must measure drag targets"
    );

    // Below-threshold pointer movement does not start a drag.
    let (alpha_x, alpha_y) = rt.find("plugin-row-dev.example.alpha").unwrap();
    rt.pointer_down(alpha_x, alpha_y);
    rt.frame(0.0);
    rt.pointer_move(alpha_x + 2.0, alpha_y + 1.0);
    rt.frame(0.016);
    assert!(
        rt.state
            .plugins
            .drag
            .as_ref()
            .is_some_and(|drag| !drag.active)
    );
    rt.pointer_up(alpha_x + 2.0, alpha_y + 1.0);
    rt.frame(0.032);
    assert!(rt.state.plugins.drag.is_none());

    // Drag plugin Alpha into category Work (middle band).
    let work_rect = rect(&rt, "plugins-category-work");
    let target = (
        work_rect[0] + work_rect[2] * 0.5,
        work_rect[1] + work_rect[3] * 0.5,
    );
    pointer_drag(&mut rt, "plugin-row-dev.example.alpha", target, false);
    assert!(
        rt.find("plugins-drag-ghost").is_some(),
        "active drag shows a ghost"
    );
    assert!(rt.find("plugins-drop-indicator").is_some());
    assert_eq!(
        rt.state
            .plugins
            .drag
            .as_ref()
            .and_then(|drag| drag.indicator)
            .map(|indicator| indicator.kind),
        Some(crate::features::plugins::PluginDndIndicatorKind::Into)
    );
    rt.pointer_up(target.0, target.1);
    rt.frame(0.048);
    assert_eq!(
        rt.state
            .plugins
            .category_by_plugin
            .get("dev.example.alpha")
            .map(String::as_str),
        Some("work")
    );
    assert!(rt.state.plugins.drag.is_none());
    assert_eq!(
        rt.state.plugins.category_order.get("work"),
        Some(&vec![
            "category:sub".to_string(),
            "plugin:dev.example.beta".to_string(),
            "plugin:dev.example.alpha".to_string()
        ])
    );

    // Reorder within Work: drag Alpha before Beta (top band of the Beta row).
    rt.frame(0.0);
    let beta_rect = rect(&rt, "plugin-row-dev.example.beta");
    let before_beta = (beta_rect[0] + beta_rect[2] * 0.5, beta_rect[1] + 2.0);
    pointer_drag(&mut rt, "plugin-row-dev.example.alpha", before_beta, true);
    assert_eq!(
        rt.state.plugins.category_order.get("work"),
        Some(&vec![
            "category:sub".to_string(),
            "plugin:dev.example.alpha".to_string(),
            "plugin:dev.example.beta".to_string()
        ])
    );

    // Invalid drop: Work category into its descendant Sub must show invalid and not move.
    let sub_rect = rect(&rt, "plugins-category-sub");
    let into_sub = (
        sub_rect[0] + sub_rect[2] * 0.5,
        sub_rect[1] + sub_rect[3] * 0.5,
    );
    pointer_drag(&mut rt, "plugins-category-work", into_sub, false);
    assert_eq!(
        rt.state
            .plugins
            .drag
            .as_ref()
            .and_then(|drag| drag.indicator)
            .map(|indicator| indicator.kind),
        Some(crate::features::plugins::PluginDndIndicatorKind::Invalid)
    );
    rt.pointer_up(into_sub.0, into_sub.1);
    rt.frame(0.064);
    assert!(
        rt.state
            .plugins
            .categories
            .iter()
            .any(|category| category.id == "work" && category.parent.is_none())
    );
    assert!(
        rt.state
            .plugins
            .categories
            .iter()
            .any(|category| category.id == "sub" && category.parent.as_deref() == Some("work"))
    );

    // Blank drop on category restores top-level (drag Sub to blank area below rows).
    let tree_rect = rect(&rt, "plugins-tree");
    let blank = (tree_rect[0] + 20.0, tree_rect[1] + tree_rect[3] - 8.0);
    pointer_drag(&mut rt, "plugins-category-sub", blank, true);
    assert!(
        rt.state
            .plugins
            .categories
            .iter()
            .any(|category| category.id == "sub" && category.parent.is_none())
    );
}

#[test]
fn r7b_tombstone_restore_integration_confirm_flow_and_import_target() {
    let mut state = loaded_state(Vec::new(), Vec::new());
    state.plugins.builtins = vec![PluginBuiltin {
        id: "adlo.builtin.translate".into(),
        name: "翻译".into(),
        version: "0.1.0".into(),
        installed: false,
        dismissed: true,
    }];
    state.plugins.categories = vec![category("work", "Work", None)];
    let mut rt = runtime(state, 1280.0, 900.0);
    assert!(rt.find("plugins-group-default").is_some());
    assert!(rt.find("plugin-tombstone-adlo.builtin.translate").is_some());
    assert!(
        rt.find("plugins-category-default").is_some(),
        "tombstones render inside the default category tree"
    );

    click(&mut rt, "plugin-tombstone-restore-adlo.builtin.translate");
    assert!(rt.find("plugins-restore-confirm").is_some());
    click(&mut rt, "plugins-restore-cancel");
    assert!(rt.find("plugins-restore-confirm").is_none());
    assert!(rt.state.plugins.confirm_restore.is_none());

    click(&mut rt, "plugin-tombstone-adlo.builtin.translate");
    assert_eq!(
        rt.state.plugins.selected.as_deref(),
        Some("adlo.builtin.translate")
    );
    assert!(rt.find("plugin-restore").is_some());
    click(&mut rt, "plugin-restore");
    assert!(rt.find("plugins-restore-confirm").is_some());
    click(&mut rt, "plugins-restore-confirm-button");
    assert!(rt.state.plugins.pending("restore"));
    assert!(rt.state.plugins.confirm_restore.is_none());
    rt.update(|state, _| {
        update(
            state,
            Action::PluginRestored(plugin(
                "adlo.builtin.translate",
                "翻译",
                PluginStatus::Enabled,
                None,
                None,
            )),
        );
    });
    rt.frame(0.0);
    assert!(!rt.state.plugins.pending("restore"));
    assert!(rt.state.plugins.builtins[0].installed);

    // Import target assignment via reduced actions and empty-category entry.
    let mut state = loaded_state(Vec::new(), Vec::new());
    state.plugins.categories = vec![category("work", "Work", None)];
    let effects = update(
        &mut state,
        Action::PluginCategoryDialogOpen(CategoryDialogState {
            mode: CategoryDialogMode::Create {
                parent: Some(Some("work".into())),
            },
        }),
    );
    assert!(effects.is_empty());
    state.plugins.category_dialog_input = TextEdit::new("Deep");
    update(&mut state, Action::PluginCategoryDialogSubmit);
    let deep = state
        .plugins
        .categories
        .iter()
        .find(|category| category.name == "Deep")
        .cloned()
        .unwrap();
    assert_eq!(deep.parent.as_deref(), Some("work"));
    assert_eq!(
        state.plugins.selected_category.as_deref(),
        Some(deep.id.as_str())
    );

    state.plugins.import_target = Some("work".into());
    let effects = update(
        &mut state,
        Action::PluginImported(plugin(
            "dev.example.imported",
            "Imported",
            PluginStatus::Disabled,
            None,
            None,
        )),
    );
    assert_eq!(
        state
            .plugins
            .category_by_plugin
            .get("dev.example.imported")
            .map(String::as_str),
        Some("work")
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::PersistUiState(_)))
    );

    // Empty category entry opens import targeted at that category.
    let mut state = loaded_state(Vec::new(), Vec::new());
    state.plugins.categories = vec![category("empty", "Empty", None)];
    let mut rt = runtime(state, 1280.0, 900.0);
    click(&mut rt, "plugins-empty-category-empty");
    assert_eq!(rt.state.plugins.import_target.as_deref(), Some("empty"));
    assert_eq!(rt.state.plugins.selected_category.as_deref(), Some("empty"));
}

#[test]
fn r7b_category_menu_add_plugin_and_toolbar_toggle_persist() {
    let mut state = loaded_state(
        vec![plugin(
            "dev.example.alpha",
            "Alpha",
            PluginStatus::Enabled,
            Some("desc"),
            Some("Adlo"),
        )],
        Vec::new(),
    );
    state.plugins.categories = vec![category("work", "Work", None)];
    let mut rt = runtime(state, 1280.0, 900.0);
    click(&mut rt, "plugin-row-dev.example.alpha");
    assert_eq!(
        rt.state.plugins.selected.as_deref(),
        Some("dev.example.alpha")
    );
    for key in [
        "plugin-toolbar-center",
        "plugin-toolbar-panel",
        "plugin-toolbar-visibility",
    ] {
        assert!(rt.find(key).is_some(), "missing detail key {key}");
    }
    click(&mut rt, "plugin-toolbar-center");
    assert!(
        rt.state
            .plugins
            .toolbar_visible
            .get("dev.example.alpha")
            .is_some_and(|flags| flags.center && !flags.panel)
    );
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "plugin-toolbar-center").toggled(),
        Some(rune::a11y::Toggled::True)
    );

    click(&mut rt, "plugin-row-menu-dev.example.alpha");
    for key in [
        "plugins-plugin-menu",
        "plugins-plugin-menu-enable",
        "plugins-plugin-menu-stop",
        "plugins-plugin-menu-disable",
        "plugins-plugin-menu-copy-id",
        "plugins-plugin-menu-clear-data",
        "plugins-plugin-menu-uninstall",
    ] {
        assert!(rt.find(key).is_some(), "missing plugin menu key {key}");
    }
    click(&mut rt, "plugins-plugin-menu-stop");
    assert!(rt.state.plugins.pending("status"));
    assert!(rt.find("plugins-plugin-menu").is_none());

    click(&mut rt, "plugins-category-menu-work");
    click(&mut rt, "plugins-category-add-plugin");
    assert_eq!(rt.state.plugins.import_target.as_deref(), Some("work"));
    assert_eq!(rt.state.plugins.selected_category.as_deref(), Some("work"));
    assert!(rt.find("plugins-category-menu").is_none());

    // Reducer-level persisted snapshot includes toolbar toggle and assignments.
    let mut state = loaded_state(
        vec![plugin(
            "dev.example.alpha",
            "Alpha",
            PluginStatus::Enabled,
            None,
            None,
        )],
        Vec::new(),
    );
    state.plugins.categories = vec![category("work", "Work", None)];
    state
        .plugins
        .category_by_plugin
        .insert("dev.example.alpha".into(), "work".into());
    let effects = update(
        &mut state,
        Action::PluginToolbarVisibilityToggle {
            plugin_id: "dev.example.alpha".into(),
            surface: crate::features::plugins::PluginToolbarSurface::Panel,
        },
    );
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
    let plugins_json = serde_json::to_value(state.plugins.preferences()).unwrap();
    assert_eq!(
        plugins_json["toolbarVisible"]["dev.example.alpha"]["panel"],
        true
    );

    let effects = update(
        &mut state,
        Action::PluginCategoryMove(crate::features::plugins::PluginCategoryMove::CategoryInto {
            id: "work".into(),
            category_id: "default".into(),
        }),
    );
    assert!(matches!(effects.as_slice(), [Effect::PersistUiState(_)]));
    assert_eq!(
        state
            .plugins
            .categories
            .iter()
            .find(|category| category.id == "work")
            .and_then(|category| category.parent.as_deref()),
        Some("default")
    );
}
