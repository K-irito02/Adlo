use adl_ghostty_vt::{
    KeyAction, KeyEncoder, KeyEvent, MouseAction, MouseButton, MouseEncoder, MouseEvent,
    MouseGeometry, PasteSource, RenderState, Screen, SearchStatus, Terminal, Win32Key,
    encode_focus, encode_paste, keys, mods, paste_is_safe,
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
fn parses_text_styles_cursor_and_wide_characters() {
    let mut terminal = Terminal::new(20, 4).expect("terminal");
    let mut render = RenderState::new().expect("render state");
    terminal.write(b"Hello \x1b[1;32mworld\x1b[0m\r\n");
    terminal.write("中a".as_bytes());
    render.update(&mut terminal).expect("update");
    let frame = render.frame(&terminal).expect("frame");

    assert_eq!(frame.cols, 20);
    assert_eq!(frame.rows, 4);
    assert_eq!(row_text(&frame, 0), "Hello world");

    let row0 = frame.rows_data.iter().find(|r| r.y == 0).unwrap();
    assert!(!row0.cells[5].bold());
    assert!(row0.cells[6].bold());
    assert_eq!(row0.cells[6].text, "w");

    let row1 = frame.rows_data.iter().find(|r| r.y == 1).unwrap();
    assert_eq!(row1.cells[0].text, "中");
    assert_eq!(row1.cells[1].text, "");
    assert_eq!(row1.cells[2].text, "a");
    assert_eq!(terminal.cursor_position().unwrap(), (3, 1));
    assert_eq!(terminal.active_screen().unwrap(), Screen::Primary);
}

#[test]
fn resize_reflows_primary_screen_and_alternate_screen_tracks_mode() {
    let mut terminal = Terminal::new(10, 4).expect("terminal");
    let mut render = RenderState::new().expect("render state");
    terminal.write(b"abcdefghij");
    render.update(&mut terminal).expect("update");
    terminal.resize(6, 4, 8, 16).expect("resize");
    render.update(&mut terminal).expect("update");
    let frame = render.frame(&terminal).expect("frame");
    assert_eq!(row_text(&frame, 0), "abcdef");
    assert_eq!(row_text(&frame, 1), "ghij");

    terminal.write(b"\x1b[?1049h");
    assert_eq!(terminal.active_screen().unwrap(), Screen::Alternate);
    terminal.write(b"\x1b[?1049l");
    assert_eq!(terminal.active_screen().unwrap(), Screen::Primary);
}

#[test]
fn selection_and_search_basics_are_exposed() {
    let mut terminal = Terminal::new(20, 4).expect("terminal");
    let mut render = RenderState::new().expect("render state");
    terminal.write(b"alpha beta\r\nalpha gamma\r\n");
    terminal.select_all().expect("select all");
    render.update(&mut terminal).expect("update");
    let frame = render.frame(&terminal).expect("frame");
    assert!(frame.rows_data.iter().any(|row| row.selection.is_some()));
    assert!(frame.rows_data.iter().flat_map(|row| row.cells.iter()).any(|cell| cell.selected));
    terminal.clear_selection().expect("clear");

    let mut search = terminal.search().expect("search");
    search.set_select_scroll(false).expect("scroll policy");
    search.set_needle("alpha").expect("needle");
    search.run().expect("search run");
    assert_eq!(search.total_matches().unwrap(), 2);
    assert_eq!(search.tick().unwrap(), SearchStatus::Complete);
    search.select_next().expect("next");
    let first = search.selected_match().expect("match").expect("some match");
    assert_eq!(first.start.x, 0);
    search.select_next().expect("next second");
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

    assert!(paste_is_safe("hello"));
    assert!(!paste_is_safe("a\nb"));
    assert_eq!(encode_paste("hello", true).unwrap(), b"\x1b[200~hello\x1b[201~");
    assert_eq!(encode_paste("a\nb", false).unwrap(), b"a\rb");

    terminal.write(b"\x1b[?2004h");
    assert!(terminal.paste("hello", PasteSource::Clipboard).unwrap());
    assert_eq!(terminal.take_pty_writes(), b"\x1b[200~hello\x1b[201~");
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
    assert_eq!(terminal.pwd(), "C:\\work");
    assert_eq!(terminal.title(), "Hello title");
    assert!(!terminal.take_pty_writes().is_empty());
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
    let frame = render.frame(&terminal).unwrap();
    assert!(frame.images.iter().any(|image| image.image_id == 7));

    let anim = "\x1b_Ga=T,f=32,i=2,s=1,v=1,q=2;/wAA/w==\x1b\\\
        \x1b_Ga=f,f=32,i=2,s=1,v=1,z=40,q=2;AAD//w==\x1b\\\
        \x1b_Ga=a,i=2,r=1,z=30,q=2\x1b\\\
        \x1b_Ga=a,i=2,s=3,q=2\x1b\\";
    terminal.write(anim.as_bytes());
    let next = terminal.tick_kitty_animations(0).unwrap().expect("playing");
    assert!(next <= 40);
    let before = terminal.kitty_image(2).unwrap().unwrap().generation;
    let _ = terminal.tick_kitty_animations(30).unwrap();
    let after = terminal.kitty_image(2).unwrap().unwrap().generation;
    assert_ne!(before, after);
    terminal.write(b"\x1b_Ga=a,i=2,s=1,q=2\x1b\\");
    assert_eq!(terminal.tick_kitty_animations(100).unwrap(), None);
}
