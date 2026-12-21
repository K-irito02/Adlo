use std::ptr;

use crate::bindings;
use crate::error::{Error, Result, check};
use crate::terminal::Terminal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchStatus {
    Running,
    FeedRequired,
    Complete,
}

impl SearchStatus {
    fn from_raw(value: bindings::SearchStatus::Type) -> Self {
        match value {
            bindings::SearchStatus::RUNNING => Self::Running,
            bindings::SearchStatus::FEED_REQUIRED => Self::FeedRequired,
            _ => Self::Complete,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchCell {
    pub x: u16,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchRange {
    pub start: MatchCell,
    pub end: MatchCell,
}

pub struct Search<'a> {
    handle: bindings::Search,
    terminal: &'a mut Terminal,
}

impl<'a> Search<'a> {
    pub fn new(terminal: &'a mut Terminal) -> Result<Self> {
        let mut handle = ptr::null_mut();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_search_new(ptr::null(), &mut handle, terminal.raw()) })?;
        if handle.is_null() {
            return Err(Error::InvalidArgument("search handle is null"));
        }
        Ok(Self { handle, terminal })
    }

    pub fn set_needle(&mut self, needle: &str) -> Result<()> {
        let raw = bindings::String { ptr: needle.as_ptr(), len: needle.len() };
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_search_set(
                self.handle,
                bindings::SearchOption::GHOSTTY_SEARCH_OPT_NEEDLE,
                (&raw as *const bindings::String).cast(),
            )
        })
    }

    pub fn set_select_scroll(&mut self, if_needed: bool) -> Result<()> {
        let policy = if if_needed {
            bindings::SearchScroll::IF_NEEDED
        } else {
            bindings::SearchScroll::NONE
        };
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe {
            bindings::ghostty_search_set(
                self.handle,
                bindings::SearchOption::GHOSTTY_SEARCH_OPT_SELECT_SCROLL,
                (&policy as *const bindings::SearchScroll::Type).cast(),
            )
        })
    }

    pub fn run(&mut self) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_search_run(self.handle) })
    }

    pub fn feed(&mut self) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_search_feed(self.handle) })
    }

    pub fn tick(&mut self) -> Result<SearchStatus> {
        let mut status: bindings::SearchStatus::Type = 0;
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_search_tick(self.handle, &mut status) })?;
        Ok(SearchStatus::from_raw(status))
    }

    pub fn select_next(&mut self) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_search_select_next(self.handle) })
    }

    pub fn select_prev(&mut self) -> Result<()> {
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        check(unsafe { bindings::ghostty_search_select_prev(self.handle) })
    }

    pub fn total_matches(&self) -> Result<usize> {
        let mut total = 0usize;
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        let code = unsafe {
            bindings::ghostty_search_get(
                self.handle,
                bindings::SearchData::TOTAL_MATCHES,
                (&mut total as *mut usize).cast(),
            )
        };
        if code == bindings::Result::NO_VALUE {
            return Ok(0);
        }
        check(code)?;
        Ok(total)
    }

    pub fn selected_index(&self) -> Result<Option<usize>> {
        let mut index = 0usize;
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        let code = unsafe {
            bindings::ghostty_search_get(
                self.handle,
                bindings::SearchData::SELECTED_INDEX,
                (&mut index as *mut usize).cast(),
            )
        };
        if code == bindings::Result::NO_VALUE {
            return Ok(None);
        }
        check(code)?;
        Ok(Some(index))
    }

    pub fn selected_match(&self) -> Result<Option<MatchRange>> {
        let mut selection = bindings::Selection::default();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        let code = unsafe {
            bindings::ghostty_search_get(
                self.handle,
                bindings::SearchData::SELECTED_MATCH,
                (&mut selection as *mut bindings::Selection).cast(),
            )
        };
        if code == bindings::Result::NO_VALUE {
            return Ok(None);
        }
        check(code)?;
        let start = to_viewport(self.terminal, &selection.start)?;
        let end = to_viewport(self.terminal, &selection.end)?;
        match (start, end) {
            (Some(start), Some(end)) => Ok(Some(MatchRange { start, end })),
            _ => Ok(None),
        }
    }

    /// 当前视口可见范围内的所有匹配（含分页带来的视口外条目由调用方过滤）。
    pub fn viewport_matches(&self) -> Result<Vec<MatchRange>> {
        self.matches_for(bindings::SearchData::VIEWPORT_MATCHES)
    }

    /// 活动屏幕（含回滚）上的全部匹配，最新到最旧排序。
    pub fn matches(&self) -> Result<Vec<MatchRange>> {
        self.matches_for(bindings::SearchData::MATCHES)
    }

    fn matches_for(&self, data: bindings::SearchData::Type) -> Result<Vec<MatchRange>> {
        let mut query = bindings::SelectionBuffer::default();
        // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
        let code = unsafe {
            bindings::ghostty_search_get(
                self.handle,
                data,
                (&mut query as *mut bindings::SelectionBuffer).cast(),
            )
        };
        if code == bindings::Result::NO_VALUE || code == bindings::Result::SUCCESS {
            return Ok(Vec::new());
        }
        if code != bindings::Result::OUT_OF_SPACE {
            check(code)?;
            return Ok(Vec::new());
        }
        let capacity = query.len;
        if capacity == 0 {
            return Ok(Vec::new());
        }
        let mut raw = vec![bindings::Selection::default(); capacity];
        let mut buffer = bindings::SelectionBuffer { ptr: raw.as_mut_ptr(), cap: capacity, len: 0 };
        // SAFETY: buffer points to `capacity` writable Selection entries for the duration of the call.
        check(unsafe {
            bindings::ghostty_search_get(
                self.handle,
                data,
                (&mut buffer as *mut bindings::SelectionBuffer).cast(),
            )
        })?;
        let written = buffer.len.min(capacity);
        raw.truncate(written);
        let rows = self.terminal.rows()? as i32;
        let mut ranges = Vec::with_capacity(raw.len());
        for selection in &raw {
            let Some(start) = to_viewport(self.terminal, &selection.start)? else {
                continue;
            };
            let Some(end) = to_viewport(self.terminal, &selection.end)? else {
                continue;
            };
            if data == bindings::SearchData::VIEWPORT_MATCHES {
                let start_visible = start.y >= 0 && start.y < rows;
                let end_visible = end.y >= 0 && end.y < rows;
                if !start_visible || !end_visible {
                    continue;
                }
            }
            ranges.push(MatchRange { start, end });
        }
        Ok(ranges)
    }
}

impl Drop for Search<'_> {
    fn drop(&mut self) {
        // SAFETY: search handle owned by self; terminal is still alive while
        // this destructor runs (borrow checker).
        unsafe { bindings::ghostty_search_free(self.handle) };
    }
}

impl Terminal {
    pub fn search(&mut self) -> Result<Search<'_>> {
        Search::new(self)
    }
}

fn to_viewport(terminal: &Terminal, grid_ref: &bindings::GridRef) -> Result<Option<MatchCell>> {
    let mut coordinate = bindings::PointCoordinate::default();
    // SAFETY: Callback/FFI pointer provenance and lifetime are upheld by this wrapper's libghostty-vt C ABI usage.
    let code = unsafe {
        bindings::ghostty_terminal_point_from_grid_ref(
            terminal.raw(),
            grid_ref,
            bindings::PointTag::VIEWPORT,
            &mut coordinate,
        )
    };
    if code == bindings::Result::NO_VALUE {
        return Ok(None);
    }
    check(code)?;
    Ok(Some(MatchCell { x: coordinate.x, y: coordinate.y as i32 }))
}
