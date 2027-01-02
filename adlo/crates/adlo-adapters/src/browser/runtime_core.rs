use super::*;

impl BrowserRuntime {
    pub fn new(config: BrowserRuntimeConfig) -> Self {
        let downloads_path = config.data_dir.join("browser").join("downloads.json");
        let downloads = DownloadStore::load(downloads_path);
        let favicons =
            favicon::FaviconStore::new(config.data_dir.join("browser").join("favicon-cache"));
        let opener = std::env::var_os("ADLO_BROWSER_DOWNLOAD_OPENER_LOG")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .map(|log_path| {
                let opener: DownloadOpener = Arc::new(move |kind, path| {
                    let line = format!("{}\t{}\n", open_kind_label(kind), path.to_string_lossy());
                    if let Some(parent) = log_path.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    use std::io::Write as _;
                    let mut file = fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(&log_path)
                        .map_err(|error| format!("open download opener log: {error}"))?;
                    file.write_all(line.as_bytes())
                        .map_err(|error| format!("write download opener log: {error}"))
                });
                opener
            });
        let shared = Arc::new(Shared {
            config,
            core: Mutex::new(Core::default()),
            writer: Mutex::new(None),
            sink: Mutex::new(None),
            lifecycle: Mutex::new(Lifecycle {
                phase: LifecyclePhase::Stopped,
                child: None,
                owns_socket: false,
            }),
            downloads: Mutex::new(downloads),
            opener: Mutex::new(opener),
            favicons: Mutex::new(favicons),
            suspend_policy: Mutex::new(suspend::SuspendPolicy::default()),
        });
        let weak = Arc::downgrade(&shared);
        let _ = thread::Builder::new()
            .name("adlo-browser-suspend".into())
            .spawn(move || suspend::suspend_loop(weak));
        Self { shared }
    }

    /// Install the event callback. Called from route threads and the reader
    /// thread; the server broadcasts these events on `/api/v1/events`.
    pub fn set_event_sink<F>(&self, sink: F)
    where
        F: Fn(BrowserEvent) + Send + Sync + 'static,
    {
        if let Ok(mut guard) = self.shared.sink.lock() {
            *guard = Some(Arc::new(sink));
        }
    }

    /// Replace the external opener used by download open/reveal actions.
    pub fn set_download_opener<F>(&self, opener: F)
    where
        F: Fn(DownloadOpenKind, &Path) -> Result<(), String> + Send + Sync + 'static,
    {
        if let Ok(mut guard) = self.shared.opener.lock() {
            *guard = Some(Arc::new(opener));
        }
    }

    pub fn state(&self) -> BrowserState {
        self.shared.state()
    }

    /// Lazily resolve and connect/start the engine. `resolve` is only invoked
    /// when the runtime is not connected and has not failed permanently.
    pub fn ensure_started<F>(&self, resolve: F) -> BrowserState
    where
        F: FnOnce() -> Result<BrowserLaunch, String>,
    {
        let mut lifecycle = match self.shared.lifecycle.lock() {
            Ok(guard) => guard,
            Err(_) => return self.shared.state(),
        };
        {
            let connected = self
                .shared
                .core
                .lock()
                .map(|core| core.connected)
                .unwrap_or(false);
            if connected {
                drop(lifecycle);
                return self.shared.state();
            }
        }
        if lifecycle.phase == LifecyclePhase::Failed {
            drop(lifecycle);
            return self.shared.state();
        }

        // Tear down any previous engine before reconnecting/restarting.
        self.teardown(&mut lifecycle);
        if let Ok(mut core) = self.shared.core.lock() {
            core.reset_session();
        }
        if let Ok(mut downloads) = self.shared.downloads.lock() {
            downloads.clear_live_mappings();
        }
        lifecycle.phase = LifecyclePhase::Stopped;

        let launch = match resolve() {
            Ok(launch) => launch,
            Err(message) => {
                lifecycle.phase = LifecyclePhase::Failed;
                self.shared.set_unavailable(message);
                drop(lifecycle);
                return self.shared.state();
            }
        };

        if let Err(message) = self.start_locked(&mut lifecycle, launch) {
            self.teardown(&mut lifecycle);
            if let Ok(mut core) = self.shared.core.lock() {
                core.reset_session();
            }
            lifecycle.phase = LifecyclePhase::Failed;
            self.shared.set_unavailable(message);
            drop(lifecycle);
            return self.shared.state();
        }
        lifecycle.phase = LifecyclePhase::Ready;
        drop(lifecycle);
        self.shared.state()
    }

    pub(super) fn teardown(&self, lifecycle: &mut Lifecycle) {
        if let Ok(mut writer) = self.shared.writer.lock() {
            *writer = None;
        }
        if let Some(mut child) = lifecycle.child.take() {
            kill_process_tree(&mut child);
        }
        if lifecycle.owns_socket {
            let _ = fs::remove_file(&self.shared.config.socket_path);
            lifecycle.owns_socket = false;
        }
    }

