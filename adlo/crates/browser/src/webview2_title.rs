//! WebView2 DocumentTitleChanged handler (Method 3).
//!
//! Native title change detection via WebView2's DocumentTitleChanged event.
//! Resolves the per-tab cached favicon and meta dedup through
//! `browser_event_state::meta_event_with_cached_favicon` and emits a meta event
//! with (title, favicon, url).

#[cfg(windows)]
mod imp {
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    use tracing::{debug, warn};
    use webview2_com::DocumentTitleChangedEventHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
    use webview2_com::take_pwstr;
    use windows::core::IUnknown;

    use crate::WebView2EventBridge;
    use crate::browser_event_state::meta_event_with_cached_favicon;
    use crate::webview2_message::shared::DOCUMENT_TITLE_CHANGED_COUNT;

    pub fn setup_document_title_handler(
        core: &ICoreWebView2,
        tab_id: &str,
        bridge: &Arc<dyn WebView2EventBridge>,
    ) -> Result<(), String> {
        debug!("[ADL-META-RECV] Method 3 (DocumentTitleChanged): setting up handler");
        unsafe {
            let bridge_for_handler = bridge.clone();
            let tab_id_for_handler = tab_id.to_string();
            let handler = DocumentTitleChangedEventHandler::create(Box::new(
                move |sender: Option<ICoreWebView2>, _args: Option<IUnknown>| {
                    let Some(sender) = sender else {
                        return Ok(());
                    };

                    let mut title_pwstr = windows::core::PWSTR::null();
                    if let Err(e) = sender.DocumentTitle(&mut title_pwstr) {
                        debug!(
                            "[ADL-META-RECV] Method 3 (DocumentTitleChanged): DocumentTitle() failed: {}",
                            e
                        );
                        return Ok(());
                    }
                    if title_pwstr.is_null() {
                        return Ok(());
                    }
                    let title = take_pwstr(title_pwstr);
                    if title.is_empty() {
                        return Ok(());
                    }

                    let mut url_pwstr = windows::core::PWSTR::null();
                    if let Err(e) = sender.Source(&mut url_pwstr) {
                        debug!(
                            "[ADL-META-RECV] Method 3 (DocumentTitleChanged): Source() failed: {}",
                            e
                        );
                        return Ok(());
                    }
                    let url =
                        if url_pwstr.is_null() { String::new() } else { take_pwstr(url_pwstr) };

                    // Resolve cached favicon and dedup under the same ledger lock.
                    let Some(event) =
                        meta_event_with_cached_favicon(&tab_id_for_handler, &url, &title)
                    else {
                        debug!(
                            "[ADL-META-RECV] Method 3 (DocumentTitleChanged): SKIPPED (stale/duplicate) | title: {} | url: {}",
                            title.chars().take(50).collect::<String>(),
                            url.chars().take(80).collect::<String>()
                        );
                        return Ok(());
                    };

                    let count = DOCUMENT_TITLE_CHANGED_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
                    debug!(
                        "[ADL-META-RECV] ◄ Method 3 (DocumentTitleChanged): RECEIVED ✓ (#{}) | title: {} | favicon: {} | url: {}",
                        count,
                        event.title.chars().take(50).collect::<String>(),
                        if event.favicon.is_empty() {
                            "(empty)".to_string()
                        } else {
                            "✓".to_string()
                        },
                        event.url.chars().take(80).collect::<String>()
                    );

                    bridge_for_handler.emit_meta_changed(
                        &tab_id_for_handler,
                        &event.title,
                        &event.favicon,
                        &event.url,
                    );

                    Ok(())
                },
            ));

            let mut token: i64 = 0;
            match core.add_DocumentTitleChanged(&handler, &mut token as *mut _ as *mut _) {
                Ok(_) => {
                    debug!(
                        "[ADL-META-RECV] Method 3 (DocumentTitleChanged): handler REGISTERED ✓ (token={}), NATIVE TITLE DETECTION ENABLED",
                        token
                    );
                },
                Err(e) => {
                    warn!(
                        "[ADL-META-RECV] Method 3 (DocumentTitleChanged): FAILED to register handler: {}, WebView2 runtime may be too old",
                        e
                    );
                },
            }
        }

        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use std::ffi::c_void;
    use std::sync::Arc;
    use tracing::debug;

    use crate::webview_handle::WebView2EventBridge;

    pub fn setup_document_title_handler(
        _core: &c_void,
        _tab_id: &str,
        _bridge: &Arc<dyn WebView2EventBridge>,
    ) -> Result<(), String> {
        debug!(
            "document title handler not available on this platform (non-Windows), using fallback"
        );
        Ok(())
    }
}

pub use imp::setup_document_title_handler;
