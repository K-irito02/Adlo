use super::support::*;
use crate::app::scenes;
use crate::app::state::AppState;
use crate::app::update::Action;
use crate::app::update::Effect;
use crate::app::update::update;
use crate::poll_state;
use adlo_protocol::ClipboardKind;

#[test]
fn legacy_leftbar_clipboard_filters_opens_viewer_and_starts_editing() {
    let mut state = AppState::new(None, None);
    scenes::scene_leftbar(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("clipboard-item-clip-4").is_some());
    click(&mut rt, "leftbar-clipboard-search-toggle");
    assert!(rt.state.clipboard.search_open);
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("leftbar-clipboard-search-input")
    );
    press(&mut rt, rune::Key::Text("Alpha".into()));
    assert_eq!(rt.state.clipboard.search.text, "Alpha");
    assert!(rt.find("clipboard-item-clip-1").is_some());
    assert!(rt.find("clipboard-item-clip-4").is_none());

    click(&mut rt, "leftbar-clipboard-search-toggle");
    assert!(!rt.state.clipboard.search_open);
    assert!(rt.find("clipboard-item-clip-4").is_some());
    click(&mut rt, "leftbar-clipboard-filter");
    assert!(rt.find("leftbar-clipboard-filter-menu").is_some());
    click(&mut rt, "clipboard-filter-image");
    assert_eq!(rt.state.clipboard.kind_filter, Some(ClipboardKind::Image));
    assert!(rt.find("clipboard-item-clip-2").is_some());
    assert!(rt.find("clipboard-item-clip-1").is_none());
    click(&mut rt, "clipboard-item-clip-2");
    assert!(rt.find("clipboard-viewer-root").is_some());
    assert!(rt.find("clipboard-viewer-edit").is_none());
    assert_eq!(focused_key(&rt).as_deref(), Some("clipboard-viewer-close"));
    press(&mut rt, rune::Key::Escape);
    assert!(rt.find("clipboard-viewer-root").is_none());
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("clipboard-item-clip-2"),
        "Escape closes the viewer and returns focus to the list row"
    );

    click(&mut rt, "leftbar-clipboard-filter");
    click(&mut rt, "clipboard-filter-all");
    click(&mut rt, "clipboard-item-clip-1");
    click(&mut rt, "clipboard-viewer-edit");
    assert!(rt.find("clipboard-viewer-edit-input").is_some());
    assert_eq!(rt.state.clipboard.edit_id.as_deref(), Some("clip-1"));
}

#[test]
fn legacy_leftbar_sysmon_collapses_persists_and_renders_details() {
    let mut state = AppState::new(None, None);
    scenes::scene_leftbar(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    assert_eq!(rect(&rt, "leftbar-sysmon")[3], 73.0);
    assert!(rt.find("leftbar-sysmon-mini").is_some());
    click(&mut rt, "leftbar-sysmon-toggle");
    assert!(!rt.state.shell.sysmon_collapsed);
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rect(&rt, "leftbar-sysmon")[3], 331.0);
    assert!(rt.find("leftbar-sysmon-details").is_some());
    assert!(rt.find("leftbar-sysmon-processes-section").is_some());
    assert!(!rt.state.shell.snapshot().sysmon_collapsed);
    click(&mut rt, "leftbar-sysmon-toggle");
    assert!(rt.state.shell.sysmon_collapsed);
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find("leftbar-sysmon-mini").is_some());
}

#[test]
fn r1_leftbar_actions_emit_real_backend_effects_only_with_a_server() {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    scenes::scene_leftbar(&mut state);
    assert!(matches!(
        update(&mut state, Action::ClipboardRemove("clip-1".into())).as_slice(),
        [Effect::ClipboardRemove(id)] if id == "clip-1"
    ));
    assert!(matches!(
        update(&mut state, Action::ClipboardWrite("clip-1".into())).as_slice(),
        [Effect::ClipboardWrite(id)] if id == "clip-1"
    ));
    assert!(matches!(
        update(&mut state, Action::ClipboardClearConfirmed).as_slice(),
        [Effect::ClipboardClear]
    ));
    state.clipboard.search_open = true;
    state.clipboard.search.text = "Alpha".into();
    assert!(matches!(
        update(&mut state, Action::ClipboardClearConfirmed).as_slice(),
        [Effect::ClipboardRemove(id)] if id == "clip-1"
    ));
    let effects = update(&mut state, Action::SysmonCollapsedToggle);
    assert!(matches!(
        effects.as_slice(),
        [Effect::PersistUiState(ui_state)]
            if ui_state.shell.as_ref().is_some_and(|shell| shell["sysmonCollapsed"] == false)
    ));
    assert!(matches!(
        update(&mut state, Action::SysmonPoll).as_slice(),
        [Effect::FetchSysmon]
    ));
    state.clipboard.scroll_y = 123.0;
    assert!(matches!(
        update(&mut state, Action::PersistShell).as_slice(),
        [Effect::PersistUiState(ui_state)]
            if ui_state.shell.as_ref().is_some_and(|shell| shell["clipboardScrollY"] == 123.0)
    ));
    state.clipboard.full_images.remove("clip-2");
    assert!(matches!(
        update(&mut state, Action::ClipboardViewerOpen("clip-2".into())).as_slice(),
        [Effect::FetchClipboardImage(id)] if id == "clip-2"
    ));
    let mut offline = AppState::new(None, None);
    scenes::scene_leftbar(&mut offline);
    assert!(update(&mut offline, Action::ClipboardRemove("clip-1".into())).is_empty());
    assert!(update(&mut offline, Action::SysmonPoll).is_empty());
}

