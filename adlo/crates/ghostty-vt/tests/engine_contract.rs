use adl_ghostty_vt::{
    KeyAction, KeyEncoder, KeyEvent, MouseAction, MouseButton, MouseEncoder, MouseEvent,
    MouseGeometry, MouseShape, RenderState, Terminal, Win32Key, encode_focus, encode_paste, keys,
    mods,
};

fn row_text(frame: &adl_ghostty_vt::Frame, row_index: usize) -> String {
    let row = frame.rows_data.iter().find(|r| r.y == row_index as i32).expect("row");
    row.cells
        .iter()
        .map(|cell| if cell.text.is_empty() { " ".to_string() } else { cell.text.clone() })
        .collect::<String>()
        .trim_end()
        .to_string()
}

#[test]
fn tracks_mouse_shape_requests_from_osc22() {
    let mut terminal = Terminal::new(10, 2).expect("terminal");
    // 未收到 OSC 22 时初始值为 text（Ghostty 语义）。
    assert_eq!(terminal.mouse_shape().expect("initial shape"), MouseShape::Text);
    assert_eq!(terminal.mouse_shape().unwrap().css_name(), "text");

    terminal.write(b"\x1b]22;default\x1b\\");
    assert_eq!(terminal.mouse_shape().unwrap(), MouseShape::Default);
    assert_eq!(terminal.mouse_shape().unwrap().css_name(), "default");

    terminal.write(b"\x1b]22;pointer\x07");
    assert_eq!(terminal.mouse_shape().unwrap(), MouseShape::Pointer);

    terminal.write(b"\x1b]22;not-allowed\x1b\\");
    assert_eq!(terminal.mouse_shape().unwrap(), MouseShape::NotAllowed);
    assert_eq!(terminal.mouse_shape().unwrap().css_name(), "not-allowed");

    terminal.write(b"\x1b]22;text\x1b\\");
    assert_eq!(terminal.mouse_shape().unwrap(), MouseShape::Text);
}

#[test]
fn parses_text_styles_cursor_and_wide_characters() {
    let mut terminal = Terminal::new(20, 4).expect("terminal");
    let mut render = RenderState::new().expect("render state");
    terminal.write(b"Hello \x1b[1;32mworld\x1b[0m\r\n");
    terminal.write("中a".as_bytes());
    render.update(&mut terminal).expect("update");
    let frame = render.frame().expect("frame");

    assert_eq!(frame.cols, 20);
    assert_eq!(frame.rows, 4);
    assert_eq!(row_text(&frame, 0), "Hello world");

    let row0 = frame.rows_data.iter().find(|r| r.y == 0).unwrap();
    assert_eq!(row0.cells[5].flags & 1, 0);
    assert_eq!(row0.cells[6].flags & 1, 1);
    assert_eq!(row0.cells[6].text, "w");

    let row1 = frame.rows_data.iter().find(|r| r.y == 1).unwrap();
    assert_eq!(row1.cells[0].text, "中");
    assert_eq!(row1.cells[1].text, "");
    assert_eq!(row1.cells[2].text, "a");
    assert_eq!((frame.cursor.viewport_x, frame.cursor.viewport_y), (3, 1));
}

#[test]
fn resize_reflows_primary_screen_and_alternate_screen_tracks_mode() {
    let mut terminal = Terminal::new(10, 4).expect("terminal");
    let mut render = RenderState::new().expect("render state");
    terminal.write(b"abcdefghij");
    render.update(&mut terminal).expect("update");
    terminal.resize(6, 4, 8, 16).expect("resize");
    render.update(&mut terminal).expect("update");
    let frame = render.frame().expect("frame");
    assert_eq!(row_text(&frame, 0), "abcdef");
    assert_eq!(row_text(&frame, 1), "ghij");

    // alt screen 切换后 resize 仍保留独立渲染输出（不 reflow）。
    terminal.write(b"\x1b[?1049h\x1b[2J\x1b[HALT");
    render.update(&mut terminal).expect("update");
    terminal.resize(8, 4, 8, 16).expect("alt resize");
    render.update(&mut terminal).expect("update");
    let alt = render.frame().expect("alt frame");
    assert_eq!(row_text(&alt, 0), "ALT");
    terminal.write(b"\x1b[?1049l");
    render.update(&mut terminal).expect("update");
    let frame = render.frame().expect("primary frame");
    assert_eq!(row_text(&frame, 0), "abcdefgh");
}

