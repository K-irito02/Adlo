use super::*;

#[derive(Clone, Debug, PartialEq)]
pub struct PluginNavigationInput<'a> {
    pub categories: &'a [PluginCategory],
    pub plugins: &'a [PluginSummary],
    pub category_by_plugin: &'a BTreeMap<String, String>,
    pub category_order: &'a BTreeMap<String, Vec<String>>,
    pub default_category_name: &'a str,
    pub removed_builtins: &'a [PluginBuiltin],
}

pub(super) struct NavigationContext {
    all_categories: Vec<PluginCategory>,
    known: BTreeSet<String>,
    category_by_plugin: BTreeMap<String, String>,
    category_order: BTreeMap<String, Vec<String>>,
    plugin_ids: Vec<String>,
}

impl NavigationContext {
    fn new(input: &PluginNavigationInput<'_>) -> Self {
        let mut all_categories = vec![PluginCategory {
            id: DEFAULT_PLUGIN_CATEGORY.to_string(),
            name: input.default_category_name.to_string(),
            parent: None,
        }];
        all_categories.extend(
            input
                .categories
                .iter()
                .filter(|category| category.id != DEFAULT_PLUGIN_CATEGORY)
                .cloned(),
        );
        let known = known_category_ids(input.categories);
        let plugin_ids: Vec<String> = input
            .plugins
            .iter()
            .map(|plugin| plugin.id.clone())
            .collect();
        Self {
            all_categories,
            known,
            category_by_plugin: input.category_by_plugin.clone(),
            category_order: input.category_order.clone(),
            plugin_ids,
        }
    }

    fn move_state(&self) -> PluginCategoryMoveState {
        PluginCategoryMoveState {
            plugin_categories: self
                .all_categories
                .iter()
                .filter(|category| category.id != DEFAULT_PLUGIN_CATEGORY)
                .cloned()
                .collect(),
            plugin_category_by_plugin: self.category_by_plugin.clone(),
            plugin_category_order: self.category_order.clone(),
            plugin_ids: self.plugin_ids.clone(),
        }
    }

    fn category_of(&self, plugin_id: &str) -> String {
        let assigned = self
            .category_by_plugin
            .get(plugin_id)
            .cloned()
            .unwrap_or_else(|| DEFAULT_PLUGIN_CATEGORY.to_string());
        if self.known.contains(&assigned) {
            assigned
        } else {
            DEFAULT_PLUGIN_CATEGORY.to_string()
        }
    }

    fn sibling_keys(&self, category_id: &str) -> Vec<String> {
        sibling_keys_for(&self.move_state(), category_id)
    }

