use super::*;

/// Resolve a new category's parent. `explicit`: outer `None` follows the
/// current selection; `Some(None)` forces top level; `Some(Some(id))` uses the
/// explicit parent when it still exists.
pub fn resolve_new_category_parent(
    categories: &[PluginCategory],
    selected: Option<&str>,
    explicit: Option<Option<String>>,
) -> Option<String> {
    let candidate = match explicit {
        Some(parent) => parent,
        None => selected.map(str::to_string),
    }?;
    if candidate == DEFAULT_PLUGIN_CATEGORY
        || categories.iter().any(|category| category.id == candidate)
    {
        Some(candidate)
    } else {
        None
    }
}

pub fn allocate_category_id(categories: &[PluginCategory]) -> String {
    for index in 1.. {
        let candidate = format!("cat-{index}");
        if !categories.iter().any(|category| category.id == candidate) {
            return candidate;
        }
    }
    "cat-1".to_string()
}

pub fn create_category(
    categories: &mut Vec<PluginCategory>,
    name: &str,
    parent: Option<String>,
) -> Option<PluginCategory> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let parent = parent.filter(|parent| {
        parent == DEFAULT_PLUGIN_CATEGORY
            || categories.iter().any(|category| &category.id == parent)
    });
    let category = PluginCategory {
        id: allocate_category_id(categories),
        name: name.to_string(),
        parent,
    };
    categories.push(category.clone());
    Some(category)
}

pub fn rename_category(categories: &mut [PluginCategory], category_id: &str, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || category_id == DEFAULT_PLUGIN_CATEGORY {
        return false;
    }
    let Some(category) = categories
        .iter_mut()
        .find(|category| category.id == category_id)
    else {
        return false;
    };
    category.name = name.to_string();
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginCategoryDeleteError {
    DefaultCategory,
    CategoryNotFound,
}

pub fn plugin_category_descendants(
    categories: &[PluginCategory],
    category_id: &str,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut guard = BTreeSet::new();
    guard.insert(category_id.to_string());
    let mut queue = std::collections::VecDeque::new();
    queue.push_back(category_id.to_string());
    while let Some(current) = queue.pop_front() {
        for category in categories {
            if category.parent.as_deref() != Some(current.as_str()) || guard.contains(&category.id)
            {
                continue;
            }
            guard.insert(category.id.clone());
            out.push(category.id.clone());
            queue.push_back(category.id.clone());
        }
    }
    out
}

pub fn plugin_category_cascade_ids(
    categories: &[PluginCategory],
    category_id: &str,
) -> Vec<String> {
    let mut ids = vec![category_id.to_string()];
    ids.extend(plugin_category_descendants(categories, category_id));
    ids
}

pub fn delete_plugin_category(
    state: &PluginCategoryDeleteState,
    category_id: &str,
) -> Result<PluginCategoryDeleteOutcome, PluginCategoryDeleteError> {
    if category_id == DEFAULT_PLUGIN_CATEGORY {
        return Err(PluginCategoryDeleteError::DefaultCategory);
    }
    if !state
        .plugin_categories
        .iter()
        .any(|category| category.id == category_id)
    {
        return Err(PluginCategoryDeleteError::CategoryNotFound);
    }
    let removed_category_ids = plugin_category_cascade_ids(&state.plugin_categories, category_id);
    let removed: BTreeSet<String> = removed_category_ids.iter().cloned().collect();
    let plugin_categories: Vec<PluginCategory> = state
        .plugin_categories
        .iter()
        .filter(|category| !removed.contains(&category.id))
        .cloned()
        .collect();
    let mut plugin_category_by_plugin = BTreeMap::new();
    for (plugin_id, assigned) in &state.plugin_category_by_plugin {
        if !removed.contains(assigned) {
            plugin_category_by_plugin.insert(plugin_id.clone(), assigned.clone());
        }
    }
    let removed_category_keys: BTreeSet<String> = removed_category_ids
        .iter()
        .map(|id| category_node_key(id))
        .collect();
    let removed_plugin_keys: BTreeSet<String> = state
        .plugin_category_by_plugin
        .iter()
        .filter(|(_, assigned)| removed.contains(*assigned))
        .map(|(plugin_id, _)| plugin_node_key(plugin_id))
        .collect();
    let mut plugin_category_order = BTreeMap::new();
    for (key, list) in &state.plugin_category_order {
        if removed.contains(key) {
            continue;
        }
        let filtered: Vec<String> = list
            .iter()
            .filter(|entry| {
                !removed_category_keys.contains(*entry) && !removed_plugin_keys.contains(*entry)
            })
            .cloned()
            .collect();
        plugin_category_order.insert(key.clone(), filtered);
    }
    Ok(PluginCategoryDeleteOutcome {
        state: PluginCategoryDeleteState {
            plugin_categories,
            plugin_category_by_plugin,
            plugin_category_order,
        },
        removed_category_ids,
    })
}