    pub(super) fn start_locked(
        &self,
        lifecycle: &mut Lifecycle,
        launch: BrowserLaunch,
    ) -> Result<(), String> {
        let (stream, owns_socket) = match launch {
            BrowserLaunch::Connect { socket_path } => {
                let stream = self.connect_socket(&socket_path, None)?;
                (stream, false)
            }
            BrowserLaunch::Spawn { binary } => {
                if let Some(parent) = self.shared.config.socket_path.parent() {
                    fs::create_dir_all(parent).map_err(|error| {
                        format!(
                            "create browser socket directory {}: {error}",
                            parent.display()
                        )
                    })?;
                }
                fs::create_dir_all(&self.shared.config.profile_dir).map_err(|error| {
                    format!(
                        "create browser profile directory {}: {error}",
                        self.shared.config.profile_dir.display()
                    )
                })?;
                let _ = fs::remove_file(&self.shared.config.socket_path);
                let mut command = Command::new(&binary);
                command
                    .arg("--listen")
                    .arg(&self.shared.config.socket_path)
                    .arg("--profile")
                    .arg(&self.shared.config.profile_dir)
                    .env("ADLO_CEF_SOFTWARE", "1")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    command.creation_flags(WINDOWS_CREATE_NO_WINDOW);
                }
                let child = command.spawn().map_err(|error| {
                    format!("spawn browser engine {}: {error}", binary.display())
                })?;
                lifecycle.child = Some(child);
                lifecycle.owns_socket = true;
                let stream =
                    self.connect_socket(&self.shared.config.socket_path, Some(lifecycle))?;
                (stream, true)
            }
        };
        lifecycle.owns_socket = owns_socket;

        let reader_stream = stream
            .try_clone()
            .map_err(|error| format!("clone browser engine socket: {error}"))?;
        let writer: Box<dyn Write + Send> = Box::new(stream);
        {
            let mut guard = self
                .shared
                .writer
                .lock()
                .map_err(|_| "browser writer lock poisoned".to_string())?;
            *guard = Some(writer);
        }

        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
        let shared = Arc::clone(&self.shared);
        thread::Builder::new()
            .name("adlo-browser-engine-reader".into())
            .spawn(move || reader_loop(shared, reader_stream, ready_tx))
            .map_err(|error| format!("spawn browser reader thread: {error}"))?;

        self.shared
            .write_raw(&wire::hello_message(std::process::id()))
            .map_err(|error| format!("write browser hello: {error}"))?;

