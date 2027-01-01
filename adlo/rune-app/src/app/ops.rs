//! Effect executor. All blocking work and all threads live here, never in
//! `view` or the reducer.

use std::sync::Arc;

use adlo_protocol::EventEnvelope;

use crate::app::state::{AppEvent, AppState};
use crate::app::update::{Action, Effect, update};
use crate::transport;

/// Execute Effects on worker threads and wake `poll` when answers land.
#[cfg(not(target_arch = "wasm32"))]
pub fn execute_async(state: &mut AppState, effects: Vec<Effect>) {
    if effects.is_empty() {
        return;
    }
    let tx = state.tx.clone();
    let waker = state.waker.clone();
    let base = state.base_url.clone();
    for effect in effects {
        let tx = tx.clone();
        let waker = waker.clone();
        let base = base.clone();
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
