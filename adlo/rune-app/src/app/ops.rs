//! Effect executor. All blocking work and all threads live here, never in
//! `view` or the reducer.

use std::sync::Arc;

use adlo_protocol::EventEnvelope;

use crate::app::state::{AppEvent, AppState};
use crate::app::update::{Action, Effect, dispatch, update};
use crate::transport;

#[cfg(not(target_arch = "wasm32"))]
struct BrowserInputJob {
    base: Option<String>,
    tx: std::sync::mpsc::Sender<AppEvent>,
    waker: Option<rune::Waker>,
    effect: Effect,
}

#[cfg(not(target_arch = "wasm32"))]
struct BrowserInputQueue {
    jobs: std::sync::Mutex<std::collections::VecDeque<BrowserInputJob>>,
    ready: std::sync::Condvar,
}

#[cfg(not(target_arch = "wasm32"))]
static BROWSER_INPUT_QUEUE: std::sync::OnceLock<Arc<BrowserInputQueue>> =
    std::sync::OnceLock::new();

#[cfg(not(target_arch = "wasm32"))]
fn is_browser_input_effect(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::BrowserPointerInput(_)
            | Effect::BrowserWheelInput(_)
            | Effect::BrowserKeyInput(_)
            | Effect::BrowserImeInput(_)
            | Effect::BrowserFocusInput(_)
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn browser_input_tab(effect: &Effect) -> Option<&str> {
    match effect {
        Effect::BrowserPointerInput(input) => Some(&input.tab_id),
        Effect::BrowserWheelInput(input) => Some(&input.tab_id),
        Effect::BrowserKeyInput(input) => Some(&input.tab_id),
        Effect::BrowserImeInput(input) => Some(&input.tab_id),
        Effect::BrowserFocusInput(input) => Some(&input.tab_id),
        _ => None,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn pointer_move_tab(effect: &Effect) -> Option<&str> {
    match effect {
        Effect::BrowserPointerInput(input)
            if input.action == adlo_protocol::BrowserPointerAction::Move =>
        {
            Some(&input.tab_id)
        }
        _ => None,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn browser_input_queue() -> Arc<BrowserInputQueue> {
    Arc::clone(BROWSER_INPUT_QUEUE.get_or_init(|| {
        let queue = Arc::new(BrowserInputQueue {
            jobs: std::sync::Mutex::new(std::collections::VecDeque::new()),
            ready: std::sync::Condvar::new(),
        });
        let worker_queue = Arc::clone(&queue);
        let _ = std::thread::Builder::new()
            .name("adlo-browser-input".into())
            .spawn(move || browser_input_worker(worker_queue));
        queue
    }))
}

/// One ordered worker for browser page input: keeps pointer down/up/key/IME
/// order with each other while coalescing queued pointer moves per tab.
#[cfg(not(target_arch = "wasm32"))]
fn browser_input_worker(queue: Arc<BrowserInputQueue>) {
    loop {
        let mut jobs = match queue.jobs.lock() {
            Ok(guard) => guard,
            Err(_) => return,
        };
        while jobs.is_empty() {
            jobs = match queue.ready.wait(jobs) {
                Ok(guard) => guard,
                Err(_) => return,
            };
        }
        let mut job = match jobs.pop_front() {
            Some(job) => job,
            None => continue,
        };
        if let Some(tab) = pointer_move_tab(&job.effect).map(str::to_string) {
            let mut index = 0;
            while index < jobs.len() {
                if jobs[index].base == job.base
                    && browser_input_tab(&jobs[index].effect) == Some(tab.as_str())
                {
                    if pointer_move_tab(&jobs[index].effect).is_some() {
                        if let Some(later) = jobs.remove(index) {
                            job = later;
                        }
                        continue;
                    }
                    break;
                }
                index += 1;
            }
        }
        drop(jobs);
        let actions = transport::perform(job.base.as_deref(), &job.effect);
        if !actions.is_empty() {
            let _ = job.tx.send(AppEvent::Actions(actions));
            if let Some(waker) = &job.waker {
                waker();
            }
        }
    }
}

/// Execute Effects on worker threads and wake `poll` when answers land.
#[cfg(not(target_arch = "wasm32"))]
pub fn execute_async(state: &mut AppState, effects: Vec<Effect>) {
    if effects.is_empty() {
        return;
    }
    let tx = state.tx.clone();
    let waker = state.waker.clone();
    let base = state.base_url.clone();
    let mut input_jobs = Vec::new();
    for effect in effects {
        let tx = tx.clone();
        let waker = waker.clone();
        let base = base.clone();
        if is_browser_input_effect(&effect) {
            input_jobs.push(BrowserInputJob {
                base,
                tx,
                waker,
                effect,
            });
            continue;
        }
        let _ = std::thread::Builder::new()
            .name("adlo-effect".into())
            .spawn(move || {
                let actions = transport::perform(base.as_deref(), &effect);
                let _ = tx.send(AppEvent::Actions(actions));
                if let Some(waker) = &waker {
                    waker();
                }
            });
    }
    if !input_jobs.is_empty() {
        let queue = browser_input_queue();
        if let Ok(mut jobs) = queue.jobs.lock() {
            jobs.extend(input_jobs);
            queue.ready.notify_one();
        }
    }
}

/// wasm has no worker threads in this slice: run the degrade action directly
/// so the shell can show a clear unavailable message.
#[cfg(target_arch = "wasm32")]
pub fn execute_async(state: &mut AppState, effects: Vec<Effect>) {
    let base = state.base_url.clone();
    for effect in effects {
        let actions = transport::perform(base.as_deref(), &effect);
        for action in actions {
            let _ = update(state, action);
        }
    }
}

/// Synchronous executor used only during startup so headless `--tree`/`--snap`
/// renders authoritative health/preferences/environment data on frame 0.
/// Each request is still an Effect and every answer goes through the reducer.
pub fn execute_blocking(state: &mut AppState, effects: Vec<Effect>) {
    let base = state.base_url.clone();
    let mut queue = effects;
    while let Some(effect) = queue.pop() {
        let actions = transport::perform(base.as_deref(), &effect);
        for action in actions {
            let follow = update(state, action);
            queue.extend(follow);
        }
    }
}

/// Bootstrap once from setup: fetch health, preferences and env status before
/// the first frame, then connect the event stream.
pub fn bootstrap(state: &mut AppState) {
    if state.base_url.is_some() {
        execute_blocking(state, vec![Effect::Bootstrap]);
        if matches!(
            state.connection,
            crate::app::state::ConnectionState::Connected(_)
        ) && let Some(base) = state.base_url.clone()
        {
            let connected = transport::probe_events(&base);
            let _ = update(state, Action::WsConnected(connected));
            execute_blocking(
                state,
                vec![
                    Effect::FetchClipboard { silent: false },
                    Effect::FetchSysmon,
                    Effect::FetchWorkspace,
                    Effect::FetchAppInfo,
                ],
            );
            // Startup update check is check-only and asynchronous so it never
            // blocks the first frame; results feed the notification center and
            // the About row.
            dispatch(state, Action::UpdateCheckRequested { manual: false });
        }
    }
    start_event_stream(state);
}

/// Connect `/api/v1/events` once. The transport reconnects on its own.
pub fn start_event_stream(state: &mut AppState) {
    if state.event_stream_started {
        return;
    }
    let Some(base) = state.base_url.clone() else {
        return;
    };
    state.event_stream_started = true;
    let tx = state.tx.clone();
    let waker = state.waker.clone();
    let on_event = {
        let tx = tx.clone();
        let waker = waker.clone();
        move |event: EventEnvelope| {
            let _ = tx.send(AppEvent::Actions(vec![Action::ServerEvent(event)]));
            if let Some(waker) = &waker {
                waker();
            }
        }
    };
    let on_status = move |connected: bool| {
        let _ = tx.send(AppEvent::Actions(vec![Action::WsConnected(connected)]));
        if let Some(waker) = &waker {
            waker();
        }
    };
    transport::start_event_stream(base, on_event, on_status);
}

/// Drain worker answers into the reducer. Returns true only when something
/// changed, so an idle window draws nothing.
pub fn poll(state: &mut AppState) -> bool {
    let events: Vec<AppEvent> = state.rx.try_iter().collect();
    if events.is_empty() {
        return false;
    }
    for event in events {
        let AppEvent::Actions(actions) = event;
        let mut effects = Vec::new();
        for action in actions {
            effects.extend(update(state, action));
        }
        // Follow-up effects (e.g. env refresh after reset) run asynchronously.
        execute_async(state, effects);
    }
    true
}

/// A small helper used by fixture code and tests to keep the waker alive.
pub fn remember_waker(state: &mut AppState, waker: rune::Waker) {
    state.waker = Some(waker);
}

/// Keep `Arc` imported for the wasm-free public surface; no runtime effect.
#[allow(dead_code)]
fn _shared_marker() -> Arc<()> {
    Arc::new(())
}