    fn plugins_in_category<'a>(
        &self,
        input: &'a PluginNavigationInput<'a>,
        category_id: &str,
    ) -> Vec<&'a PluginSummary> {
        let members: Vec<&PluginSummary> = input
            .plugins
            .iter()
            .filter(|plugin| self.category_of(&plugin.id) == category_id)
            .collect();
        if members.is_empty() {
            return members;
        }
        let rank: BTreeMap<String, usize> = self
            .sibling_keys(category_id)
            .into_iter()
            .filter(|key| key.starts_with(PLUGIN_NODE_KEY_PREFIX))
            .enumerate()
            .map(|(index, key)| (key, index))
            .collect();
        let mut sorted = members;
        sorted.sort_by_key(|plugin| {
            rank.get(&plugin_node_key(&plugin.id))
                .copied()
                .unwrap_or(usize::MAX)
        });
        sorted
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginNodeType {
    Category,
    Plugin,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginTreeNode {
    pub path: String,
    pub name: String,
    pub node_type: PluginNodeType,
    pub category_id: Option<String>,
    pub plugin_id: Option<String>,
    pub plugin_count: Option<usize>,
    pub status: Option<PluginStatus>,
    pub version: Option<String>,
    pub removed: bool,
    pub children: Vec<PluginTreeNode>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginSection {
    pub id: String,
    pub name: String,
    pub plugin_count: usize,
    pub nodes: Vec<PluginTreeNode>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginListGroup {
    pub category_id: String,
    pub path: String,
    pub plugins: Vec<PluginSummary>,
    pub removed_builtins: Vec<PluginBuiltin>,
}

pub(super) fn category_name_chain(
    by_id: &BTreeMap<String, &PluginCategory>,
    category_id: &str,
    guard: &mut BTreeSet<String>,
) -> Vec<String> {
    let Some(category) = by_id.get(category_id) else {
        return Vec::new();
    };
    if !guard.insert(category_id.to_string()) {
        return Vec::new();
    }
    let mut chain = match category.parent.as_deref() {
        Some(parent) => category_name_chain(by_id, parent, guard),
        None => Vec::new(),
    };
    chain.push(category.name.clone());
    chain
}

pub(super) fn category_path_of(
    categories: &[PluginCategory],
    category_id: &str,
    default_name: &str,
) -> String {
    if category_id == DEFAULT_PLUGIN_CATEGORY {
        return default_name.to_string();
    }
    let by_id: BTreeMap<String, &PluginCategory> = categories
        .iter()
        .map(|category| (category.id.clone(), category))
        .collect();
    if !by_id.contains_key(category_id) {
        return default_name.to_string();
    }
    let mut guard = BTreeSet::new();
    let chain = category_name_chain(&by_id, category_id, &mut guard);
    if chain.is_empty() {
        default_name.to_string()
    } else {
        chain.join(" / ")
    }
}

pub fn plugin_category_path(
    categories: &[PluginCategory],
    category_by_plugin: &BTreeMap<String, String>,
    plugin_id: &str,
    default_name: &str,
) -> String {
    let known = known_category_ids(categories);
    let assigned = category_by_plugin
        .get(plugin_id)
        .cloned()
        .unwrap_or_else(|| DEFAULT_PLUGIN_CATEGORY.to_string());
    let category_id = if known.contains(&assigned) {
        assigned
    } else {
        DEFAULT_PLUGIN_CATEGORY.to_string()
    };
    category_path_of(categories, &category_id, default_name)
}

pub fn restorable_removed_builtins(
    builtins: &[PluginBuiltin],
    plugins: &[PluginSummary],
) -> Vec<PluginBuiltin> {
    let registered: BTreeSet<&str> = plugins.iter().map(|plugin| plugin.id.as_str()).collect();
    builtins
        .iter()
        .filter(|entry| {
            entry.dismissed && !entry.installed && !registered.contains(entry.id.as_str())
        })
        .cloned()
        .collect()
}

pub(super) fn build_plugin_tree_from_context(
    input: &PluginNavigationInput<'_>,
    context: &NavigationContext,
    category: &PluginCategory,
    visited: &BTreeSet<String>,
    removed_builtins: &[PluginBuiltin],
) -> PluginTreeNode {
    let mut next_visited = visited.clone();
    next_visited.insert(category.id.clone());
    let child_categories: Vec<&PluginCategory> = context
        .all_categories
        .iter()
        .filter(|candidate| candidate.parent.as_deref() == Some(category.id.as_str()))
        .collect();
    let plugins = context.plugins_in_category(input, &category.id);
    let child_groups: Vec<PluginTreeNode> = child_categories
        .iter()
        .filter(|candidate| !next_visited.contains(&candidate.id))
        .map(|candidate| {
            build_plugin_tree_from_context(
                input,
                context,
                candidate,
                &next_visited,
                removed_builtins,
            )
        })
        .collect();
    let category_nodes: BTreeMap<String, &PluginTreeNode> = child_groups
        .iter()
        .map(|node| {
            (
                category_node_key(node.category_id.as_deref().unwrap_or("")),
                node,
            )
        })
        .collect();
    let mut plugin_nodes: BTreeMap<String, PluginTreeNode> = BTreeMap::new();
    for plugin in &plugins {
        plugin_nodes.insert(
            plugin_node_key(&plugin.id),
            PluginTreeNode {
                path: format!("{PLUGIN_NODE_KEY_PREFIX}{}", plugin.id),
                name: plugin.name.clone(),
                node_type: PluginNodeType::Plugin,
                category_id: None,
                plugin_id: Some(plugin.id.clone()),
                plugin_count: None,
                status: Some(plugin.status),
                version: Some(plugin.version.clone()),
                removed: false,
                children: Vec::new(),
            },
        );
    }
    let mut children: Vec<PluginTreeNode> = Vec::new();
    for key in context.sibling_keys(&category.id) {
        if let Some(node) = category_nodes.get(&key) {
            children.push((*node).clone());
        } else if let Some(node) = plugin_nodes.get(&key) {
            children.push(node.clone());
        }
    }
    let removed_nodes: Vec<PluginTreeNode> = if category.id == DEFAULT_PLUGIN_CATEGORY {
        removed_builtins
            .iter()
            .map(|entry| PluginTreeNode {
                path: format!("{PLUGIN_NODE_KEY_PREFIX}{}", entry.id),
                name: entry.name.clone(),
                node_type: PluginNodeType::Plugin,
                category_id: None,
                plugin_id: Some(entry.id.clone()),
                plugin_count: None,
                status: None,
                version: Some(entry.version.clone()),
                removed: true,
                children: Vec::new(),
            })
            .collect()
    } else {
        Vec::new()
    };
    let plugin_count = plugins.len() + removed_nodes.len();
    children.extend(removed_nodes);
    PluginTreeNode {
        path: format!("{CATEGORY_NODE_KEY_PREFIX}{}", category.id),
        name: category.name.clone(),
        node_type: PluginNodeType::Category,
        category_id: Some(category.id.clone()),
        plugin_id: None,
        plugin_count: Some(plugin_count),
        status: None,
        version: None,
        removed: false,
        children,
    }
}

pub fn build_plugin_tree(input: &PluginNavigationInput<'_>) -> Vec<PluginTreeNode> {
    let context = NavigationContext::new(input);
    let top_categories: Vec<&PluginCategory> = context
        .all_categories
        .iter()
        .filter(|category| {
            category.parent.is_none()
                || !context
                    .known
                    .contains(category.parent.as_deref().unwrap_or_default())
        })
        .collect();
    top_categories
        .into_iter()
        .map(|category| {
            build_plugin_tree_from_context(
                input,
                &context,
                category,
                &BTreeSet::new(),
                input.removed_builtins,
            )
        })
        .collect()
}

pub fn build_plugin_sections(input: &PluginNavigationInput<'_>) -> Vec<PluginSection> {
    build_plugin_tree(input)
        .into_iter()
        .map(|node| PluginSection {
            id: node.category_id.unwrap_or_else(|| {
                node.path
                    .trim_start_matches(CATEGORY_NODE_KEY_PREFIX)
                    .to_string()
            }),
            name: node.name,
            plugin_count: node.plugin_count.unwrap_or(0),
            nodes: node.children,
        })
        .collect()
}

pub(super) fn ordered_category_ids(context: &NavigationContext) -> Vec<String> {
    let mut ordered = Vec::new();
    let mut visited = BTreeSet::new();
    fn visit(
        context: &NavigationContext,
        category_id: &str,
        ordered: &mut Vec<String>,
        visited: &mut BTreeSet<String>,
    ) {
        if !visited.insert(category_id.to_string()) {
            return;
        }
        ordered.push(category_id.to_string());
        for key in context.sibling_keys(category_id) {
            if let Some(id) = key.strip_prefix(CATEGORY_NODE_KEY_PREFIX) {
                visit(context, id, ordered, visited);
            }
        }
    }
    visit(context, DEFAULT_PLUGIN_CATEGORY, &mut ordered, &mut visited);
    for category in &context.all_categories {
        if category.id == DEFAULT_PLUGIN_CATEGORY {
            continue;
        }
        if category.parent.is_none()
            || !context
                .known
                .contains(category.parent.as_deref().unwrap_or_default())
        {
            visit(context, &category.id, &mut ordered, &mut visited);
        }
    }
    ordered
}

pub fn build_plugin_list_groups(
    input: &PluginNavigationInput<'_>,
    include_empty_groups: bool,
) -> Vec<PluginListGroup> {
    let context = NavigationContext::new(input);
    ordered_category_ids(&context)
        .into_iter()
        .filter_map(|category_id| {
            let plugins: Vec<PluginSummary> = context
                .plugins_in_category(input, &category_id)
                .into_iter()
                .cloned()
                .collect();
            let removed_builtins: Vec<PluginBuiltin> = if category_id == DEFAULT_PLUGIN_CATEGORY {
                input.removed_builtins.to_vec()
            } else {
                Vec::new()
            };
            if !include_empty_groups && plugins.is_empty() && removed_builtins.is_empty() {
                return None;
            }
            Some(PluginListGroup {
                category_id: category_id.clone(),
                path: category_path_of(input.categories, &category_id, input.default_category_name),
                plugins,
                removed_builtins,
            })
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PluginStatusCounts {
    pub enabled: usize,
    pub stopped: usize,
    pub disabled: usize,
}

impl PluginStatusCounts {
    pub fn get(self, filter: PluginStatusFilter) -> usize {
        match filter {
            PluginStatusFilter::Enabled => self.enabled,
            PluginStatusFilter::Stopped => self.stopped,
            PluginStatusFilter::Disabled => self.disabled,
        }
    }
}

pub fn plugin_status_counts(plugins: &[PluginSummary]) -> PluginStatusCounts {
    let mut counts = PluginStatusCounts::default();
    for plugin in plugins {
        match plugin.status {
            PluginStatus::Enabled => counts.enabled += 1,
            PluginStatus::Stopped => counts.stopped += 1,
            PluginStatus::Disabled => counts.disabled += 1,
        }
    }
    counts
}

pub fn filter_plugin_search_results<'a>(
    plugins: &'a [PluginSummary],
    query: &str,
    status_filter: &BTreeSet<PluginStatusFilter>,
) -> Vec<&'a PluginSummary> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    plugins
        .iter()
        .filter(|plugin| {
            let matches_query = plugin.name.to_lowercase().contains(&needle)
                || plugin.id.to_lowercase().contains(&needle)
                || plugin
                    .description
                    .as_deref()
                    .is_some_and(|description| description.to_lowercase().contains(&needle))
                || plugin
                    .author
                    .as_deref()
                    .is_some_and(|author| author.to_lowercase().contains(&needle));
            let matches_status = status_filter.is_empty()
                || status_filter.contains(&PluginStatusFilter::from_status(plugin.status));
            matches_query && matches_status
        })
        .collect()
}
