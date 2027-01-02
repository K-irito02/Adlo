use super::*;

pub(super) fn reader_loop(
    shared: Arc<Shared>,
    stream: UnixStream,
    ready_tx: std::sync::mpsc::Sender<Result<(), String>>,
) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let mut ready_sent = false;
    let mut ready_sender = Some(ready_tx);
    loop {
        line.clear();
        let count = match reader.read_line(&mut line) {
            Ok(count) => count,
            Err(error) => {
                if let Some(sender) = ready_sender.take() {
                    let _ = sender.send(Err(format!("read browser engine socket: {error}")));
                }
                if ready_sent {
                    shared.mark_disconnected(format!("browser engine connection error: {error}"));
                }
                return;
            }
        };
        if count == 0 {
            if let Some(sender) = ready_sender.take() {
                let _ = sender.send(Err(
                    "browser engine closed the socket before sending ready".into()
                ));
            }
            if ready_sent {
                shared.mark_disconnected("browser engine disconnected".into());
            }
            return;
        }
        if line.trim().is_empty() {
            continue;
        }
        let inbound = match wire::parse_engine_line(&line) {
            Ok(inbound) => inbound,
            Err(error) => {
                let message = format!("invalid browser engine message: {error}");
                if let Ok(mut core) = shared.core.lock() {
                    core.error = Some(message.clone());
                }
                if let Some(sender) = ready_sender.take() {
                    let _ = sender.send(Err(message));
                    return;
                }
                shared.emit(BrowserEvent::StateChanged(shared.state()));
                continue;
            }
        };
        match inbound {
            wire::EngineInbound::Ready {
                chromium_major,
                non_cef,
                ..
            } => {
                if ready_sent {
                    continue;
                }
                if non_cef {
                    let message = "browser engine was built without CEF support (no software frames); install the CEF browser engine distribution".to_string();
                    if let Some(sender) = ready_sender.take() {
                        let _ = sender.send(Err(message));
                    }
                    return;
                }
                ready_sent = true;
                let snapshot = match shared.core.lock() {
                    Ok(mut core) => {
                        core.connected = true;
                        core.error = None;
                        core.engine_version = Some(format!("Chromium {chromium_major}"));
                        core.snapshot()
                    }
                    Err(_) => return,
                };
                if let Some(sender) = ready_sender.take() {
                    let _ = sender.send(Ok(()));
                }
                shared.emit(BrowserEvent::StateChanged(snapshot));
            }
            wire::EngineInbound::TabUpdate { tab } => {
                let engine_favicon = tab
                    .favicon
                    .as_deref()
                    .and_then(favicon::validate_favicon_data_url);
                let updated = match shared.core.lock() {
                    Ok(mut core) => {
                        let Some(logical) = core.engine_to_logical.get(&tab.tab_id).cloned() else {
                            continue;
                        };
                        let Some(entry) = core.find_mut(&logical) else {
                            continue;
                        };
                        let old_origin = adlo_protocol::normalize_origin(&entry.url);
                        let new_origin = adlo_protocol::normalize_origin(&tab.url);
                        if old_origin != new_origin {
                            entry.favicon = None;
                        }
                        if let Some(favicon) = engine_favicon {
                            entry.favicon = Some(favicon);
                        }
                        entry.url = tab.url;
                        entry.title = tab.title;
                        entry.loading = tab.loading;
                        entry.can_go_back = tab.can_go_back;
                        entry.can_go_forward = tab.can_go_forward;
                        entry.clone()
                    }
                    Err(_) => continue,
                };
                let needs_fetch = updated.favicon.is_none();
                let page_url = updated.url.clone();
                let origin = adlo_protocol::normalize_origin(&page_url);
                let loading = tab.loading;
                let urls = tab.favicon_urls;
                shared.emit(BrowserEvent::TabUpdated(updated));
                if needs_fetch && let Some(origin) = origin {
                    if let Some(data_url) =
                        shared.resolve_favicon(origin.clone(), &page_url, &urls, loading)
                    {
                        shared.apply_favicon_for_origin(&origin, Some(data_url));
                    }
                }
            }
            wire::EngineInbound::TabClosed { tab_id } => {
                let (removed, snapshot) = match shared.core.lock() {
                    Ok(mut core) => {
                        if core
                            .engine_to_logical
                            .get(&tab_id)
                            .is_some_and(|logical| core.suspended.contains(logical))
                        {
                            // Hibernated tabs closed their CEF browser on
                            // purpose; keep their logical metadata.
                            continue;
                        }
                        let removed = core.remove_engine_tab(tab_id);
                        (removed, core.snapshot())
                    }
                    Err(_) => continue,
                };
                if let Some(tab) = removed {
                    shared.emit(BrowserEvent::TabClosed { tab_id: tab.id });
                    shared.emit(BrowserEvent::StateChanged(snapshot));
                }
            }
            wire::EngineInbound::CpuFrame {
                tab_id,
                frame_id,
                width,
                height,
                bgra,
            } => {
                let Ok(rgba) = wire::bgra_to_rgba(&bgra, width, height) else {
                    continue;
                };
                let meta = match shared.core.lock() {
                    Ok(mut core) => {
                        let Some(logical) = core.engine_to_logical.get(&tab_id).cloned() else {
                            continue;
                        };
                        core.frames.insert(
                            logical.clone(),
                            Arc::new(BrowserFrame {
                                tab_id: logical.clone(),
                                frame_id,
                                width,
                                height,
                                rgba: Arc::new(rgba),
                            }),
                        );
                        BrowserFrameMeta {
                            tab_id: logical,
                            frame_id,
                            width,
                            height,
                        }
                    }
                    Err(_) => continue,
                };
                shared.emit(BrowserEvent::FrameUpdated(meta));
            }
            wire::EngineInbound::Download { tab_id, file } => {
                let logical_tab = match shared.core.lock() {
                    Ok(core) => core.engine_to_logical.get(&tab_id).cloned(),
                    Err(_) => None,
                };
                let applied = match shared.downloads.lock() {
                    Ok(mut store) => {
                        let result = store.apply_engine_download(logical_tab, file);
                        if result.is_ok() {
                            let _ = store.persist();
                        }
                        result
                    }
                    Err(_) => continue,
                };
                if let Ok(record) = applied {
                    shared.emit(BrowserEvent::DownloadUpdated(record));
                }
            }
            wire::EngineInbound::CopiedText { tab_id, text } => {
                let logical_tab = match shared.core.lock() {
                    Ok(core) => core.engine_to_logical.get(&tab_id).cloned(),
                    Err(_) => None,
                };
                if let Some(tab_id) = logical_tab {
                    shared.emit(BrowserEvent::CopiedText { tab_id, text });
                }
            }
            wire::EngineInbound::Error { message } => {
                let snapshot = match shared.core.lock() {
                    Ok(mut core) => {
                        core.error = Some(message);
                        core.snapshot()
                    }
                    Err(_) => continue,
                };
                shared.emit(BrowserEvent::StateChanged(snapshot));
            }
            wire::EngineInbound::Other { .. } => {}
        }
    }
}
