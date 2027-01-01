//! Pure drag/drop resolver for the browser navigator (tabs, bookmarks, folders).

pub const BROWSER_NAV_DRAG_THRESHOLD: f32 = 4.0;

#[derive(Clone, Debug, PartialEq)]
pub struct BrowserNavDrag {
    pub kind: String,
    pub id: String,
    pub start: [f32; 2],
    pub pointer: [f32; 2],
    pub active: bool,
}

impl BrowserNavDrag {
    pub fn new(kind: impl Into<String>, id: impl Into<String>, x: f32, y: f32) -> Self {
        Self {
            kind: kind.into(),
            id: id.into(),
            start: [x, y],
            pointer: [x, y],
            active: false,
        }
    }

    pub fn update_pointer(&mut self, x: f32, y: f32) {
        self.pointer = [x, y];
        if !self.active {
            let dx = x - self.start[0];
            let dy = y - self.start[1];
            if dx * dx + dy * dy >= BROWSER_NAV_DRAG_THRESHOLD * BROWSER_NAV_DRAG_THRESHOLD {
                self.active = true;
            }
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BrowserNavDropTarget {
    pub kind: String,
    pub id: String,
    pub rect: [f32; 4],
}

impl BrowserNavDropTarget {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let [left, top, width, height] = self.rect;
        x >= left && x <= left + width && y >= top && y <= top + height
    }
}

/// A validated drop outcome: `(kind, id, target_id, zone)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserNavDrop {
    pub kind: String,
    pub id: String,
    pub target_id: String,
    pub zone: String,
}

fn drop_zone(rect: [f32; 4], y: f32, allow_middle: bool) -> &'static str {
    let top = rect[1];
    let height = rect[3].max(1.0);
    let ratio = ((y - top) / height).clamp(0.0, 1.0);
    if allow_middle && (0.25..=0.75).contains(&ratio) {
        "middle"
    } else if ratio < 0.5 {
        "before"
    } else {
        "after"
    }
}

/// Resolve the drop target under `(x, y)` for the active drag. Invalid drops
/// (self, a bookmark onto a bookmark middle, a folder onto a bookmark, mixed
/// kinds) return `None` so the caller simply clears the drag.
pub fn resolve_browser_nav_drop(
    drag: &BrowserNavDrag,
    targets: &[BrowserNavDropTarget],
    x: f32,
    y: f32,
) -> Option<BrowserNavDrop> {
    if !drag.is_active() {
        return None;
    }
    let target = targets.iter().rev().find(|target| target.contains(x, y))?;
    if target.id == drag.id && target.kind == drag.kind {
        return None;
    }
    match (drag.kind.as_str(), target.kind.as_str()) {
        ("tab", "tab") => {
            let zone = if y < target.rect[1] + target.rect[3] / 2.0 {
                "before"
            } else {
                "after"
            };
            Some(BrowserNavDrop {
                kind: "tab".to_string(),
                id: drag.id.clone(),
                target_id: target.id.clone(),
                zone: zone.to_string(),
            })
        }
        ("bookmark", "bookmark") => {
            let zone = drop_zone(target.rect, y, false);
            Some(BrowserNavDrop {
                kind: "bookmark".to_string(),
                id: drag.id.clone(),
                target_id: target.id.clone(),
                zone: zone.to_string(),
            })
        }
        ("bookmark", "folder") => {
            let zone = drop_zone(target.rect, y, true);
            Some(BrowserNavDrop {
                kind: "bookmark".to_string(),
                id: drag.id.clone(),
                target_id: target.id.clone(),
                zone: zone.to_string(),
            })
        }
        ("folder", "folder") => {
            let zone = drop_zone(target.rect, y, true);
            Some(BrowserNavDrop {
                kind: "folder".to_string(),
                id: drag.id.clone(),
                target_id: target.id.clone(),
                zone: zone.to_string(),
            })
        }
        _ => None,
    }
}

/// Compute the reordered id list for a tab drop.
pub fn reorder_tab_ids(
    ids: &[String],
    dragged: &str,
    target: &str,
    zone: &str,
) -> Option<Vec<String>> {
    if dragged == target
        || !ids.iter().any(|id| id == dragged)
        || !ids.iter().any(|id| id == target)
    {
        return None;
    }
    let mut remaining: Vec<String> = ids
        .iter()
        .filter(|id| id.as_str() != dragged)
        .cloned()
        .collect();
    let target_index = remaining.iter().position(|id| id == target)?;
    let insert_at = if zone == "before" {
        target_index
    } else {
        target_index + 1
    };
    remaining.insert(insert_at, dragged.to_string());
    Some(remaining)
}