#[test]
fn selection_and_search_basics_are_exposed() {
    let mut terminal = Terminal::new(20, 4).expect("terminal");
    let mut render = RenderState::new().expect("render state");
    terminal.write(b"alpha beta\r\nalpha gamma\r\n");
    terminal.select_all().expect("select all");
    render.update(&mut terminal).expect("update");
    let frame = render.frame().expect("frame");
    assert!(frame.rows_data.iter().any(|row| row.selection.is_some()));
    assert!(frame.rows_data.iter().flat_map(|row| row.cells.iter()).any(|cell| cell.selected));
    terminal.clear_selection().expect("clear");
    render.update(&mut terminal).expect("update");
    let cleared = render.frame().expect("cleared frame");
    assert!(cleared.rows_data.iter().all(|row| row.selection.is_none()));
    assert!(cleared.rows_data.iter().flat_map(|row| row.cells.iter()).all(|cell| !cell.selected));

    let scrollbar: adl_ghostty_vt::Scrollbar = terminal.scrollbar().expect("scrollbar");
    assert_eq!(scrollbar.len, 4);
    let mut search = terminal.search().expect("search");
    search.set_select_scroll(false).expect("scroll policy");
    search.set_needle("alpha").expect("needle");
    search.run().expect("search run");
    assert_eq!(search.total_matches().unwrap(), 2);
    search.select_next().expect("next");
    let first = search.selected_match().expect("match").expect("some match");
    assert_eq!(first.start.x, 0);
    assert_eq!(search.selected_index().unwrap(), Some(0));
    search.select_next().expect("next second");
    assert_eq!(search.selected_index().unwrap(), Some(1));
    assert_eq!(search.selected_match().unwrap().unwrap().start.y, 0);
    search.select_prev().expect("prev");
    assert_eq!(search.selected_index().unwrap(), Some(0));
}

#[test]
fn encodes_keys_legacy_kitty_and_win32_input_modes() {
    let mut terminal = Terminal::new(20, 4).expect("terminal");
    let mut encoder = KeyEncoder::new().expect("key encoder");

    let mut event = KeyEvent::new().expect("key event");
    event.set_action(KeyAction::Press).unwrap();
    event.set_key(keys::C).unwrap();
    event.set_mods(mods::MODS_CTRL).unwrap();
    event.set_unshifted_codepoint('c' as u32).unwrap();

    encoder.sync_from_terminal(&terminal).unwrap();
    assert_eq!(encoder.encode(&event).unwrap(), vec![0x03]);

    terminal.write(b"\x1b[>1u");
    encoder.sync_from_terminal(&terminal).unwrap();
    assert_eq!(encoder.encode(&event).unwrap(), b"\x1b[99;5u");

    let mut win32_encoder = KeyEncoder::new().expect("key encoder");
    win32_encoder.set_win32_input(true).unwrap();
    event
        .set_win32(Win32Key {
            virtual_key: 0x43,
            scan_code: 0x2E,
            extended: false,
            has_unicode_char: true,
            unicode_char: 99,
        })
        .unwrap();
    let encoded = win32_encoder.encode(&event).unwrap();
    assert_eq!(encoded, b"\x1b[67;46;99;1;8;1_");
}

