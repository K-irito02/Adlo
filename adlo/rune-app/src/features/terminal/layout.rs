//! Equal-mode split tree, normalized pane geometry and divider geometry.

use std::collections::BTreeMap;

/// Equal-mode split layout for one terminal tab. Every leaf is a pane session;
/// splitting replaces the focused leaf with a two-child branch.
#[derive(Clone, Debug, PartialEq)]
pub enum PaneNode {
    Leaf(String),
    Split {
        orientation: PaneOrientation,
        ratio: f32,
        first: Box<PaneNode>,
        second: Box<PaneNode>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneOrientation {
    Row,
    Column,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneLayoutMode {
    Equal,
    Free,
}

/// Normalized pane geometry inside a terminal host (0..1 on both axes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl PaneRect {
    pub const FULL: Self = Self {
        x: 0.0,
        y: 0.0,
        w: 1.0,
        h: 1.0,
    };

    pub fn split(&self, orientation: PaneOrientation, ratio: f32) -> (Self, Self) {
        match orientation {
            PaneOrientation::Row => (
                Self {
                    w: self.w * ratio,
                    ..*self
                },
                Self {
                    x: self.x + self.w * ratio,
                    w: self.w * (1.0 - ratio),
                    ..*self
                },
            ),
            PaneOrientation::Column => (
                Self {
                    h: self.h * ratio,
                    ..*self
                },
                Self {
                    y: self.y + self.h * ratio,
                    h: self.h * (1.0 - ratio),
                    ..*self
                },
            ),
        }
    }
}

fn auto_grid_cols(n: usize) -> usize {
    let safe = n.max(1) as f64;
    safe.sqrt().ceil().max(1.0) as usize
}

pub(crate) fn auto_rect_for_index(index: usize, n: usize) -> PaneRect {
    let cols = auto_grid_cols(n);
    let rows = n.max(1).div_ceil(cols);
    PaneRect {
        x: (index % cols) as f32 / cols as f32,
        y: (index / cols) as f32 / rows as f32,
        w: 1.0 / cols as f32,
        h: 1.0 / rows as f32,
    }
}

fn weighted_nodes(nodes: Vec<PaneNode>, orientation: PaneOrientation) -> Option<PaneNode> {
    if nodes.is_empty() {
        return None;
    }
    if nodes.len() == 1 {
        return nodes.into_iter().next();
    }
    let weight = 1.0 / nodes.len() as f32;
    let mut iter = nodes.into_iter().rev();
    let mut acc = iter.next()?;
    let mut rest = weight;
    for node in iter {
        let sum = weight + rest;
        acc = PaneNode::Split {
            orientation,
            ratio: weight / sum,
            first: Box::new(node),
            second: Box::new(acc),
        };
        rest = sum;
    }
    Some(acc)
}

pub(crate) fn auto_grid_tree(panes: &[String]) -> Option<PaneNode> {
    if panes.is_empty() {
        return None;
    }
    let cols = auto_grid_cols(panes.len());
    let rows = panes.len().div_ceil(cols);
    let mut row_nodes = Vec::new();
    for row in 0..rows {
        let start = row * cols;
        let end = (start + cols).min(panes.len());
        let leaves = panes[start..end]
            .iter()
            .cloned()
            .map(PaneNode::Leaf)
            .collect();
        row_nodes.push(weighted_nodes(leaves, PaneOrientation::Row)?);
    }
    weighted_nodes(row_nodes, PaneOrientation::Column)
}

impl PaneNode {
    pub fn leaf(id: impl Into<String>) -> Self {
        Self::Leaf(id.into())
    }

    pub fn split_leaf(self, target: &str, direction: &str, new_id: &str) -> (Self, bool) {
        match self {
            Self::Leaf(id) if id == target => {
                let horizontal = matches!(direction, "left" | "right");
                let new_first = matches!(direction, "left" | "up");
                let old_leaf = Self::Leaf(id);
                let new_leaf = Self::Leaf(new_id.to_string());
                let (first, second) = if new_first {
                    (new_leaf, old_leaf)
                } else {
                    (old_leaf, new_leaf)
                };
                (
                    Self::Split {
                        orientation: if horizontal {
                            PaneOrientation::Row
                        } else {
                            PaneOrientation::Column
                        },
                        ratio: 0.5,
                        first: Box::new(first),
                        second: Box::new(second),
                    },
                    true,
                )
            }
            Self::Leaf(_) => (self, false),
            Self::Split {
                orientation,
                ratio,
                first,
                second,
            } => {
                let (new_first, done_first) =
                    (*first).clone().split_leaf(target, direction, new_id);
                if done_first {
                    return (
                        Self::Split {
                            orientation,
                            ratio,
                            first: Box::new(new_first),
                            second,
                        },
                        true,
                    );
                }
                let (new_second, done_second) =
                    (*second).clone().split_leaf(target, direction, new_id);
                (
                    Self::Split {
                        orientation,
                        ratio,
                        first,
                        second: Box::new(new_second),
                    },
                    done_second,
                )
            }
        }
    }

    pub fn remove_leaf(self, target: &str) -> Option<Self> {
        match self {
            Self::Leaf(id) => (id != target).then_some(Self::Leaf(id)),
            Self::Split {
                orientation,
                ratio,
                first,
                second,
            } => {
                let new_first = (*first).remove_leaf(target);
                let new_second = (*second).remove_leaf(target);
                match (new_first, new_second) {
                    (Some(first), Some(second)) => Some(Self::Split {
                        orientation,
                        ratio,
                        first: Box::new(first),
                        second: Box::new(second),
                    }),
                    (Some(node), None) | (None, Some(node)) => Some(node),
                    (None, None) => None,
                }
            }
        }
    }

    pub fn rename_leaf(&mut self, old_id: &str, new_id: &str) {
        match self {
            Self::Leaf(id) => {
                if id == old_id {
                    *id = new_id.to_string();
                }
            }
            Self::Split { first, second, .. } => {
                first.rename_leaf(old_id, new_id);
                second.rename_leaf(old_id, new_id);
            }
        }
    }

    pub fn remap_leaves(&mut self, mapping: &BTreeMap<String, String>) {
        match self {
            Self::Leaf(id) => {
                if let Some(new_id) = mapping.get(id) {
                    *id = new_id.clone();
                }
            }
            Self::Split { first, second, .. } => {
                first.remap_leaves(mapping);
                second.remap_leaves(mapping);
            }
        }
    }

    pub fn contains(&self, target: &str) -> bool {
        match self {
            Self::Leaf(id) => id == target,
            Self::Split { first, second, .. } => first.contains(target) || second.contains(target),
        }
    }

    /// Swap the identities of two leaves in place, keeping the split tree and
    /// every ratio untouched. Used by the custom layout card.
    pub fn swap_leaves(&mut self, a: &str, b: &str) {
        if a == b {
            return;
        }
        match self {
            Self::Leaf(id) => {
                if id == a {
                    *id = b.to_string();
                } else if id == b {
                    *id = a.to_string();
                }
            }
            Self::Split { first, second, .. } => {
                first.swap_leaves(a, b);
                second.swap_leaves(a, b);
            }
        }
    }

    pub fn equalize(&mut self) {
        match self {
            Self::Leaf(_) => {}
            Self::Split {
                ratio,
                first,
                second,
                ..
            } => {
                *ratio = 0.5;
                first.equalize();
                second.equalize();
            }
        }
    }

    pub fn rects(&self, rect: PaneRect, out: &mut Vec<(String, PaneRect)>) {
        match self {
            Self::Leaf(id) => out.push((id.clone(), rect)),
            Self::Split {
                orientation,
                ratio,
                first,
                second,
            } => {
                let ratio = ratio.clamp(0.1, 0.9);
                let (a, b) = rect.split(*orientation, ratio);
                first.rects(a, out);
                second.rects(b, out);
            }
        }
    }

    /// Collect every split divider geometry in normalized host coordinates.
    pub fn dividers(&self, rect: PaneRect, path: String, out: &mut Vec<PaneDivider>) {
        if let Self::Split {
            orientation,
            ratio,
            first,
            second,
        } = self
        {
            let ratio = ratio.clamp(0.1, 0.9);
            out.push(PaneDivider {
                path: path.clone(),
                orientation: *orientation,
                ratio,
                rect,
            });
            let (a, b) = rect.split(*orientation, ratio);
            first.dividers(a, format!("{path}0"), out);
            second.dividers(b, format!("{path}1"), out);
        }
    }

    pub fn ratio_at(&self, path: &str) -> Option<f32> {
        let mut node = self;
        for ch in path.chars() {
            match node {
                Self::Leaf(_) => return None,
                Self::Split { first, second, .. } => match ch {
                    '0' => node = first,
                    '1' => node = second,
                    _ => return None,
                },
            }
        }
        match node {
            Self::Split { ratio, .. } => Some(*ratio),
            Self::Leaf(_) => None,
        }
    }

    /// Update one split ratio, clamping both children to the minimum useful
    /// pane size and the legacy 14%/12% split limits.
    pub fn set_ratio_clamped(
        &mut self,
        path: &str,
        desired: f32,
        host: (f32, f32),
        min_px: (f32, f32),
    ) -> bool {
        self.set_ratio_clamped_at(path, desired, host, min_px, PaneRect::FULL)
    }

    fn set_ratio_clamped_at(
        &mut self,
        path: &str,
        desired: f32,
        host: (f32, f32),
        min_px: (f32, f32),
        rect: PaneRect,
    ) -> bool {
        let Self::Split {
            orientation,
            ratio,
            first,
            second,
        } = self
        else {
            return false;
        };
        if path.is_empty() {
            let (region_px, min_px, floor) = match orientation {
                PaneOrientation::Row => (rect.w * host.0, min_px.0, 0.14),
                PaneOrientation::Column => (rect.h * host.1, min_px.1, 0.12),
            };
            if region_px <= 0.0 {
                return false;
            }
            let min_ratio = (min_px / region_px).max(floor).min(0.45);
            let low = min_ratio;
            let high = 1.0 - min_ratio;
            if low >= high {
                return false;
            }
            *ratio = desired.clamp(low, high);
            return true;
        }
        let Some(head) = path.chars().next() else {
            return false;
        };
        let rest = &path[head.len_utf8()..];
        let current = *ratio;
        let (a, b) = rect.split(*orientation, current.clamp(0.1, 0.9));
        match head {
            '0' => first.set_ratio_clamped_at(rest, desired, host, min_px, a),
            '1' => second.set_ratio_clamped_at(rest, desired, host, min_px, b),
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaneDivider {
    pub path: String,
    pub orientation: PaneOrientation,
    pub ratio: f32,
    pub rect: PaneRect,
}
