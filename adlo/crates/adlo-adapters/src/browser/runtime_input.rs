use super::*;

impl BrowserRuntime {
    /// Forward one page pointer event (move/down/up/leave) to the engine.
    pub fn pointer(&self, input: &BrowserPointerInput) -> Result<bool, BrowserError> {
        validate_point(input.x, input.y)?;
        let engine_id = self.engine_id_for(&input.tab_id)?;
        let mods = mods_bits(input.modifiers);
        let message = match input.action {
            BrowserPointerAction::Move => {
                wire::mouse_move_message(engine_id, input.x, input.y, mods, false)
            }
            BrowserPointerAction::Leave => {
                wire::mouse_move_message(engine_id, input.x, input.y, mods, true)
            }
            BrowserPointerAction::Down | BrowserPointerAction::Up => {
                let button = match input.button {
                    BrowserPointerButton::Left => "primary",
                    BrowserPointerButton::Middle => "middle",
                    BrowserPointerButton::Right => "secondary",
                };
                let clicks = input.click_count.max(1);
                let up = matches!(input.action, BrowserPointerAction::Up);
                wire::mouse_button_message(engine_id, input.x, input.y, button, up, clicks, mods)
            }
        };
        self.shared.send_host(&message)?;
        Ok(true)
    }

    /// Forward one page wheel event to the engine.
    pub fn wheel(&self, input: &BrowserWheelInput) -> Result<bool, BrowserError> {
        validate_point(input.x, input.y)?;
        if !input.delta_x.is_finite() || !input.delta_y.is_finite() {
            return Err(BrowserError::invalid(
                "deltaX and deltaY must be finite numbers",
            ));
        }
        let engine_id = self.engine_id_for(&input.tab_id)?;
        let mods = mods_bits(input.modifiers);
        self.shared.send_host(&wire::wheel_message(
            engine_id,
            input.x,
            input.y,
            input.delta_x,
            input.delta_y,
            mods,
        ))?;
        Ok(true)
    }

    /// Forward one page key press/release/text event to the engine.
    pub fn key(&self, input: &BrowserKeyInput) -> Result<bool, BrowserError> {
        let engine_id = self.engine_id_for(&input.tab_id)?;
        let mods = mods_bits(input.modifiers);
        let explicit_text = input
            .text
            .as_deref()
            .filter(|text| !text.is_empty() && !text.chars().any(char::is_control));
        let named = named_key_name(&input.key).or_else(|| {
            (input.action == BrowserKeyAction::Press
                && explicit_text.is_none()
                && input.key.chars().count() == 1)
                .then(|| input.key.to_ascii_lowercase())
                .filter(|key| key.chars().all(|ch| ch.is_ascii_alphanumeric()))
        });
        let message = match input.action {
            BrowserKeyAction::Press => {
                if input.key.is_empty() && explicit_text.is_none() {
                    return Err(BrowserError::invalid(
                        "key press requires a key or non-empty text",
                    ));
                }
                let chord =
                    input.modifiers.ctrl || input.modifiers.alt || input.modifiers.super_key;
                let text = match (named.as_deref(), explicit_text) {
                    (Some(_), text) => text,
                    (None, Some(text)) => Some(text),
                    (None, None) if input.key.chars().count() == 1 && !chord => {
                        Some(input.key.as_str())
                    }
                    (None, None) if input.key.chars().count() == 1 => None,
                    (None, None) => {
                        return Err(BrowserError::invalid(
                            "printable key press requires a single-character text or key",
                        ));
                    }
                };
                wire::key_message(engine_id, true, text, named.as_deref(), mods)
            }
            BrowserKeyAction::Release => {
                if input.key.is_empty() {
                    return Err(BrowserError::invalid("key release requires key"));
                }
                wire::key_message(engine_id, false, None, named.as_deref(), mods)
            }
            BrowserKeyAction::Text => {
                let text = explicit_text
                    .or_else(|| (!input.key.is_empty()).then_some(input.key.as_str()))
                    .ok_or_else(|| BrowserError::invalid("text key requires non-empty text"))?;
                wire::key_message(engine_id, true, Some(text), None, mods)
            }
        };
        self.shared.send_host(&message)?;
        Ok(true)
    }

    /// Forward one IME composition/commit/cancel event to the engine.
    pub fn ime(&self, input: &BrowserImeInput) -> Result<bool, BrowserError> {
        let engine_id = self.engine_id_for(&input.tab_id)?;
        let message = match input.action {
            BrowserImeAction::Start | BrowserImeAction::Update => {
                wire::ime_message(engine_id, None, Some(&input.text))
            }
            BrowserImeAction::Commit => wire::ime_message(engine_id, Some(&input.text), None),
            BrowserImeAction::Cancel => wire::ime_message(engine_id, None, Some("")),
        };
        self.shared.send_host(&message)?;
        Ok(true)
    }