#[test]
fn r1_sysmon_poll_schedule_pauses_when_unfocused_or_leftbar_collapsed() {
    let mut state = AppState::new(None, None);
    scenes::scene_leftbar(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    rt.update(|s, tx| {
        poll_state(s, 0.0, tx);
    });
    assert!(rt.state.sysmon.next_due.is_some());
    assert!(rt.state.sysmon.was_active);
    rt.update(|s, tx| {
        s.sysmon.window_focused = false;
        poll_state(s, 0.0, tx);
    });
    assert!(rt.state.sysmon.next_due.is_none());
    assert!(!rt.state.sysmon.was_active);
    rt.update(|s, tx| {
        s.sysmon.window_focused = true;
        s.shell.left_collapsed = true;
        poll_state(s, 0.0, tx);
    });
    assert!(rt.state.sysmon.next_due.is_none());
    rt.update(|s, tx| {
        s.shell.left_collapsed = false;
        poll_state(s, 0.0, tx);
    });
    assert!(rt.state.sysmon.next_due.is_some());
}

#[test]
fn r1_clipboard_image_pixels_load_and_zoom_controls_change_the_view() {
    let mut state = AppState::new(None, None);
    scenes::scene_leftbar(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "clipboard-item-clip-2");
    assert!(rt.find("clipboard-image-viewport").is_some());
    let mut png = Vec::new();
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(40, 30, |x, y| {
        image::Rgb([(x * 4) as u8, (y * 4) as u8, 120])
    }))
    .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
    .unwrap();
    rt.update(|s, _| {
        update(
            s,
            Action::ClipboardThumbLoaded {
                id: "clip-2".into(),
                bytes: png.clone(),
            },
        );
        update(
            s,
            Action::ClipboardImageLoaded {
                id: "clip-2".into(),
                bytes: png.clone(),
            },
        );
    });
    rt.frame(0.0);
    assert!(rt.state.clipboard.thumbnails.contains_key("clip-2"));
    assert!(rt.state.clipboard.full_images.contains_key("clip-2"));
    assert!(rt.find("clipboard-image-viewport").is_some());
    assert!(rt.find("clipboard-image-canvas").is_some());
    click(&mut rt, "clipboard-image-zoom-in");
    assert!((rt.state.clipboard.image_zoom - 1.25).abs() < 0.001);
    click(&mut rt, "clipboard-image-fit");
    assert_eq!(rt.state.clipboard.image_zoom, 1.0);
    click(&mut rt, "clipboard-image-zoom-out");
    assert!((rt.state.clipboard.image_zoom - 0.8).abs() < 0.001);
}

#[test]
fn r1_clipboard_viewer_edit_undo_restores_the_previous_draft() {
    let mut state = AppState::new(None, None);
    scenes::scene_leftbar(&mut state);
    let mut rt = runtime(state, 1280.0, 800.0);
    click(&mut rt, "clipboard-item-clip-1");
    click(&mut rt, "clipboard-viewer-edit");
    assert_eq!(
        focused_key(&rt).as_deref(),
        Some("clipboard-viewer-edit-input")
    );
    let original = rt.state.clipboard.edit_draft.text.clone();
    press(&mut rt, rune::Key::Text("X".into()));
    assert_ne!(rt.state.clipboard.edit_draft.text, original);
    click(&mut rt, "clipboard-viewer-undo");
    assert_eq!(rt.state.clipboard.edit_draft.text, original);
}
