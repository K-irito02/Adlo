//! Pure plugin tree drag/drop resolver ported from the legacy model.

use crate::features::plugins::model::{
    PluginCategoryMove, PluginCategoryMoveState, category_node_key, index_after_removing,
    is_known_plugin_category, plugin_category_parent_of, plugin_node_key, plugin_parent_of,
    sibling_keys_for, validate_plugin_category_move,
};

pub const PLUGIN_DRAG_THRESHOLD: f32 = 4.0;
pub const PLUGIN_ROW_INSERT_BAND: f32 = 0.25;
const BLANK_INSERT_WIDTH: f32 = 80.0;
const INDICATOR_LINE_HEIGHT: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PluginDragKind {
    Category,
    Plugin,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PluginDragPayload {
    pub kind: PluginDragKind,
    pub id: String,
}

impl PluginDragPayload {
    pub fn category(id: impl Into<String>) -> Self {
        Self {
            kind: PluginDragKind::Category,
            id: id.into(),
        }
    }

    pub fn plugin(id: impl Into<String>) -> Self {
        Self {
            kind: PluginDragKind::Plugin,
            id: id.into(),
        }
    }

    pub fn node_key(&self) -> String {
        match self.kind {
            PluginDragKind::Category => category_node_key(&self.id),
            PluginDragKind::Plugin => plugin_node_key(&self.id),
        }
    }
}

pub fn parse_plugin_dnd_target(raw: Option<&str>) -> Option<PluginDragPayload> {
    let raw = raw?;
    let (kind, id) = raw.split_once(':')?;
    if id.is_empty() {
        return None;
    }
    match kind {
        "category" => Some(PluginDragPayload::category(id)),
        "plugin" => Some(PluginDragPayload::plugin(id)),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginDropZone {
    Before,
    Middle,
    After,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PluginDropRect {
    pub top: f32,
    pub left: f32,
    pub width: f32,
    pub height: f32,
}

impl PluginDropRect {
    pub fn from_window(rect: [f32; 4]) -> Self {
        Self {
            left: rect[0],
            top: rect[1],
            width: rect[2],
            height: rect[3],
        }
    }

    pub fn right(&self) -> f32 {
        self.left + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.top + self.height
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.left && x <= self.right() && y >= self.top && y <= self.bottom()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PluginDropGeometry {
    pub rect: Option<PluginDropRect>,
    pub pointer: Option<[f32; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginDndIndicatorKind {
    Insert,
    Into,
    Invalid,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PluginTreeDndIndicator {
    pub kind: PluginDndIndicatorKind,
    pub top: f32,
    pub left: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginDropComputation {
    pub target_move: Option<PluginCategoryMove>,
    pub indicator: PluginTreeDndIndicator,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginGapRow {
    pub anchor: PluginDragPayload,
    pub rect: PluginDropRect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginGapTarget {
    pub anchor: PluginDragPayload,
    pub rect: PluginDropRect,
    pub zone: PluginDropZone,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PluginDragSession {
    pub payload: PluginDragPayload,
    pub start: [f32; 2],
    pub pointer: [f32; 2],
    pub active: bool,
    pub indicator: Option<PluginTreeDndIndicator>,
    pub target_move: Option<PluginCategoryMove>,
}

impl PluginDragSession {
    pub fn new(payload: PluginDragPayload, x: f32, y: f32) -> Self {
        Self {
            payload,
            start: [x, y],
            pointer: [x, y],
            active: false,
            indicator: None,
            target_move: None,
        }
    }

    pub fn update_pointer(&mut self, x: f32, y: f32) -> bool {
        self.pointer = [x, y];
        if !self.active {
            let dx = x - self.start[0];
            let dy = y - self.start[1];
            if dx * dx + dy * dy >= PLUGIN_DRAG_THRESHOLD * PLUGIN_DRAG_THRESHOLD {
                self.active = true;
            }
        }
        self.active
    }

    pub fn set_computation(&mut self, computation: Option<PluginDropComputation>) {
        match computation {
            Some(computation) => {
                self.indicator = Some(computation.indicator);
                self.target_move = computation.target_move;
            }
            None => {
                self.indicator = None;
                self.target_move = None;
            }
        }
    }

    pub fn clear_computation(&mut self) {
        self.indicator = None;
        self.target_move = None;
    }
}

pub fn row_zone(client_y: f32, rect: PluginDropRect) -> PluginDropZone {
    let y = client_y - rect.top;
    if y <= rect.height * PLUGIN_ROW_INSERT_BAND {
        PluginDropZone::Before
    } else if y >= rect.height * (1.0 - PLUGIN_ROW_INSERT_BAND) {
        PluginDropZone::After
    } else {
        PluginDropZone::Middle
    }
}

pub fn resolve_plugin_gap_target(client_y: f32, rows: &[PluginGapRow]) -> Option<PluginGapTarget> {
    if rows
        .iter()
        .any(|row| client_y >= row.rect.top && client_y <= row.rect.bottom())
    {
        return None;
    }
    let mut best: Option<(&PluginGapRow, f32)> = None;
    for row in rows {
        let distance = if client_y < row.rect.top {
            row.rect.top - client_y
        } else {
            client_y - row.rect.bottom()
        };
        if best.is_none_or(|(_, closest)| distance < closest) {
            best = Some((row, distance));
        }
    }
    let (row, distance) = best?;
    if distance > row.rect.height {
        return None;
    }
    let midpoint = row.rect.top + row.rect.height / 2.0;
    Some(PluginGapTarget {
        anchor: row.anchor.clone(),
        rect: row.rect,
        zone: if client_y > midpoint {
            PluginDropZone::After
        } else {
            PluginDropZone::Before
        },
    })
}

fn indicator_on_rect(kind: PluginDndIndicatorKind, rect: PluginDropRect) -> PluginTreeDndIndicator {
    PluginTreeDndIndicator {
        kind,
        top: rect.top,
        left: rect.left,
        width: rect.width,
        height: rect.height,
    }
}

fn invalid_on_rect(rect: PluginDropRect) -> PluginDropComputation {
    PluginDropComputation {
        target_move: None,
        indicator: indicator_on_rect(PluginDndIndicatorKind::Invalid, rect),
    }
}

fn insert_line_on_rect(rect: PluginDropRect, after: bool) -> PluginTreeDndIndicator {
    PluginTreeDndIndicator {
        kind: PluginDndIndicatorKind::Insert,
        top: if after { rect.bottom() } else { rect.top },
        left: rect.left,
        width: rect.width,
        height: INDICATOR_LINE_HEIGHT,
    }
}

fn anchor_exists(state: &PluginCategoryMoveState, anchor: &PluginDragPayload) -> bool {
    match anchor.kind {
        PluginDragKind::Category => is_known_plugin_category(state, &anchor.id),
        PluginDragKind::Plugin => state.plugin_ids.iter().any(|id| id == &anchor.id),
    }
}

fn validated_drop(
    state: &PluginCategoryMoveState,
    movement: PluginCategoryMove,
    rect: PluginDropRect,
    after: bool,
) -> PluginDropComputation {
    if validate_plugin_category_move(state, &movement).is_some() {
        invalid_on_rect(rect)
    } else {
        PluginDropComputation {
            target_move: Some(movement),
            indicator: insert_line_on_rect(rect, after),
        }
    }
}

fn resolve_blank_drop(
    state: &PluginCategoryMoveState,
    payload: &PluginDragPayload,
    geometry: &PluginDropGeometry,
) -> Option<PluginDropComputation> {
    if payload.kind != PluginDragKind::Category {
        return None;
    }
    let pointer = geometry.pointer?;
    let index = state
        .plugin_categories
        .iter()
        .filter(|category| category.parent.is_none())
        .count();
    let movement = PluginCategoryMove::CategoryNewRoot {
        id: payload.id.clone(),
        index,
    };
    if validate_plugin_category_move(state, &movement).is_some() {
        return None;
    }
    Some(PluginDropComputation {
        target_move: Some(movement),
        indicator: PluginTreeDndIndicator {
            kind: PluginDndIndicatorKind::Insert,
            top: pointer[1],
            left: pointer[0],
            width: BLANK_INSERT_WIDTH,
            height: INDICATOR_LINE_HEIGHT,
        },
    })
}

fn resolve_into_drop(
    state: &PluginCategoryMoveState,
    payload: &PluginDragPayload,
    anchor: &PluginDragPayload,
    rect: PluginDropRect,
) -> PluginDropComputation {
    if anchor.kind != PluginDragKind::Category {
        return invalid_on_rect(rect);
    }
    let movement = match payload.kind {
        PluginDragKind::Plugin => PluginCategoryMove::PluginInto {
            id: payload.id.clone(),
            category_id: anchor.id.clone(),
        },
        PluginDragKind::Category => PluginCategoryMove::CategoryInto {
            id: payload.id.clone(),
            category_id: anchor.id.clone(),
        },
    };
    if validate_plugin_category_move(state, &movement).is_some() {
        return invalid_on_rect(rect);
    }
    PluginDropComputation {
        target_move: Some(movement),
        indicator: indicator_on_rect(PluginDndIndicatorKind::Into, rect),
    }
}

fn resolve_top_level_insert(
    state: &PluginCategoryMoveState,
    payload: &PluginDragPayload,
    anchor: &PluginDragPayload,
    after: bool,
    rect: PluginDropRect,
) -> PluginDropComputation {
    if payload.kind == PluginDragKind::Plugin {
        let sequence = sibling_keys_for(state, &anchor.id);
        let index = index_after_removing(
            &sequence,
            &plugin_node_key(&payload.id),
            if after { sequence.len() } else { 0 },
        );
        return validated_drop(
            state,
            PluginCategoryMove::PluginInsert {
                id: payload.id.clone(),
                category_id: anchor.id.clone(),
                index,
            },
            rect,
            after,
        );
    }
    let sibling_keys: Vec<String> = state
        .plugin_categories
        .iter()
        .filter(|category| category.parent.is_none())
        .map(|category| category_node_key(&category.id))
        .collect();
    let anchor_key = category_node_key(&anchor.id);
    let anchor_index = sibling_keys
        .iter()
        .position(|key| key == &anchor_key)
        .map(|index| index as isize)
        .unwrap_or(-1);
    let base_index =
        (if anchor_index < 0 { 0 } else { anchor_index } + if after { 1 } else { 0 }) as usize;
    let index = index_after_removing(&sibling_keys, &category_node_key(&payload.id), base_index);
    validated_drop(
        state,
        PluginCategoryMove::CategoryInsert {
            id: payload.id.clone(),
            parent: None,
            index,
        },
        rect,
        after,
    )
}

fn resolve_nested_insert(
    state: &PluginCategoryMoveState,
    payload: &PluginDragPayload,
    anchor: &PluginDragPayload,
    parent_category_id: &str,
    after: bool,
    rect: PluginDropRect,
) -> PluginDropComputation {
    let anchor_key = match anchor.kind {
        PluginDragKind::Category => category_node_key(&anchor.id),
        PluginDragKind::Plugin => plugin_node_key(&anchor.id),
    };
    let moving_key = match payload.kind {
        PluginDragKind::Category => category_node_key(&payload.id),
        PluginDragKind::Plugin => plugin_node_key(&payload.id),
    };
    let sequence = sibling_keys_for(state, parent_category_id);
    let anchor_index = sequence.iter().position(|key| key == &anchor_key);
    let base_index = match anchor_index {
        Some(index) => index + if after { 1 } else { 0 },
        None => sequence.len(),
    };
    let index = index_after_removing(&sequence, &moving_key, base_index);
    let movement = match payload.kind {
        PluginDragKind::Category => PluginCategoryMove::CategoryInsert {
            id: payload.id.clone(),
            parent: Some(parent_category_id.to_string()),
            index,
        },
        PluginDragKind::Plugin => PluginCategoryMove::PluginInsert {
            id: payload.id.clone(),
            category_id: parent_category_id.to_string(),
            index,
        },
    };
    validated_drop(state, movement, rect, after)
}

fn resolve_insert_drop(
    state: &PluginCategoryMoveState,
    payload: &PluginDragPayload,
    anchor: &PluginDragPayload,
    after: bool,
    rect: PluginDropRect,
) -> PluginDropComputation {
    if payload.kind == PluginDragKind::Category
        && anchor.kind == PluginDragKind::Category
        && payload.id == anchor.id
    {
        return invalid_on_rect(rect);
    }
    let parent_category_id = match anchor.kind {
        PluginDragKind::Category => plugin_category_parent_of(state, &anchor.id),
        PluginDragKind::Plugin => Some(plugin_parent_of(state, &anchor.id)),
    };
    match parent_category_id {
        None => resolve_top_level_insert(state, payload, anchor, after, rect),
        Some(parent) => resolve_nested_insert(state, payload, anchor, &parent, after, rect),
    }
}

pub fn resolve_plugin_drop(
    state: &PluginCategoryMoveState,
    payload: &PluginDragPayload,
    anchor: Option<&PluginDragPayload>,
    zone: Option<PluginDropZone>,
    geometry: &PluginDropGeometry,
) -> Option<PluginDropComputation> {
    let Some(anchor) = anchor else {
        return resolve_blank_drop(state, payload, geometry);
    };
    let rect = geometry.rect?;
    if !anchor_exists(state, anchor) || zone.is_none() {
        return Some(invalid_on_rect(rect));
    }
    let zone = zone.expect("checked above");
    if zone == PluginDropZone::Middle {
        return Some(resolve_into_drop(state, payload, anchor, rect));
    }
    Some(resolve_insert_drop(
        state,
        payload,
        anchor,
        zone == PluginDropZone::After,
        rect,
    ))
}

pub fn compute_plugin_drop_at_pointer(
    state: &PluginCategoryMoveState,
    payload: &PluginDragPayload,
    rows: &[PluginGapRow],
    tree_rect: Option<PluginDropRect>,
    pointer: [f32; 2],
) -> Option<PluginDropComputation> {
    if let Some(tree_rect) = tree_rect
        && !tree_rect.contains(pointer[0], pointer[1])
    {
        return None;
    }
    if let Some(row) = rows
        .iter()
        .find(|row| row.rect.contains(pointer[0], pointer[1]))
    {
        let geometry = PluginDropGeometry {
            rect: Some(row.rect),
            pointer: Some(pointer),
        };
        if let Some(computed) = resolve_plugin_drop(
            state,
            payload,
            Some(&row.anchor),
            Some(row_zone(pointer[1], row.rect)),
            &geometry,
        ) {
            return Some(computed);
        }
    }
    if let Some(gap) = resolve_plugin_gap_target(pointer[1], rows) {
        let geometry = PluginDropGeometry {
            rect: Some(gap.rect),
            pointer: Some(pointer),
        };
        if let Some(computed) =
            resolve_plugin_drop(state, payload, Some(&gap.anchor), Some(gap.zone), &geometry)
        {
            return Some(computed);
        }
    }
    resolve_plugin_drop(
        state,
        payload,
        None,
        None,
        &PluginDropGeometry {
            rect: None,
            pointer: Some(pointer),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::plugins::model::{DEFAULT_PLUGIN_CATEGORY, PluginCategory};
    use std::collections::BTreeMap;

    fn state() -> PluginCategoryMoveState {
        PluginCategoryMoveState {
            plugin_categories: vec![
                PluginCategory {
                    id: "work".into(),
                    name: "Work".into(),
                    parent: None,
                },
                PluginCategory {
                    id: "sub".into(),
                    name: "Sub".into(),
                    parent: Some("work".into()),
                },
            ],
            plugin_category_by_plugin: BTreeMap::from([("p1".into(), "work".into())]),
            plugin_category_order: BTreeMap::new(),
            plugin_ids: vec!["p1".into(), "p2".into()],
        }
    }

    fn rect(top: f32, left: f32) -> PluginDropRect {
        PluginDropRect {
            top,
            left,
            width: 160.0,
            height: 32.0,
        }
    }

    #[test]
    fn parse_and_zone_thresholds_use_25_percent_bands() {
        assert_eq!(
            parse_plugin_dnd_target(Some("category:work")),
            Some(PluginDragPayload::category("work"))
        );
        assert_eq!(parse_plugin_dnd_target(Some("junk")), None);
        let r = rect(100.0, 0.0);
        assert_eq!(row_zone(108.0, r), PluginDropZone::Before);
        assert_eq!(row_zone(109.0, r), PluginDropZone::Middle);
        assert_eq!(row_zone(116.0, r), PluginDropZone::Middle);
        assert_eq!(row_zone(123.0, r), PluginDropZone::Middle);
        assert_eq!(row_zone(124.0, r), PluginDropZone::After);
        assert_eq!(row_zone(126.0, r), PluginDropZone::After);
    }

    #[test]
    fn resolves_before_middle_after_nested_and_invalid() {
        let state = state();
        let payload = PluginDragPayload::plugin("p2");
        let work = PluginDragPayload::category("work");
        let sub = PluginDragPayload::category("sub");
        let r = rect(100.0, 0.0);

        let before = resolve_plugin_drop(
            &state,
            &payload,
            Some(&work),
            Some(PluginDropZone::Before),
            &PluginDropGeometry {
                rect: Some(r),
                pointer: Some([10.0, 104.0]),
            },
        )
        .unwrap();
        assert_eq!(
            before.target_move,
            Some(PluginCategoryMove::PluginInsert {
                id: "p2".into(),
                category_id: "work".into(),
                index: 0
            })
        );
        assert_eq!(before.indicator.kind, PluginDndIndicatorKind::Insert);
        assert_eq!(before.indicator.top, 100.0);

        let after = resolve_plugin_drop(
            &state,
            &payload,
            Some(&work),
            Some(PluginDropZone::After),
            &PluginDropGeometry {
                rect: Some(r),
                pointer: Some([10.0, 130.0]),
            },
        )
        .unwrap();
        assert_eq!(after.indicator.top, 132.0);

        let middle = resolve_plugin_drop(
            &state,
            &payload,
            Some(&sub),
            Some(PluginDropZone::Middle),
            &PluginDropGeometry {
                rect: Some(r),
                pointer: Some([10.0, 116.0]),
            },
        )
        .unwrap();
        assert_eq!(
            middle.target_move,
            Some(PluginCategoryMove::PluginInto {
                id: "p2".into(),
                category_id: "sub".into()
            })
        );
        assert_eq!(middle.indicator.kind, PluginDndIndicatorKind::Into);

        let nested = resolve_plugin_drop(
            &state,
            &payload,
            Some(&PluginDragPayload::plugin("p1")),
            Some(PluginDropZone::Before),
            &PluginDropGeometry {
                rect: Some(r),
                pointer: Some([10.0, 104.0]),
            },
        )
        .unwrap();
        assert_eq!(
            nested.target_move,
            Some(PluginCategoryMove::PluginInsert {
                id: "p2".into(),
                category_id: "work".into(),
                index: 1
            })
        );

        // Category dropped before itself is invalid; parent dropped into descendant is invalid.
        let invalid_self = resolve_plugin_drop(
            &state,
            &work,
            Some(&work),
            Some(PluginDropZone::Before),
            &PluginDropGeometry {
                rect: Some(r),
                pointer: Some([0.0, 104.0]),
            },
        )
        .unwrap();
        assert_eq!(invalid_self.target_move, None);
        assert_eq!(invalid_self.indicator.kind, PluginDndIndicatorKind::Invalid);

        let invalid_descendant = resolve_plugin_drop(
            &state,
            &work,
            Some(&sub),
            Some(PluginDropZone::Middle),
            &PluginDropGeometry {
                rect: Some(r),
                pointer: Some([0.0, 116.0]),
            },
        )
        .unwrap();
        assert_eq!(
            invalid_descendant.indicator.kind,
            PluginDndIndicatorKind::Invalid
        );
    }

    #[test]
    fn blank_drop_moves_category_to_top_level_and_ignores_plugins() {
        let state = state();
        let work = PluginDragPayload::category("work");
        let blank = resolve_plugin_drop(
            &state,
            &work,
            None,
            None,
            &PluginDropGeometry {
                rect: None,
                pointer: Some([25.0, 250.0]),
            },
        )
        .unwrap();
        assert!(matches!(
            blank.target_move,
            Some(PluginCategoryMove::CategoryNewRoot { ref id, .. }) if id == "work"
        ));
        assert_eq!(blank.indicator.left, 25.0);
        assert!(
            resolve_plugin_drop(
                &state,
                &PluginDragPayload::plugin("p2"),
                None,
                None,
                &PluginDropGeometry {
                    rect: None,
                    pointer: Some([25.0, 250.0]),
                }
            )
            .is_none()
        );
    }

    #[test]
    fn gap_target_finds_nearest_row_and_pointer_outside_tree_is_ignored() {
        let rows = vec![
            PluginGapRow {
                anchor: PluginDragPayload::category(DEFAULT_PLUGIN_CATEGORY),
                rect: rect(0.0, 0.0),
            },
            PluginGapRow {
                anchor: PluginDragPayload::category("work"),
                rect: rect(40.0, 0.0),
            },
        ];
        let gap = resolve_plugin_gap_target(34.0, &rows).unwrap();
        assert_eq!(gap.anchor.id, DEFAULT_PLUGIN_CATEGORY);
        assert_eq!(gap.zone, PluginDropZone::After);
        assert!(resolve_plugin_gap_target(16.0, &rows).is_none());
        assert!(resolve_plugin_gap_target(300.0, &rows).is_none());

        let state = state();
        let computed = compute_plugin_drop_at_pointer(
            &state,
            &PluginDragPayload::category("work"),
            &rows,
            Some(PluginDropRect {
                top: 0.0,
                left: 0.0,
                width: 200.0,
                height: 300.0,
            }),
            [500.0, 500.0],
        );
        assert!(computed.is_none());
    }
}