#[test]
fn encodes_mouse_and_focus_and_paste() {
    let mut terminal = Terminal::new(20, 4).expect("terminal");
    terminal.write(b"\x1b[?1000h\x1b[?1006h");
    let mut encoder = MouseEncoder::new().expect("mouse encoder");
    encoder.sync_from_terminal(&terminal).unwrap();
    encoder
        .set_geometry(MouseGeometry {
            screen_width: 800,
            screen_height: 600,
            cell_width: 10,
            cell_height: 20,
            ..MouseGeometry::default()
        })
        .unwrap();
    let mut event = MouseEvent::new().expect("mouse event");
    event.set_action(MouseAction::Press).unwrap();
    event.set_button(Some(MouseButton::Left)).unwrap();
    event.set_position(15.0, 25.0).unwrap();
    assert_eq!(encoder.encode(&event).unwrap(), b"\x1b[<0;2;2M");

    event.set_action(MouseAction::Release).unwrap();
    assert_eq!(encoder.encode(&event).unwrap(), b"\x1b[<0;2;2m");

    assert_eq!(encode_focus(true).unwrap(), b"\x1b[I");
    assert_eq!(encode_focus(false).unwrap(), b"\x1b[O");

    assert_eq!(encode_paste("hello", true).unwrap(), b"\x1b[200~hello\x1b[201~");
    assert_eq!(encode_paste("a\nb", false).unwrap(), b"a\rb");
}

#[test]
fn reports_effects_for_title_pwd_bell_and_pty_replies() {
    let mut terminal = Terminal::new(20, 4).expect("terminal");
    terminal.write(b"\x07");
    terminal.write("\x1b]2;Hello title\x1b\\".as_bytes());
    terminal.write("\x1b]9;9;C:\\work\x07".as_bytes());
    terminal.write(b"\x1b[?7$p");
    let effects = terminal.take_effects();
    assert!(effects.contains(&adl_ghostty_vt::Effect::Bell));
    assert!(effects.contains(&adl_ghostty_vt::Effect::TitleChanged("Hello title".into())));
    assert!(effects.contains(&adl_ghostty_vt::Effect::PwdChanged("C:\\work".into())));
    assert!(!terminal.take_pty_writes().is_empty());
}

#[test]
fn key_event_owns_utf8_text_for_encoding() {
    let terminal = Terminal::new(20, 4).expect("terminal");
    let mut encoder = KeyEncoder::new().expect("key encoder");
    encoder.sync_from_terminal(&terminal).unwrap();
    let mut event = KeyEvent::new().expect("key event");
    event.set_action(KeyAction::Press).unwrap();
    event.set_key(keys::A).unwrap();
    let mut source = String::from("é");
    event.set_utf8(&source).unwrap();
    // 原地改写源字符串（不重新分配）：若封装仍借用 text 指针，编码会读到改写后的 "zz"。
    source.clear();
    source.push_str("zz");
    assert_eq!(encoder.encode(&event).unwrap(), "é".as_bytes());
    event.set_utf8("").unwrap();
    let cleared = encoder.encode(&event).unwrap();
    assert!(!cleared.contains(&0xc3));
}

#[test]
fn mode_enabled_reads_packed_ansi_and_dec_modes() {
    let mut ansi = Terminal::new(20, 4).expect("terminal");
    ansi.write(b"\x1b[4h");
    assert!(ansi.mode_enabled(0x8000 | 4).unwrap());
    assert!(!ansi.mode_enabled(4).unwrap());

    let mut dec = Terminal::new(20, 4).expect("terminal");
    dec.write(b"\x1b[?4h");
    assert!(dec.mode_enabled(4).unwrap());
    assert!(!dec.mode_enabled(0x8000 | 4).unwrap());
}