        match ready_rx.recv_timeout(self.shared.config.connect_timeout) {
            Ok(Ok(())) => Ok(()),
            Ok(Err(message)) => Err(message),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                Err("timed out waiting for browser engine ready".into())
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                Err("browser engine closed the socket during handshake".into())
            }
        }
    }

    pub(super) fn connect_socket(
        &self,
        socket_path: &Path,
        lifecycle: Option<&mut Lifecycle>,
    ) -> Result<UnixStream, String> {
        let deadline = Instant::now() + self.shared.config.connect_timeout;
        let mut lifecycle = lifecycle;
        loop {
            let last_error = match UnixStream::connect(socket_path) {
                Ok(stream) => return Ok(stream),
                Err(error) => error.to_string(),
            };
            if let Some(lifecycle) = lifecycle.as_deref_mut() {
                if let Some(child) = lifecycle.child.as_mut() {
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            return Err(format!(
                                "browser engine exited before its socket was ready: {status}"
                            ));
                        }
                        Ok(None) => {}
                        Err(error) => {
                            return Err(format!("inspect browser engine process: {error}"));
                        }
                    }
                }
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "timed out connecting to browser engine socket {}: {last_error}",
                    socket_path.display()
                ));
            }
            thread::sleep(self.shared.config.connect_retry_interval);
        }
    }

    pub fn shutdown(&self) {
        self.shared.shutdown();
    }

    pub fn create_tab(
        &self,
        request: &BrowserCreateTabRequest,
    ) -> Result<BrowserTab, BrowserError> {
        let width_pt = request.width_pt.unwrap_or(DEFAULT_WIDTH_PT);
        let height_pt = request.height_pt.unwrap_or(DEFAULT_HEIGHT_PT);
        let scale = request.scale.unwrap_or(DEFAULT_SCALE);
        validate_size(width_pt, height_pt)?;
        validate_scale(scale)?;
        let url = request
            .url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("about:blank")
            .to_string();

        let (tab, engine_id, previous_active) = {
            let mut core = self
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
            let previous_active = core.active_tab_id.clone();
            core.next_logical_id += 1;
            core.next_engine_id += 1;
            let logical = format!("browser-{}", core.next_logical_id);
            let engine_id = core.next_engine_id;
            let tab = BrowserTab {
                id: logical.clone(),
                engine_id: Some(engine_id),
                url,
                title: String::new(),
                loading: false,
                can_go_back: false,
                can_go_forward: false,
                width_pt,
                height_pt,
                scale,
                favicon: None,
            };
            core.tabs.push(tab.clone());
            core.engine_to_logical.insert(engine_id, logical.clone());
            core.last_active.insert(logical.clone(), Instant::now());
            core.active_tab_id = Some(logical);
            (tab, engine_id, previous_active)
        };

        let message = wire::open_tab_message(engine_id, &tab.url, width_pt, height_pt, scale, true);
        if let Err(error) = self.shared.send_host(&message) {
            if let Ok(mut core) = self.shared.core.lock() {
                if let Some(logical) = core.engine_to_logical.remove(&engine_id) {
                    core.tabs.retain(|entry| entry.id != logical);
                }
                core.frames.remove(&tab.id);
                core.active_tab_id = previous_active;
            }
            return Err(error);
        }
        self.shared.emit(BrowserEvent::TabUpdated(tab.clone()));
        self.shared
            .emit(BrowserEvent::StateChanged(self.shared.state()));
        Ok(tab)
    }

    pub fn navigate(&self, tab_id: &str, url: &str) -> Result<BrowserTab, BrowserError> {
        let url = url.trim();
        if url.is_empty() {
            return Err(BrowserError::invalid("navigate url must not be empty"));
        }
        let engine_id = self.ensure_resumed(tab_id)?;
        self.shared
            .send_host(&wire::navigate_message(engine_id, url))?;
        let tab = {
            let mut core = self
                .shared
                .core
                .lock()
                .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
            let Some(tab) = core.find_mut(tab_id) else {
                return Err(BrowserError::not_found(format!(
                    "browser tab not found: {tab_id}"
                )));
            };
            tab.url = url.to_string();
            tab.clone()
        };
        self.shared.emit(BrowserEvent::TabUpdated(tab.clone()));
        Ok(tab)
    }

    pub fn back(&self, tab_id: &str) -> Result<BrowserTab, BrowserError> {
        self.tab_action(tab_id, wire::back_message)
    }

    pub fn forward(&self, tab_id: &str) -> Result<BrowserTab, BrowserError> {
        self.tab_action(tab_id, wire::forward_message)
    }

    pub fn reload(&self, tab_id: &str) -> Result<BrowserTab, BrowserError> {
        self.tab_action(tab_id, wire::reload_message)
    }

    pub fn stop(&self, tab_id: &str) -> Result<BrowserTab, BrowserError> {
        self.tab_action(tab_id, wire::stop_message)
    }

    pub(super) fn tab_action(
        &self,
        tab_id: &str,
        build: fn(u64) -> Value,
    ) -> Result<BrowserTab, BrowserError> {
        let engine_id = self.ensure_resumed(tab_id)?;
        self.shared.send_host(&build(engine_id))?;
        let core = self
            .shared
            .core
            .lock()
            .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
        core.find(tab_id)
            .cloned()
            .ok_or_else(|| BrowserError::not_found(format!("browser tab not found: {tab_id}")))
    }

    pub fn focus(&self, tab_id: &str) -> Result<BrowserTab, BrowserError> {
        self.focus_with(tab_id, true)
    }

    /// Send page focus (`focused = true`) or blur (`focused = false`) to the engine.
    pub fn focus_input(&self, input: &BrowserFocusInput) -> Result<BrowserTab, BrowserError> {
        self.focus_with(&input.tab_id, input.focused)
    }

    pub(super) fn focus_with(
        &self,
        tab_id: &str,
        focused: bool,
    ) -> Result<BrowserTab, BrowserError> {
        let engine_id = self.ensure_resumed(tab_id)?;
        self.shared
            .send_host(&wire::focus_message(engine_id, focused))?;
        let (tab, snapshot) = {
            let mut core = self
                .shared
                .core
                .lock()
                .map_err(|_| BrowserError::internal("browser runtime lock poisoned"))?;
            let Some(tab) = core.find(tab_id).cloned() else {
                return Err(BrowserError::not_found(format!(
                    "browser tab not found: {tab_id}"
                )));
            };
            let snapshot = if focused {
                core.active_tab_id = Some(tab_id.to_string());
                core.last_active.insert(tab_id.to_string(), Instant::now());
                Some(core.snapshot())
            } else {
                None
            };
            (tab, snapshot)
        };
        if let Some(snapshot) = snapshot {
            self.shared.emit(BrowserEvent::StateChanged(snapshot));
        }
        Ok(tab)
    }
}
