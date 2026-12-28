use std::sync::Arc;

use crate::page_meta_service::PageMetaService;
use crate::site_meta_cache::SiteMetaCacheStore;

/// Data-only browser state retained after the desktop WebView2 browser path
/// removal (ADR-0071). Site metadata and page metadata services are still used
/// by the transitional Tauri shell data commands until the CEF slice replaces
/// them; no WebView handles or pools live here.
pub struct BrowserManager {
    site_meta_cache: Arc<SiteMetaCacheStore>,
    page_meta_service: Arc<PageMetaService>,
}

impl BrowserManager {
    /// Build the data-only manager around a site metadata store.
    pub fn new(store: Arc<SiteMetaCacheStore>) -> Self {
        Self {
            site_meta_cache: store.clone(),
            page_meta_service: Arc::new(PageMetaService::new(store)),
        }
    }

    /// Site metadata cache consumed by desktop data commands.
    pub fn site_meta_cache(&self) -> &Arc<SiteMetaCacheStore> {
        &self.site_meta_cache
    }

    /// Page metadata service consumed by desktop data commands.
    pub fn page_meta_service(&self) -> &Arc<PageMetaService> {
        &self.page_meta_service
    }

    /// Swap the backing store in tests; rebuilds the derived page metadata service.
    #[cfg(test)]
    pub fn set_site_meta_cache(&mut self, store: Arc<SiteMetaCacheStore>) {
        // 同时重建 page_meta_service，使 service 指向新 store；
        // 否则后续 get/report/preload 读写仍落到旧库。
        self.site_meta_cache = store.clone();
        self.page_meta_service = Arc::new(PageMetaService::new(store));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meta_merge::META_SOURCE_HTTP;
    use crate::site_meta_cache::SiteMetaCacheEntry;
    use std::collections::HashMap;

    #[tokio::test]
    async fn set_site_meta_cache_rebuilds_page_meta_service() {
        let dir_a =
            std::env::temp_dir().join(format!("adl-bwm-set-cache-a-{}", std::process::id()));
        let dir_b =
            std::env::temp_dir().join(format!("adl-bwm-set-cache-b-{}", std::process::id()));
        for d in [&dir_a, &dir_b] {
            let _ = std::fs::remove_dir_all(d);
            std::fs::create_dir_all(d).unwrap();
        }

        let store_a = SiteMetaCacheStore::open(&dir_a).unwrap();
        let mut manager = BrowserManager::new(store_a);

        let store_b = SiteMetaCacheStore::open(&dir_b).unwrap();
        let mut map = HashMap::new();
        map.insert(
            "https://x.com/".to_string(),
            SiteMetaCacheEntry {
                title: "NewTitle".into(),
                title_source: META_SOURCE_HTTP.into(),
                favicon_url: String::new(),
                favicon_data_uri: String::new(),
                fetched_at: 0,
                last_ok_at: 0,
                next_retry_at: 0,
                fail_count: 0,
            },
        );
        store_b.upsert(&map).unwrap();

        manager.set_site_meta_cache(store_b);
        manager.page_meta_service().preload().await.unwrap();

        let e = manager.page_meta_service().peek("https://x.com/").unwrap();
        assert_eq!(e.title, "NewTitle");
        let all = manager.site_meta_cache().get_all().unwrap();
        assert_eq!(all.get("https://x.com/").unwrap().title, "NewTitle");
    }
}