    pub fn close(&self, tab_id: &str) -> Result<bool, BrowserError> {
        let engine_id = self.engine_id_for(tab_id)?;
        self.shared.send_host(&wire::close_tab_message(engine_id))?;
        let snapshot = {
            let mut core = self
                .shared
                .core
                .lock()
                .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
            let Some(position) = core.tabs.iter().position(|tab| tab.id == tab_id) else {
                return Ok(false);
            };
            let removed = core.tabs.remove(position);
            if let Some(engine_id) = removed.engine_id {
                core.engine_to_logical.remove(&engine_id);
            }
            core.frames.remove(&removed.id);
            core.suspended.remove(&removed.id);
            core.last_active.remove(&removed.id);
            if core.active_tab_id.as_deref() == Some(removed.id.as_str()) {
                core.active_tab_id = core.tabs.last().map(|tab| tab.id.clone());
            }
            core.snapshot()
        };
        self.shared.emit(BrowserEvent::TabClosed {
            tab_id: tab_id.to_string(),
        });
        self.shared.emit(BrowserEvent::StateChanged(snapshot));
        Ok(true)
    }

    pub fn resize(&self, request: &BrowserResizeRequest) -> Result<BrowserTab, BrowserError> {
        let width_pt = request
            .width_pt
            .ok_or_else(|| BrowserError::invalid("widthPt is required"))?;
        let height_pt = request
            .height_pt
            .ok_or_else(|| BrowserError::invalid("heightPt is required"))?;
        validate_size(width_pt, height_pt)?;
        let current_scale = {
            let core = self
                .shared
                .core
                .lock()
                .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
            let tab = core.find(&request.tab_id).ok_or_else(|| {
                BrowserError::not_found(format!("browser tab not found: {}", request.tab_id))
            })?;
            tab.scale
        };
        let scale = request.scale.unwrap_or(if current_scale > 0.0 {
            current_scale
        } else {
            DEFAULT_SCALE
        });
        validate_scale(scale)?;
        let engine_id = self.engine_id_for(&request.tab_id)?;
        let suspended = self
            .shared
            .core
            .lock()
            .map(|core| core.suspended.contains(&request.tab_id))
            .unwrap_or(false);
        if !suspended {
            self.shared
                .send_host(&wire::resize_message(engine_id, width_pt, height_pt, scale))?;
        }
        let tab = {
            let mut core = self
                .shared
                .core
                .lock()
                .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
            let Some(tab) = core.find_mut(&request.tab_id) else {
                return Err(BrowserError::not_found(format!(
                    "browser tab not found: {}",
                    request.tab_id
                )));
            };
            tab.width_pt = width_pt;
            tab.height_pt = height_pt;
            tab.scale = scale;
            tab.clone()
        };
        self.shared.emit(BrowserEvent::TabUpdated(tab.clone()));
        Ok(tab)
    }

    pub fn frame(&self, tab_id: &str, frame_id: Option<u64>) -> Option<BrowserFrame> {
        let core = self.shared.core.lock().ok()?;
        let frame = core.frames.get(tab_id)?;
        if let Some(expected) = frame_id {
            if frame.frame_id != expected {
                return None;
            }
        }
        Some((**frame).clone())
    }

    /// Authoritative download records sorted newest first, with live file
    /// existence and default-directory flags refreshed from disk.
    pub fn downloads(&self) -> Vec<BrowserDownloadRecord> {
        match self.shared.downloads.lock() {
            Ok(mut store) => store.list(),
            Err(_) => Vec::new(),
        }
    }

    pub fn download_settings(&self) -> BrowserDownloadSettings {
        match self.shared.downloads.lock() {
            Ok(store) => store.settings(),
            Err(_) => BrowserDownloadSettings::default(),
        }
    }

    pub(super) fn emit_downloads_changed(&self) {
        let records = self.downloads();
        self.shared.emit(BrowserEvent::DownloadsChanged(records));
    }

    pub fn update_download_settings(
        &self,
        request: &BrowserDownloadSettingsRequest,
    ) -> Result<BrowserDownloadSettings, BrowserError> {
        let settings = {
            let mut store = self
                .shared
                .downloads
                .lock()
                .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
            store.update_settings(request)?
        };
        self.emit_downloads_changed();
        Ok(settings)
    }