#[test]
fn composes_multi_codepoint_grapheme_clusters() {
    let mut terminal = Terminal::new(12, 2).expect("terminal");
    let mut render = RenderState::new().expect("render state");
    terminal.write("e\u{301} 中".as_bytes());
    render.update(&mut terminal).expect("update");
    let frame = render.frame().expect("frame");
    let row = frame.rows_data.iter().find(|r| r.y == 0).expect("row");
    assert_eq!(row.cells[0].text, "e\u{301}");
    assert_eq!(row.cells[2].text, "中");
    assert_eq!(row.cells[3].text, "");
}

#[test]
fn parses_recorded_opencode_tui_stream() {
    // 真实 PTY 录制：`opencode --standalone` 启动 TUI 后的原始输出（含标题、备用屏幕、颜色与逐帧重绘）。
    let fixture = include_bytes!("fixtures/opencode_tui_stream.bin");
    let mut terminal = Terminal::new(100, 30).expect("terminal");
    terminal.write(fixture);
    let mut render = RenderState::new().expect("render state");
    render.update(&mut terminal).expect("update");
    let frame = render.frame().expect("frame");
    let effects = terminal.take_effects();
    assert!(effects.contains(&adl_ghostty_vt::Effect::TitleChanged("OpenCode".into())));
    assert!(terminal.mode_enabled(1049).expect("alt screen mode"));
    let rendered = frame
        .rows_data
        .iter()
        .map(|row| row.cells.iter().map(|cell| cell.text.as_str()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(rendered.contains("OpenCode"), "rendered screen:\n{rendered}");
    assert!(rendered.contains("New session"), "rendered screen:\n{rendered}");
}

fn tiny_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer =
            encoder.write_header().expect("png header should be writable for in-memory buffer");
        writer.write_image_data(rgba).expect("png image data should be writable");
    }
    bytes
}

fn base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 3) << 4) | (b1 >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(((b1 & 15) << 2) | (b2 >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 { TABLE[(b2 & 63) as usize] as char } else { '=' });
    }
    out
}

#[test]
fn decodes_kitty_png_and_reads_placement_and_animation() {
    let png = tiny_png(2, 1, &[255, 0, 0, 255, 0, 255, 0, 128]);
    let cmd = format!("\x1b_Ga=T,f=100,i=7,q=2;{}\x1b\\", base64(&png));
    let mut terminal = Terminal::new(20, 4).expect("terminal");
    terminal.resize(20, 4, 10, 20).unwrap();
    terminal.set_kitty_image_storage_limit(Some(16 * 1024 * 1024)).unwrap();
    let initial_storage_generation = terminal.kitty_generation().unwrap();
    terminal.write(cmd.as_bytes());
    assert_ne!(initial_storage_generation, terminal.kitty_generation().unwrap());

    let image = terminal.kitty_image(7).unwrap().expect("stored image");
    assert_eq!((image.width, image.height), (2, 1));
    assert_eq!(image.pixels, vec![255, 0, 0, 255, 0, 255, 0, 128]);

    let mut render = RenderState::new().unwrap();
    render.update(&mut terminal).unwrap();
    let frame = render.frame().unwrap();
    let placement = frame.images.iter().find(|image| image.image_id == 7).expect("placement");
    assert_eq!(placement.kitty_kind, 2, "Kitty fixed placement kind");
    assert_eq!(placement.kitty_placement_id, 0);
    assert_eq!((placement.source_width, placement.source_height), (2, 1));
    assert!(placement.grid_cols >= 1 && placement.grid_rows >= 1);
    assert!(placement.pixel_width > 0 && placement.pixel_height > 0);

    let anim = "\x1b_Ga=T,f=32,i=2,s=1,v=1,q=2;/wAA/w==\x1b\\\
        \x1b_Ga=f,f=32,i=2,s=1,v=1,z=40,q=2;AAD//w==\x1b\\\
        \x1b_Ga=a,i=2,r=1,z=30,q=2\x1b\\\
        \x1b_Ga=a,i=2,s=3,q=2\x1b\\";
    terminal.write(anim.as_bytes());
    let next = terminal.tick_kitty_animations(0).unwrap().expect("playing");
    assert!(next > 0 && next <= 40);
    let before = terminal.kitty_image(2).unwrap().unwrap().generation;
    let _ = terminal.tick_kitty_animations(30).unwrap();
    let after = terminal.kitty_image(2).unwrap().unwrap().generation;
    assert_ne!(before, after);
    terminal.write(b"\x1b_Ga=a,i=2,s=1,q=2\x1b\\");
    assert_eq!(terminal.tick_kitty_animations(100).unwrap(), None);
}

