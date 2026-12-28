#![allow(unreachable_pub)]

mod browser_manager;
mod browser_meta;
pub mod download_handler;
pub mod download_manager;
pub mod download_range_resume;
pub mod download_types;
mod meta_merge;
mod page_meta_service;
mod site_meta_cache;

pub use browser_manager::BrowserManager;
pub use browser_meta::PageMeta;
pub use meta_merge::{
    META_SOURCE_COM, META_SOURCE_GOOGLE, META_SOURCE_HTTP, META_SOURCE_IFRAME,
    existing_favicon_baseline, get_favicon_quality_score, is_framework_default_favicon,
    is_placeholder_title, is_unsafe_title, should_apply_exact_match_title, should_replace_favicon,
};
pub use page_meta_service::PageMetaService;
pub use site_meta_cache::{SiteMetaCacheEntry, SiteMetaCacheStore, normalize_cache_key};