    pub fn clear_download_history(&self) -> Result<usize, BrowserError> {
        let removed = {
            let mut store = self
                .shared
                .downloads
                .lock()
                .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
            store.clear_history()?
        };
        self.emit_downloads_changed();
        Ok(removed)
    }

    pub fn remove_download(&self, id: &str) -> Result<bool, BrowserError> {
        let removed = {
            let mut store = self
                .shared
                .downloads
                .lock()
                .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
            store.remove_record(id)?
        };
        self.emit_downloads_changed();
        Ok(removed)
    }

    pub fn delete_download_file(&self, id: &str) -> Result<bool, BrowserError> {
        let deleted = {
            let mut store = self
                .shared
                .downloads
                .lock()
                .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
            store.delete_file(id)?
        };
        self.emit_downloads_changed();
        Ok(deleted)
    }

    pub(super) fn run_download_opener(
        &self,
        kind: DownloadOpenKind,
        path: &Path,
    ) -> Result<(), BrowserError> {
        let opener = match self.shared.opener.lock() {
            Ok(guard) => guard.clone(),
            Err(_) => None,
        };
        let result = match opener {
            Some(opener) => opener(kind, path),
            None => system_download_opener(kind, path),
        };
        result.map_err(BrowserError::internal)
    }

    pub fn open_download(&self, id: &str) -> Result<bool, BrowserError> {
        let path = {
            let store = self
                .shared
                .downloads
                .lock()
                .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
            store.openable_path(id, false)?
        };
        self.run_download_opener(DownloadOpenKind::OpenFile, &path)?;
        Ok(true)
    }

    pub fn reveal_download(&self, id: &str) -> Result<bool, BrowserError> {
        let path = {
            let store = self
                .shared
                .downloads
                .lock()
                .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
            store.openable_path(id, false)?
        };
        self.run_download_opener(DownloadOpenKind::RevealFile, &path)?;
        Ok(true)
    }

    pub fn open_download_folder(&self) -> Result<bool, BrowserError> {
        let dir = {
            let store = self
                .shared
                .downloads
                .lock()
                .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
            store.default_folder_for_open()?
        };
        self.run_download_opener(DownloadOpenKind::OpenFolder, &dir)?;
        Ok(true)
    }

    pub(super) fn require_download_record(
        &self,
        id: &str,
    ) -> Result<BrowserDownloadRecord, BrowserError> {
        let store = self
            .shared
            .downloads
            .lock()
            .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
        store
            .record(id)
            .ok_or_else(|| BrowserError::not_found(format!("download not found: {id}")))
    }

    fn live_download_engine_id(&self, id: &str) -> Result<String, BrowserError> {
        let store = self
            .shared
            .downloads
            .lock()
            .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
        store.engine_id_for_record(id).ok_or_else(|| {
            BrowserError::unavailable(format!(
                "download is not tracked by the running browser engine: {id}"
            ))
        })
    }

    fn send_download_control(
        &self,
        id: &str,
        build: fn(&str) -> Value,
    ) -> Result<BrowserDownloadRecord, BrowserError> {
        let engine_id = self.live_download_engine_id(id)?;
        self.shared.send_host(&build(&engine_id))?;
        self.require_download_record(id)
    }

    pub fn pause_download(&self, id: &str) -> Result<BrowserDownloadRecord, BrowserError> {
        let record = self.require_download_record(id)?;
        if record.state != BrowserDownloadState::InProgress {
            return Err(BrowserError::invalid(format!(
                "download is not active: {id}"
            )));
        }
        self.send_download_control(id, wire::pause_download_message)
    }

    pub fn resume_download(&self, id: &str) -> Result<BrowserDownloadRecord, BrowserError> {
        let record = self.require_download_record(id)?;
        if record.state != BrowserDownloadState::Paused {
            return Err(BrowserError::invalid(format!(
                "download is not paused: {id}"
            )));
        }
        self.send_download_control(id, wire::resume_download_message)
    }

    pub fn cancel_download(&self, id: &str) -> Result<BrowserDownloadRecord, BrowserError> {
        let record = self.require_download_record(id)?;
        if record.state != BrowserDownloadState::InProgress {
            return Err(BrowserError::invalid(format!(
                "download is not active: {id}"
            )));
        }
        self.send_download_control(id, wire::cancel_download_message)
    }