#[test]
fn exposes_virtual_and_relative_kitty_placements() {
    let png = tiny_png(2, 1, &[255, 0, 0, 255, 0, 255, 0, 128]);
    let encoded = base64(&png);

    let mut virtual_terminal = Terminal::new(20, 4).expect("terminal");
    virtual_terminal.resize(20, 4, 10, 20).unwrap();
    virtual_terminal.set_kitty_image_storage_limit(Some(16 * 1024 * 1024)).unwrap();
    virtual_terminal.write(format!("\x1b_Ga=t,f=100,i=7,q=2;{encoded}\x1b\\").as_bytes());
    virtual_terminal.write(b"\x1b_Ga=p,i=7,U=1,q=2,c=2,r=1\x1b\\");
    // Unicode placeholder 单元格：前景色 7 对应 image_id 7；变音符依次编码 row=0 / col=0..1。
    virtual_terminal.write(
        "\x1b[38;5;7m\u{10EEEE}\u{0305}\u{0305}\u{10EEEE}\u{0305}\u{030D}\x1b[39m".as_bytes(),
    );
    let mut virtual_render = RenderState::new().unwrap();
    virtual_render.update(&mut virtual_terminal).unwrap();
    let virtual_frame = virtual_render.frame().unwrap();
    let virtual_placement =
        virtual_frame.images.iter().find(|image| image.kitty_kind == 0).expect("virtual placement");
    assert_eq!(virtual_placement.image_id, 7);
    assert_eq!((virtual_placement.viewport_col, virtual_placement.viewport_row), (0, 0));
    assert_eq!((virtual_placement.grid_cols, virtual_placement.grid_rows), (2, 1));
    assert_eq!(virtual_placement.kitty_placement_id, 0);
    assert_eq!(virtual_placement.z, -1);
    assert_eq!((virtual_placement.source_width, virtual_placement.source_height), (2, 1));
    assert!(virtual_placement.pixel_width > 0 && virtual_placement.pixel_height > 0);

    let mut relative_terminal = Terminal::new(20, 4).expect("terminal");
    relative_terminal.resize(20, 4, 10, 20).unwrap();
    relative_terminal.set_kitty_image_storage_limit(Some(16 * 1024 * 1024)).unwrap();
    relative_terminal.write(format!("\x1b_Ga=T,f=100,i=7,p=1,q=2;{encoded}\x1b\\").as_bytes());
    relative_terminal.write(b"\x1b_Ga=p,i=7,p=2,P=7,Q=1,H=3,V=2,q=2,c=1,r=1\x1b\\");
    let mut relative_render = RenderState::new().unwrap();
    relative_render.update(&mut relative_terminal).unwrap();
    let relative_frame = relative_render.frame().unwrap();
    let relative_placement = relative_frame
        .images
        .iter()
        .find(|image| image.kitty_placement_id == 2)
        .expect("relative placement");
    assert_eq!(relative_placement.kitty_kind, 1);
    assert_eq!(relative_placement.image_id, 7);
    assert_eq!((relative_placement.viewport_col, relative_placement.viewport_row), (3, 2));
    assert_eq!((relative_placement.grid_cols, relative_placement.grid_rows), (1, 1));
    assert_eq!((relative_placement.source_width, relative_placement.source_height), (2, 1));
    assert!(relative_placement.pixel_width > 0 && relative_placement.pixel_height > 0);
}

