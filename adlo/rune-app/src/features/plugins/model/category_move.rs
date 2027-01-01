use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginCategoryMove {
    PluginInto {
        id: String,
        category_id: String,
    },
    PluginInsert {
        id: String,
        category_id: String,
        index: usize,
    },
    CategoryInto {
        id: String,
        category_id: String,
    },
    CategoryInsert {
        id: String,
        parent: Option<String>,
        index: usize,
    },
    CategoryNewRoot {
        id: String,
        index: usize,
    },
}

impl PluginCategoryMove {
    pub fn id(&self) -> &str {
        match self {
            Self::PluginInto { id, .. }
            | Self::PluginInsert { id, .. }
            | Self::CategoryInto { id, .. }
            | Self::CategoryInsert { id, .. }
            | Self::CategoryNewRoot { id, .. } => id,
        }
    }

    fn is_plugin(&self) -> bool {
        matches!(self, Self::PluginInto { .. } | Self::PluginInsert { .. })
    }

    fn target_category(&self) -> &str {
        match self {
            Self::PluginInto { category_id, .. } | Self::PluginInsert { category_id, .. } => {
                category_id
            }
            _ => unreachable!("category move has no target category"),
        }
    }

    fn next_parent(&self) -> Option<String> {
        match self {
            Self::CategoryInto { category_id, .. } => Some(category_id.clone()),
            Self::CategoryInsert { parent, .. } => parent.clone(),
            Self::CategoryNewRoot { .. } => None,
            _ => unreachable!("plugin move has no parent category"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginCategoryMoveError {
    PluginNotFound,
    CategoryNotFound,
    CategoryIntoSelf,
    CategoryIntoDescendant,
    TargetMissing,
}

pub(super) fn effective_categories(categories: &[PluginCategory]) -> Vec<PluginCategory> {
    let mut all = vec![PluginCategory {
        id: DEFAULT_PLUGIN_CATEGORY.to_string(),
        name: "default".to_string(),
        parent: None,
    }];
    all.extend(
        categories
            .iter()
            .filter(|category| category.id != DEFAULT_PLUGIN_CATEGORY)
            .cloned(),
    );
    all
}

pub fn is_known_plugin_category(state: &PluginCategoryMoveState, category_id: &str) -> bool {
    effective_categories(&state.plugin_categories)
        .iter()
        .any(|category| category.id == category_id)
}

pub fn plugin_category_parent_of(
    state: &PluginCategoryMoveState,
    category_id: &str,
) -> Option<String> {
    state
        .plugin_categories
        .iter()
        .find(|category| category.id == category_id)
        .and_then(|category| category.parent.clone())
}

pub fn is_descendant(categories: &[PluginCategory], id: &str, ancestor_id: &str) -> bool {
    let mut cursor = categories
        .iter()
        .find(|category| category.id == id)
        .and_then(|category| category.parent.clone());
    let mut guard = BTreeSet::new();
    while let Some(parent) = cursor {
        if !guard.insert(parent.clone()) {
            return false;
        }
        if parent == ancestor_id {
            return true;
        }
        cursor = categories
            .iter()
            .find(|category| category.id == parent)
            .and_then(|category| category.parent.clone());
    }
    false
}

pub fn index_after_removing(sequence: &[String], moving_key: &str, index: usize) -> usize {
    if let Some(moving_index) = sequence.iter().position(|key| key == moving_key)
        && moving_index < index
    {
        index - 1
    } else {
        index
    }
}

pub(super) fn reinsert(list: Vec<String>, id: &str, index: usize) -> Vec<String> {
    let mut without: Vec<String> = list.into_iter().filter(|entry| entry != id).collect();
    let clamped = index.min(without.len());
    without.insert(clamped, id.to_string());
    without
}

pub fn plugin_parent_of(state: &PluginCategoryMoveState, plugin_id: &str) -> String {
    let assigned = state
        .plugin_category_by_plugin
        .get(plugin_id)
        .cloned()
        .unwrap_or_else(|| DEFAULT_PLUGIN_CATEGORY.to_string());
    if is_known_plugin_category(state, &assigned) {
        assigned
    } else {
        DEFAULT_PLUGIN_CATEGORY.to_string()
    }
}

pub(super) fn default_sibling_keys(
    state: &PluginCategoryMoveState,
    category_id: &str,
) -> Vec<String> {
    let mut keys: Vec<String> = state
        .plugin_categories
        .iter()
        .filter(|category| category.parent.as_deref() == Some(category_id))
        .map(|category| category_node_key(&category.id))
        .collect();
    keys.extend(
        state
            .plugin_ids
            .iter()
            .filter(|plugin_id| plugin_parent_of(state, plugin_id) == category_id)
            .map(|plugin_id| plugin_node_key(plugin_id)),
    );
    keys
}

pub(super) fn merge_custom_order(
    fallback: Vec<String>,
    stored_keys: Option<&Vec<String>>,
) -> Vec<String> {
    let Some(stored_keys) = stored_keys.filter(|keys| !keys.is_empty()) else {
        return fallback;
    };
    let kind_rank = |key: &str| -> u8 {
        if key.starts_with(CATEGORY_NODE_KEY_PREFIX) {
            0
        } else {
            1
        }
    };
    let mut by_key: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for (rank, key) in fallback.iter().enumerate() {
        by_key
            .entry(key.clone())
            .or_insert_with(|| (key.clone(), rank));
    }
    let mut listed = BTreeSet::new();
    let mut result: Vec<(String, usize)> = Vec::new();
    for key in stored_keys {
        if listed.contains(key) {
            continue;
        }
        let Some(hit) = by_key.get(key) else {
            continue;
        };
        listed.insert(key.clone());
        result.push(hit.clone());
    }
    if result.is_empty() {
        return fallback;
    }
    let unlisted: Vec<(String, usize)> = fallback
        .iter()
        .enumerate()
        .filter(|(_, key)| !listed.contains(*key))
        .map(|(rank, key)| (key.clone(), rank))
        .collect();
    for (key, rank) in unlisted {
        let next_kind = kind_rank(&key);
        let mut last_lower_kind_index: Option<usize> = None;
        let mut same_kind_indices = Vec::new();
        for (index, (item, _)) in result.iter().enumerate() {
            let kind = kind_rank(item);
            if kind < next_kind {
                last_lower_kind_index = Some(index);
            } else if kind == next_kind {
                same_kind_indices.push(index);
            }
        }
        let mut insert_at;
        if !same_kind_indices.is_empty() {
            let mut anchor_index: Option<usize> = None;
            for index in same_kind_indices {
                if result[index].1 < rank {
                    anchor_index = Some(index);
                }
            }
            insert_at = anchor_index.map(|index| index + 1).unwrap_or_else(|| {
                result
                    .iter()
                    .position(|(item, _)| kind_rank(item) == next_kind)
                    .unwrap_or(0)
            });
        } else {
            insert_at = result.len();
            for (index, (item, _)) in result.iter().enumerate() {
                if kind_rank(item) > next_kind {
                    insert_at = index;
                    break;
                }
            }
        }
        if let Some(last) = last_lower_kind_index {
            insert_at = insert_at.max(last + 1);
        }
        result.insert(insert_at.min(result.len()), (key, rank));
    }
    result.into_iter().map(|(key, _)| key).collect()
}

pub fn sibling_keys_for(state: &PluginCategoryMoveState, category_id: &str) -> Vec<String> {
    let fallback = default_sibling_keys(state, category_id);
    merge_custom_order(fallback, state.plugin_category_order.get(category_id))
}

pub fn validate_plugin_category_move(
    state: &PluginCategoryMoveState,
    movement: &PluginCategoryMove,
) -> Option<PluginCategoryMoveError> {
    if movement.is_plugin() {
        if !state.plugin_ids.iter().any(|id| id == movement.id()) {
            return Some(PluginCategoryMoveError::PluginNotFound);
        }
        if !is_known_plugin_category(state, movement.target_category()) {
            return Some(PluginCategoryMoveError::TargetMissing);
        }
        return None;
    }
    let moving = state
        .plugin_categories
        .iter()
        .find(|category| category.id == movement.id());
    if moving.is_none() {
        return Some(PluginCategoryMoveError::CategoryNotFound);
    }
    let next_parent = movement.next_parent();
    if next_parent.as_deref() == Some(movement.id()) {
        return Some(PluginCategoryMoveError::CategoryIntoSelf);
    }
    if let Some(parent) = next_parent {
        if !is_known_plugin_category(state, &parent) {
            return Some(PluginCategoryMoveError::TargetMissing);
        }
        if is_descendant(&state.plugin_categories, &parent, movement.id()) {
            return Some(PluginCategoryMoveError::CategoryIntoDescendant);
        }
    }
    None
}

pub(super) fn without_key_everywhere(
    order: &BTreeMap<String, Vec<String>>,
    key: &str,
) -> BTreeMap<String, Vec<String>> {
    order
        .iter()
        .map(|(category_id, list)| {
            (
                category_id.clone(),
                list.iter()
                    .filter(|entry| entry.as_str() != key)
                    .cloned()
                    .collect(),
            )
        })
        .collect()
}

pub fn apply_plugin_category_move(
    state: &PluginCategoryMoveState,
    movement: &PluginCategoryMove,
) -> Result<PluginCategoryMoveState, PluginCategoryMoveError> {
    if let Some(error) = validate_plugin_category_move(state, movement) {
        return Err(error);
    }
    match movement {
        PluginCategoryMove::PluginInto { id, category_id }
        | PluginCategoryMove::PluginInsert {
            id,
            category_id,
            index: _,
        } => {
            let key = plugin_node_key(id);
            let target_list = sibling_keys_for(state, category_id);
            let index = match movement {
                PluginCategoryMove::PluginInto { .. } => target_list.len(),
                PluginCategoryMove::PluginInsert { index, .. } => *index,
                _ => unreachable!(),
            };
            let mut next_order = without_key_everywhere(&state.plugin_category_order, &key);
            next_order.insert(category_id.clone(), reinsert(target_list, &key, index));
            let mut next_by_plugin = state.plugin_category_by_plugin.clone();
            next_by_plugin.insert(id.clone(), category_id.clone());
            Ok(PluginCategoryMoveState {
                plugin_categories: state.plugin_categories.clone(),
                plugin_category_by_plugin: next_by_plugin,
                plugin_category_order: next_order,
                plugin_ids: state.plugin_ids.clone(),
            })
        }
        PluginCategoryMove::CategoryInto { id, .. }
        | PluginCategoryMove::CategoryInsert { id, .. }
        | PluginCategoryMove::CategoryNewRoot { id, .. } => {
            let Some(moved) = state
                .plugin_categories
                .iter()
                .find(|category| &category.id == id)
            else {
                return Err(PluginCategoryMoveError::CategoryNotFound);
            };
            let key = category_node_key(id);
            let next_parent = movement.next_parent();
            if next_parent.is_none() {
                let with_parent = PluginCategory {
                    parent: None,
                    ..moved.clone()
                };
                let rest: Vec<PluginCategory> = state
                    .plugin_categories
                    .iter()
                    .filter(|category| &category.id != id)
                    .cloned()
                    .collect();
                let sibling_ids: Vec<String> = rest
                    .iter()
                    .filter(|category| category.parent.is_none())
                    .map(|category| category.id.clone())
                    .collect();
                let index = match movement {
                    PluginCategoryMove::CategoryInsert {
                        parent: None,
                        index,
                        ..
                    } => *index,
                    PluginCategoryMove::CategoryNewRoot { index, .. } => *index,
                    _ => sibling_ids.len(),
                };
                let ordered_siblings = reinsert(sibling_ids, id, index);
                let mut by_id: BTreeMap<String, PluginCategory> = rest
                    .iter()
                    .cloned()
                    .map(|category| (category.id.clone(), category))
                    .collect();
                by_id.insert(id.clone(), with_parent);
                let sibling_set: BTreeSet<String> = ordered_siblings.iter().cloned().collect();
                let others: Vec<PluginCategory> = rest
                    .iter()
                    .filter(|category| !sibling_set.contains(&category.id))
                    .cloned()
                    .collect();
                let ordered_group: Vec<PluginCategory> = ordered_siblings
                    .into_iter()
                    .filter_map(|id| by_id.get(&id).cloned())
                    .collect();
                let mut next_categories = others;
                next_categories.extend(ordered_group);
                return Ok(PluginCategoryMoveState {
                    plugin_categories: next_categories,
                    plugin_category_by_plugin: state.plugin_category_by_plugin.clone(),
                    plugin_category_order: without_key_everywhere(
                        &state.plugin_category_order,
                        &key,
                    ),
                    plugin_ids: state.plugin_ids.clone(),
                });
            }
            let parent = next_parent.expect("checked above");
            let mut next_order = without_key_everywhere(&state.plugin_category_order, &key);
            let target_list = sibling_keys_for(state, &parent);
            let index = match movement {
                PluginCategoryMove::CategoryInsert { index, .. } => *index,
                _ => target_list.len(),
            };
            next_order.insert(parent.clone(), reinsert(target_list, &key, index));
            let next_categories = state
                .plugin_categories
                .iter()
                .map(|category| {
                    if category.id == *id {
                        PluginCategory {
                            parent: Some(parent.clone()),
                            ..category.clone()
                        }
                    } else {
                        category.clone()
                    }
                })
                .collect();
            Ok(PluginCategoryMoveState {
                plugin_categories: next_categories,
                plugin_category_by_plugin: state.plugin_category_by_plugin.clone(),
                plugin_category_order: next_order,
                plugin_ids: state.plugin_ids.clone(),
            })
        }
    }
}
