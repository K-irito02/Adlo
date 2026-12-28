//! Minimal CEF binding entry (feature `cef`).
//!
//! Establishes the crate's first real use of the pinned `cef` 158.1.0 bindings
//! (API hash + command-line args construction) before the full OSR host loop is
//! ported from OpenCode's MIT `apps/browser-engine/src/cef_runtime.rs`.

use cef::sys;

/// Compute the CEF API hash pointer for the pinned CEF 158 API version.
pub fn api_hash() -> usize {
    cef::api_hash(sys::CEF_API_VERSION_LAST, 0) as usize
}

/// Construct CEF's Args wrapper for the current process.
pub fn args_constructible() -> bool {
    let _args = cef::args::Args::new();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cef_api_hash_and_args_are_available() {
        assert_ne!(api_hash(), 0);
        assert!(args_constructible());
    }
}