#[test]
fn routes_osc52_clipboard_errors_and_empty_reads_through_bridge() {
    use std::cell::Cell;
    use std::rc::Rc;

    use adl_ghostty_vt::{ClipboardBridge, ClipboardError};

    let write_calls = Rc::new(Cell::new(0u32));
    let read_calls = Rc::new(Cell::new(0u32));
    let mut terminal = Terminal::new(20, 4).expect("terminal");
    let write_calls_for_bridge = Rc::clone(&write_calls);
    let read_calls_for_bridge = Rc::clone(&read_calls);
    terminal.set_clipboard_bridge(ClipboardBridge::new(
        move |_| {
            write_calls_for_bridge.set(write_calls_for_bridge.get() + 1);
            Err(ClipboardError::Io)
        },
        move || {
            read_calls_for_bridge.set(read_calls_for_bridge.get() + 1);
            Ok(Some(String::new()))
        },
    ));
    terminal.write(b"\x1b]52;c;\x07\x1b]52;c;?\x07");
    assert_eq!(write_calls.get(), 1, "clear request should reach bridge");
    assert_eq!(read_calls.get(), 1, "read request should reach bridge");
    let empty_reply = String::from_utf8_lossy(&terminal.take_pty_writes()).into_owned();
    assert!(
        empty_reply.contains("52;c;"),
        "explicit empty text read should answer on OSC 52 channel, got {empty_reply:?}"
    );
    assert!(!empty_reply.contains("UGFzdGU="), "empty read must not leak stale text");

    // 显式空文本读取返回 Ok(Some(""))，不属于无文本 Ok(None)。
    let read_calls_for_none = Rc::clone(&read_calls);
    terminal.set_clipboard_bridge(ClipboardBridge::new(
        |_| Ok(()),
        move || {
            read_calls_for_none.set(read_calls_for_none.get() + 1);
            Ok(None)
        },
    ));
    terminal.write(b"\x1b]52;c;?\x07");
    assert_eq!(read_calls.get(), 2, "no-text read should reach bridge");
}

#[test]
fn routes_osc52_clipboard_writes_and_reads_through_bridge() {
    use std::cell::RefCell;
    use std::rc::Rc;

    use adl_ghostty_vt::ClipboardBridge;

    let writes = Rc::new(RefCell::new(Vec::<Option<String>>::new()));
    let clipboard = Rc::new(RefCell::new(Some("Paste".to_string())));
    let mut terminal = Terminal::new(20, 4).expect("terminal");
    let writes_for_write = Rc::clone(&writes);
    let clipboard_for_write = Rc::clone(&clipboard);
    let clipboard_for_read = Rc::clone(&clipboard);
    terminal.set_clipboard_bridge(ClipboardBridge::new(
        move |text| {
            writes_for_write.borrow_mut().push(text.map(str::to_string));
            *clipboard_for_write.borrow_mut() = text.map(str::to_string);
            Ok(())
        },
        move || Ok(clipboard_for_read.borrow().clone()),
    ));

    // OSC 52 写：base64("Hello") = SGVsbG8=。
    terminal.write(b"\x1b]52;c;SGVsbG8=\x07");
    // OSC 52 空载荷表示清空剪贴板。
    terminal.write(b"\x1b]52;c;\x07");
    assert_eq!(
        writes.borrow().as_slice(),
        &[Some("Hello".to_string()), None],
        "writes should forward decoded text then clear"
    );

    // OSC 52 读：base64("Paste") = UGFzdGU=。
    *clipboard.borrow_mut() = Some("Paste".to_string());
    let _ = terminal.take_pty_writes();
    terminal.write(b"\x1b]52;c;?\x07");
    let response = String::from_utf8_lossy(&terminal.take_pty_writes()).into_owned();
    assert!(
        response.contains("52;c;UGFzdGU="),
        "OSC 52 read reply should carry base64 clipboard text, got {response:?}"
    );
}
