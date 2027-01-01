//! R7b plugin categories, tree/list/search models and persisted preference
//! snapshot. Pure data transformations; no rendering or transport.

use std::collections::{BTreeMap, BTreeSet};

use adlo_protocol::{PluginBuiltin, PluginStatus, PluginSummary};
use serde::{Deserialize, Serialize, Serializer};

mod prefs;
pub use prefs::*;
mod categories;
pub use categories::*;
mod category_move;
pub use category_move::*;
mod tree;
pub use tree::*;

pub const DEFAULT_PLUGIN_CATEGORY: &str = "default";
pub const CATEGORY_NODE_KEY_PREFIX: &str = "category:";
pub const PLUGIN_NODE_KEY_PREFIX: &str = "plugin:";
pub const PLUGINS_NAVIGATOR_WIDTH_MIN: f32 = 180.0;
pub const PLUGINS_NAVIGATOR_WIDTH_MAX: f32 = 300.0;
pub const DEFAULT_PLUGINS_NAVIGATOR_WIDTH: f32 = PLUGINS_NAVIGATOR_WIDTH_MIN;

#[cfg(test)]
mod tests {
    use super::*;
    use adlo_protocol::{PluginBuiltin, PluginSummary};

    fn plugin(id: &str, name: &str, status: PluginStatus) -> PluginSummary {
        PluginSummary {
            id: id.into(),
            name: name.into(),
            version: "1.0.0".into(),
            description: Some(format!("{name} description")),
            author: Some("Adlo".into()),
            status,
            capabilities: Vec::new(),
            grants: Vec::new(),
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

    #[test]
    fn move_nested_category_and_plugin_into_and_after_anchor() {
        let state = PluginCategoryMoveState {
            plugin_categories: vec![
                category("work", "Work", None),
                category("sub", "Sub", Some("work")),
            ],
            plugin_category_by_plugin: BTreeMap::from([("a".into(), "work".into())]),
            plugin_category_order: BTreeMap::new(),
            plugin_ids: vec!["a".into(), "b".into()],
        };
        let moved = apply_plugin_category_move(
            &state,
            &PluginCategoryMove::CategoryInto {
                id: "sub".into(),
                category_id: "default".into(),
            },
        )
        .unwrap();
        assert_eq!(
            moved
                .plugin_categories
                .iter()
                .find(|c| c.id == "sub")
                .unwrap()
                .parent
                .as_deref(),
            Some("default")
        );
        let nested = apply_plugin_category_move(
            &state,
            &PluginCategoryMove::PluginInto {
                id: "b".into(),
                category_id: "sub".into(),
            },
        )
        .unwrap();
        assert_eq!(
            nested
                .plugin_category_by_plugin
                .get("b")
                .map(String::as_str),
            Some("sub")
        );
        let ordered = apply_plugin_category_move(
            &state,
            &PluginCategoryMove::PluginInsert {
                id: "b".into(),
                category_id: "work".into(),
                index: 0,
            },
        )
        .unwrap();
        let keys = sibling_keys_for(&ordered, "work");
        assert_eq!(keys.first().map(String::as_str), Some("plugin:b"));
        assert_eq!(
            validate_plugin_category_move(
                &state,
                &PluginCategoryMove::CategoryInto {
                    id: "work".into(),
                    category_id: "sub".into(),
                }
            ),
            Some(PluginCategoryMoveError::CategoryIntoDescendant)
        );
        assert_eq!(
            validate_plugin_category_move(
                &state,
                &PluginCategoryMove::CategoryInto {
                    id: "work".into(),
                    category_id: "work".into(),
                }
            ),
            Some(PluginCategoryMoveError::CategoryIntoSelf)
        );
    }

    #[test]
    fn delete_category_cascades_and_moves_plugins_to_default() {
        let state = PluginCategoryDeleteState {
            plugin_categories: vec![
                category("a", "A", None),
                category("b", "B", Some("a")),
                category("c", "C", None),
            ],
            plugin_category_by_plugin: BTreeMap::from([
                ("p1".into(), "a".into()),
                ("p2".into(), "b".into()),
                ("p3".into(), "c".into()),
            ]),
            plugin_category_order: BTreeMap::from([
                ("a".into(), vec!["category:b".into(), "plugin:p1".into()]),
                (
                    "default".into(),
                    vec!["category:a".into(), "plugin:p2".into()],
                ),
            ]),
        };
        let outcome = delete_plugin_category(&state, "a").unwrap();
        assert_eq!(outcome.removed_category_ids, ["a", "b"]);
        assert_eq!(outcome.state.plugin_categories.len(), 1);
        assert!(!outcome.state.plugin_category_by_plugin.contains_key("p1"));
        assert!(!outcome.state.plugin_category_by_plugin.contains_key("p2"));
        assert_eq!(
            outcome
                .state
                .plugin_category_by_plugin
                .get("p3")
                .map(String::as_str),
            Some("c")
        );
        assert!(!outcome.state.plugin_category_order.contains_key("a"));
        assert!(outcome.state.plugin_category_order["default"].is_empty());
        assert_eq!(
            delete_plugin_category(&state, "default").unwrap_err(),
            PluginCategoryDeleteError::DefaultCategory
        );
    }

    #[test]
    fn tree_list_and_search_follow_same_ordering() {
        let plugins = vec![
            plugin("p1", "Alpha", PluginStatus::Enabled),
            plugin("p2", "Beta", PluginStatus::Stopped),
            plugin("p3", "Gamma", PluginStatus::Disabled),
        ];
        let categories = vec![
            category("work", "Work", None),
            category("empty", "Empty", None),
        ];
        let by_plugin = BTreeMap::from([("p2".into(), "work".into())]);
        let order = BTreeMap::new();
        let removed = vec![PluginBuiltin {
            id: "adlo.builtin".into(),
            name: "Builtin".into(),
            version: "0.1.0".into(),
            installed: false,
            dismissed: true,
        }];
        let input = PluginNavigationInput {
            categories: &categories,
            plugins: &plugins,
            category_by_plugin: &by_plugin,
            category_order: &order,
            default_category_name: "Default",
            removed_builtins: &removed,
        };
        let sections = build_plugin_sections(&input);
        assert_eq!(
            sections.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            ["default", "work", "empty"]
        );
        assert_eq!(sections[0].plugin_count, 3);
        let groups = build_plugin_list_groups(&input, false);
        assert_eq!(
            groups
                .iter()
                .map(|g| g.category_id.as_str())
                .collect::<Vec<_>>(),
            ["default", "work"]
        );
        let searched = filter_plugin_search_results(&plugins, "desc", &BTreeSet::new());
        assert_eq!(searched.len(), 3);
        let filtered = filter_plugin_search_results(
            &plugins,
            "alpha",
            &BTreeSet::from([PluginStatusFilter::Enabled]),
        );
        assert_eq!(filtered.len(), 1);
        assert!(
            filter_plugin_search_results(
                &plugins,
                "alpha",
                &BTreeSet::from([PluginStatusFilter::Disabled])
            )
            .is_empty()
        );
        assert!(filter_plugin_search_results(&plugins, "  ", &BTreeSet::new()).is_empty());
    }

    #[test]
    fn preferences_restore_validates_stale_categories_and_ids() {
        let raw = serde_json::json!({
            "navigatorMode": "bogus",
            "navigatorWidth": 9999,
            "categories": [
                {"id": "default", "name": "x", "parent": null},
                {"id": "a", "name": "A", "parent": "missing"},
                {"id": "b", "name": "B", "parent": "a"},
                {"id": "a", "name": "Duplicate", "parent": null},
                {"id": "loop1", "name": "L1", "parent": "loop2"},
                {"id": "loop2", "name": "L2", "parent": "loop1"}
            ],
            "categoryByPlugin": {"p1": "a", "p2": "stale", "p3": "default"},
            "categoryOrder": {"a": ["category:b", "category:ghost", "junk"], "ghost": []},
            "categoryExpanded": {"a": false, "ghost": true},
            "statusFilter": ["enabled", "bogus"],
            "toolbarVisible": {"p1": {"center": true, "panel": false}}
        });
        let prefs = PluginUiPreferences::from_value(&raw);
        assert_eq!(prefs.navigator_mode, PluginNavigatorMode::Tree);
        assert_eq!(prefs.navigator_width, PLUGINS_NAVIGATOR_WIDTH_MAX);
        assert_eq!(
            prefs
                .categories
                .iter()
                .map(|c| c.id.as_str())
                .collect::<Vec<_>>(),
            ["a", "b", "loop1", "loop2"]
        );
        let a = prefs.categories.iter().find(|c| c.id == "a").unwrap();
        assert_eq!(a.parent, None);
        assert!(!prefs.category_by_plugin.contains_key("p2"));
        assert!(!prefs.category_by_plugin.contains_key("p3"));
        assert_eq!(
            prefs.category_by_plugin.get("p1").map(String::as_str),
            Some("a")
        );
        assert_eq!(prefs.category_order["a"], ["category:b"]);
        assert_eq!(prefs.category_expanded.get("a"), Some(&false));
        assert_eq!(prefs.status_filter, [PluginStatusFilter::Enabled]);
        assert!(prefs.toolbar_visible["p1"].center);
    }
}
