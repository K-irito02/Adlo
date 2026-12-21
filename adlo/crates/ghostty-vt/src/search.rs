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