    pub fn redownload_download(
        &self,
        id: &str,
        tab_id: Option<&str>,
    ) -> Result<BrowserDownloadRecord, BrowserError> {
        let record = self.require_download_record(id)?;
        if record.state == BrowserDownloadState::InProgress {
            return Err(BrowserError::invalid(
                "download is already in progress and cannot be re-downloaded",
            ));
        }
        let url = record.url.trim();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(BrowserError::invalid(format!(
                "cannot re-download a non-http(s) URL: {}",
                record.url
            )));
        }
        let reusable_tab = tab_id
            .filter(|candidate| {
                self.shared.core.lock().ok().is_some_and(|core| {
                    core.connected
                        && core
                            .find(candidate)
                            .is_some_and(|tab| tab.engine_id.is_some())
                })
            })
            .map(str::to_string);
        {
            let mut store = self
                .shared
                .downloads
                .lock()
                .map_err(|_| BrowserError::internal("download store lock poisoned"))?;
            store.register_pending_redownload(id, reusable_tab.as_deref(), url)?;
        }
        let trigger = match reusable_tab.as_deref() {
            Some(tab) => self.navigate(tab, url).map(|_| ()),
            None => self
                .create_tab(&BrowserCreateTabRequest {
                    url: Some(url.to_string()),
                    ..BrowserCreateTabRequest::default()
                })
                .map(|_| ()),
        };
        if let Err(error) = trigger {
            if let Ok(mut store) = self.shared.downloads.lock() {
                store.clear_pending_redownload(id);
            }
            return Err(error);
        }
        self.require_download_record(id)
    }

    /// Host-bridged page clipboard copy/paste. The engine receives only the
    /// host clipboard text for paste and returns selected text as `copied_text`.
    /// Reorder the logical tab list (drag reorder in the navigator). The request
    /// must be an exact permutation of the current tab ids.
    pub fn reorder_tabs(
        &self,
        request: &BrowserReorderTabsRequest,
    ) -> Result<BrowserState, BrowserError> {
        let snapshot = {
            let mut core = self
                .shared
                .core
                .lock()
                .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
            let current_ids: std::collections::BTreeSet<&str> =
                core.tabs.iter().map(|tab| tab.id.as_str()).collect();
            let requested_ids: std::collections::BTreeSet<&str> =
                request.ids.iter().map(String::as_str).collect();
            if request.ids.len() != core.tabs.len()
                || requested_ids.len() != request.ids.len()
                || requested_ids != current_ids
            {
                return Err(BrowserError::invalid(
                    "tab reorder must list every current tab id exactly once",
                ));
            }
            let mut previous = std::mem::take(&mut core.tabs);
            let mut reordered = Vec::with_capacity(previous.len());
            for id in &request.ids {
                if let Some(position) = previous.iter().position(|tab| &tab.id == id) {
                    reordered.push(previous.remove(position));
                }
            }
            core.tabs = reordered;
            core.snapshot()
        };
        self.shared
            .emit(BrowserEvent::StateChanged(snapshot.clone()));
        Ok(snapshot)
    }

    /// Evaluate a wrapped script in the tab's main frame through the engine CDP bridge.
    pub fn evaluate_script(&self, input: &BrowserScriptInput) -> Result<bool, BrowserError> {
        let engine_id = self.engine_id_for(&input.tab_id)?;
        if input.script.trim().is_empty() {
            return Err(BrowserError::invalid("script is required"));
        }
        static NEXT_SCRIPT_ID: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(700_000_000);
        let request_id = NEXT_SCRIPT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let message = serde_json::json!({
            "type": "cdp_call",
            "tab_id": engine_id,
            "request_id": request_id,
            "method": "Runtime.evaluate",
            "params": {
                "expression": input.script,
                "returnByValue": false,
                "awaitPromise": false,
            },
            "session_id": null,
        });
        self.shared.send_host(&message)?;
        Ok(true)
    }

    pub fn clipboard(&self, input: &BrowserClipboardInput) -> Result<bool, BrowserError> {
        let engine_id = self.engine_id_for(&input.tab_id)?;
        let message = match input.action {
            BrowserClipboardAction::Copy => wire::copy_selection_message(engine_id, false),
            BrowserClipboardAction::Paste => {
                let text = input.text.as_deref().unwrap_or_default();
                wire::paste_text_message(engine_id, text)
            }
        };
        self.shared.send_host(&message)?;
        Ok(true)
    }

    pub(super) fn engine_id_for(&self, tab_id: &str) -> Result<u64, BrowserError> {
        let core = self
            .shared
            .core
            .lock()
            .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
        if !core.connected {
            let message = core
                .error
                .clone()
                .unwrap_or_else(|| "browser engine is not connected".into());
            return Err(BrowserError::unavailable(message));
        }
        let tab = core
            .find(tab_id)
            .ok_or_else(|| BrowserError::not_found(format!("browser tab not found: {tab_id}")))?;
        tab.engine_id
            .ok_or_else(|| BrowserError::not_found(format!("browser tab is detached: {tab_id}")))
    }
}
