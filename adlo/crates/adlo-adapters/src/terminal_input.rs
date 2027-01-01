//! Terminal input encoders shared by the PTY adapter routes.
//!
//! Keeps keyboard, paste and mouse reporting byte encoding pure so the screen
//! state (DECCKM, bracketed paste, mouse tracking/encoding modes) can be
//! unit-tested without spawning a PTY.

use adlo_protocol::{
    TerminalKeyAction, TerminalKeyRequest, TerminalMouseAction, TerminalMouseButton,
    TerminalMouseRequest, TerminalWin32Key,
};

/// DEC mouse tracking mode selected by modes 9/1000/1002/1003.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseTrackingMode {
    #[default]
    None,
    /// DECSET 9: X10 compatibility (button press only).
    X10,
    /// DECSET 1000: press and release.
    Normal,
    /// DECSET 1002: press, release and button-drag motion.
    Button,
    /// DECSET 1003: press, release and all motion.
    Any,
}

/// Mouse report encoding selected by modes 1005/1006/1015/1016.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseEncoding {
    /// Classic X10 `CSI M Cb Cx Cy` bytes.
    #[default]
    Default,
    /// DECSET 1005 UTF-8 coordinates.
    Utf8,
    /// DECSET 1006 SGR `CSI < Cb ; Cx ; Cy M/m`.
    Sgr,
    /// DECSET 1015 urxvt `CSI Cb ; Cx ; Cy M`.
    Urxvt,
    /// DECSET 1016 SGR pixel coordinates.
    SgrPixels,
}

/// Terminal mode state relevant to input encoding and snapshots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalModes {
    /// DECSET 1 (DECCKM): application cursor key sequences.
    pub application_cursor: bool,
    /// IRM: insert mode shifts existing cells right.
    pub insert: bool,
    /// DECSET 6 (DECOM): cursor addressing relative to scroll region.
    pub origin: bool,
    /// DECSET 7 (DECAWM): auto-wrap at the right margin.
    pub auto_wrap: bool,
    /// DECSET 2004: bracketed paste.
    pub bracketed_paste: bool,
    /// DECSET 1004: focus reporting.
    pub focus_reporting: bool,
    /// Active mouse tracking mode.
    pub mouse_tracking: MouseTrackingMode,
    /// Active mouse encoding protocol.
    pub mouse_encoding: MouseEncoding,
    /// DECSET 2026: synchronized output.
    pub synchronized_output: bool,
    /// DECSET 9001: win32 input mode.
    pub win32_input: bool,
    /// Kitty keyboard protocol flags (parsed for query replies; legacy
    /// encoding is still used for key events when non-zero).
    pub kitty_flags: u32,
}

impl Default for TerminalModes {
    fn default() -> Self {
        Self {
            application_cursor: false,
            insert: false,
            origin: false,
            auto_wrap: true,
            bracketed_paste: false,
            focus_reporting: false,
            mouse_tracking: MouseTrackingMode::None,
            mouse_encoding: MouseEncoding::Default,
            synchronized_output: false,
            win32_input: false,
            kitty_flags: 0,
        }
    }
}

impl TerminalModes {
    pub fn mouse_tracking_enabled(&self) -> bool {
        self.mouse_tracking != MouseTrackingMode::None
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Modifiers {
    shift: bool,
    alt: bool,
    ctrl: bool,
    super_key: bool,
}

impl Modifiers {
    fn from_names(names: &[String]) -> Self {
        let mut mods = Self::default();
        for raw in names {
            match raw.trim().to_ascii_lowercase().as_str() {
                "ctrl" | "control" => mods.ctrl = true,
                "alt" | "option" => mods.alt = true,
                "shift" => mods.shift = true,
                "super" | "meta" | "cmd" | "command" | "win" => mods.super_key = true,
                _ => {}
            }
        }
        mods
    }

    /// Xterm modifier parameter: 1 + shift(1) + alt(2) + ctrl(4) + super(8).
    fn param(self) -> u8 {
        1 + u8::from(self.shift)
            + 2 * u8::from(self.alt)
            + 4 * u8::from(self.ctrl)
            + 8 * u8::from(self.super_key)
    }
}

fn push_alt_prefix(mods: Modifiers, bytes: &mut Vec<u8>) {
    if mods.alt {
        bytes.push(0x1b);
    }
}

fn canonical_key_name(key: &str) -> String {
    match key.trim().to_ascii_lowercase().as_str() {
        "return" | "enter" => "enter".into(),
        "esc" | "escape" => "escape".into(),
        "backspace" | "bs" => "backspace".into(),
        "tab" => "tab".into(),
        "space" | " " => "space".into(),
        "up" | "arrowup" => "arrowup".into(),
        "down" | "arrowdown" => "arrowdown".into(),
        "left" | "arrowleft" => "arrowleft".into(),
        "right" | "arrowright" => "arrowright".into(),
        "insert" | "ins" => "insert".into(),
        "delete" | "del" => "delete".into(),
        "home" => "home".into(),
        "end" => "end".into(),
        "pageup" | "pgup" => "pageup".into(),
        "pagedown" | "pgdn" => "pagedown".into(),
        other => other.into(),
    }
}

fn ctrl_byte(ch: char) -> Option<u8> {
    let upper = ch.to_ascii_uppercase() as u32;
    match upper {
        0x40..=0x5f => Some((upper - 0x40) as u8),
        _ => None,
    }
}

fn encode_csi_final(prefix: &str, params: &str, final_char: char) -> Vec<u8> {
    let body = if params.is_empty() {
        format!("\x1b[{prefix}{final_char}")
    } else {
        format!("\x1b[{prefix}{params}{final_char}")
    };
    body.into_bytes()
}

fn encode_cursor_key(final_char: char, mods: Modifiers, application_cursor: bool) -> Vec<u8> {
    let param = mods.param();
    if param > 1 {
        encode_csi_final("", &format!("1;{param}"), final_char)
    } else if application_cursor {
        format!("\x1bO{final_char}").into_bytes()
    } else {
        encode_csi_final("", "", final_char)
    }
}

fn encode_tilde_key(code: u16, mods: Modifiers) -> Vec<u8> {
    let param = mods.param();
    if param > 1 {
        encode_csi_final("", &format!("{code};{param}"), '~')
    } else {
        encode_csi_final("", &code.to_string(), '~')
    }
}

fn encode_function_key(number: u32, mods: Modifiers) -> Result<Vec<u8>, String> {
    let param = mods.param();
    match number {
        1..=4 => {
            let final_char = (b'P' + (number as u8 - 1)) as char;
            if param > 1 {
                Ok(encode_csi_final("", &format!("1;{param}"), final_char))
            } else {
                Ok(format!("\x1bO{final_char}").into_bytes())
            }
        }
        5..=24 => {
            let code = match number {
                5 => 15,
                6 => 17,
                7 => 18,
                8 => 19,
                9 => 20,
                10 => 21,
                11 => 23,
                12 => 24,
                13 => 25,
                14 => 26,
                15 => 28,
                16 => 29,
                17 => 31,
                18 => 32,
                19 => 33,
                20 => 34,
                _ => return Err(format!("invalid key: unsupported function key f{number}")),
            };
            Ok(encode_tilde_key(code, mods))
        }
        other => Err(format!("invalid key: unsupported function key f{other}")),
    }
}

fn encode_win32_key(
    win32: &TerminalWin32Key,
    action: TerminalKeyAction,
    mods: Modifiers,
) -> Vec<u8> {
    let mut control_state: u32 = 0;
    if mods.alt {
        control_state |= 0x0002; // LEFT_ALT_PRESSED
    }
    if mods.ctrl {
        control_state |= 0x0008; // LEFT_CTRL_PRESSED
    }
    if mods.shift {
        control_state |= 0x0010; // SHIFT_PRESSED
    }
    if win32.extended {
        control_state |= 0x0100; // ENHANCED_KEY
    }
    let unicode = if win32.has_unicode_char {
        win32.unicode_char
    } else {
        0
    };
    let key_down = u8::from(action != TerminalKeyAction::Release);
    let repeat_count = if action == TerminalKeyAction::Repeat {
        2
    } else {
        1
    };
    format!(
        "\x1b[{};{};{};{};{};{}_",
        win32.virtual_key, win32.scan_code, unicode, key_down, control_state, repeat_count
    )
    .into_bytes()
}

/// Encode a terminal key request into PTY bytes.
///
/// `modes` supplies DECCKM application cursor mode and win32 input mode. The
/// encoder handles printable text, Ctrl letter control bytes, Alt ESC prefix,
/// Enter/Backspace/Tab/Escape, cursor/navigation keys, and F1-F24.
pub fn encode_terminal_key(
    request: &TerminalKeyRequest,
    modes: &TerminalModes,
) -> Result<Vec<u8>, String> {
    let mods = Modifiers::from_names(&request.modifiers);
    let action = if request.action == TerminalKeyAction::Press && request.repeat {
        TerminalKeyAction::Repeat
    } else {
        request.action
    };

    if modes.win32_input
        && let Some(win32) = request.win32
    {
        return Ok(encode_win32_key(&win32, action, mods));
    }

    if action == TerminalKeyAction::Release {
        return Ok(Vec::new());
    }

    if request.key.is_empty() {
        return Err("invalid key: key name is empty".into());
    }
    let canonical = canonical_key_name(&request.key);

    if let Some(rest) = canonical.strip_prefix('f')
        && !rest.is_empty()
        && rest.chars().all(|ch| ch.is_ascii_digit())
    {
        let number: u32 = rest
            .parse()
            .map_err(|_| format!("invalid key: bad function key {}", request.key))?;
        return encode_function_key(number, mods);
    }

    let mut out = Vec::new();
    match canonical.as_str() {
        "enter" => {
            push_alt_prefix(mods, &mut out);
            out.push(b'\r');
            Ok(out)
        }
        "tab" => {
            if mods.shift && !mods.ctrl && !mods.alt {
                Ok(b"\x1b[Z".to_vec())
            } else {
                push_alt_prefix(mods, &mut out);
                out.push(b'\t');
                Ok(out)
            }
        }
        "backspace" => {
            push_alt_prefix(mods, &mut out);
            out.push(if mods.ctrl { 0x08 } else { 0x7f });
            Ok(out)
        }
        "escape" => {
            push_alt_prefix(mods, &mut out);
            out.push(0x1b);
            Ok(out)
        }
        "space" => {
            if mods.ctrl {
                push_alt_prefix(mods, &mut out);
                out.push(0x00);
                return Ok(out);
            }
            if let Some(text) = request.text.as_deref().filter(|text| !text.is_empty()) {
                push_alt_prefix(mods, &mut out);
                out.extend_from_slice(text.as_bytes());
                return Ok(out);
            }
            push_alt_prefix(mods, &mut out);
            out.push(b' ');
            Ok(out)
        }
        "arrowup" => Ok(encode_cursor_key('A', mods, modes.application_cursor)),
        "arrowdown" => Ok(encode_cursor_key('B', mods, modes.application_cursor)),
        "arrowright" => Ok(encode_cursor_key('C', mods, modes.application_cursor)),
        "arrowleft" => Ok(encode_cursor_key('D', mods, modes.application_cursor)),
        "home" => Ok(encode_cursor_key('H', mods, modes.application_cursor)),
        "end" => Ok(encode_cursor_key('F', mods, modes.application_cursor)),
        "insert" => Ok(encode_tilde_key(2, mods)),
        "delete" => Ok(encode_tilde_key(3, mods)),
        "pageup" => Ok(encode_tilde_key(5, mods)),
        "pagedown" => Ok(encode_tilde_key(6, mods)),
        _ => {
            // Printable / text-bearing key.
            if mods.ctrl {
                let base = request
                    .key
                    .chars()
                    .next()
                    .filter(|_| request.key.chars().count() == 1)
                    .or_else(|| request.unshifted_codepoint.and_then(char::from_u32));
                if let Some(control) = base.and_then(ctrl_byte) {
                    push_alt_prefix(mods, &mut out);
                    out.push(control);
                    return Ok(out);
                }
            }
            let text = request
                .text
                .as_deref()
                .filter(|text| !text.is_empty())
                .map(ToOwned::to_owned)
                .or_else(|| {
                    let mut chars = request.key.chars();
                    match (chars.next(), chars.next()) {
                        (Some(ch), None) => {
                            if mods.shift && ch.is_ascii_lowercase() {
                                Some(ch.to_ascii_uppercase().to_string())
                            } else {
                                Some(ch.to_string())
                            }
                        }
                        _ => request
                            .unshifted_codepoint
                            .and_then(char::from_u32)
                            .map(|ch| {
                                if mods.shift && ch.is_ascii_lowercase() {
                                    ch.to_ascii_uppercase().to_string()
                                } else {
                                    ch.to_string()
                                }
                            }),
                    }
                })
                .ok_or_else(|| format!("invalid key: unsupported key {}", request.key))?;
            push_alt_prefix(mods, &mut out);
            out.extend_from_slice(text.as_bytes());
            Ok(out)
        }
    }
}

/// Encode pasted text for the PTY.
///
/// NUL, DEL and non-whitespace C0/C1 controls are stripped (ESC cannot leak
/// control sequences). Newlines are converted to carriage returns unless
/// bracketed paste framing is active.
/// Encode a DEC mode 1004 focus report. Returns an empty vec while focus
/// reporting is disabled so callers can dispatch unconditionally.
pub fn encode_terminal_focus(focused: bool, modes: &TerminalModes) -> Vec<u8> {
    if !modes.focus_reporting {
        return Vec::new();
    }
    if focused {
        b"\x1b[I".to_vec()
    } else {
        b"\x1b[O".to_vec()
    }
}

pub fn encode_terminal_paste(text: &str, bracketed: bool) -> Vec<u8> {
    let mut cleaned = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\0' | '\u{7f}' => {}
            '\n' => cleaned.push(if bracketed { '\n' } else { '\r' }),
            '\r' => cleaned.push('\r'),
            '\t' => cleaned.push('\t'),
            ch if (ch as u32) < 0x20 => {}
            ch if ('\u{80}'..='\u{9f}').contains(&ch) => {}
            ch => cleaned.push(ch),
        }
    }
    if bracketed {
        let mut out = Vec::with_capacity(cleaned.len() + 12);
        out.extend_from_slice(b"\x1b[200~");
        out.extend_from_slice(cleaned.as_bytes());
        out.extend_from_slice(b"\x1b[201~");
        out
    } else {
        cleaned.into_bytes()
    }
}

fn mouse_button_code(button: TerminalMouseButton) -> u32 {
    match button {
        TerminalMouseButton::Left => 0,
        TerminalMouseButton::Middle => 1,
        TerminalMouseButton::Right => 2,
        TerminalMouseButton::Four => 64,
        TerminalMouseButton::Five => 65,
        TerminalMouseButton::Six => 66,
        TerminalMouseButton::Seven => 67,
        TerminalMouseButton::Eight => 128,
        TerminalMouseButton::Nine => 129,
        TerminalMouseButton::Ten => 130,
        TerminalMouseButton::Eleven => 131,
    }
}

fn is_wheel(button: TerminalMouseButton) -> bool {
    matches!(
        button,
        TerminalMouseButton::Four
            | TerminalMouseButton::Five
            | TerminalMouseButton::Six
            | TerminalMouseButton::Seven
    )
}

struct MousePosition {
    col0: u32,
    row0: u32,
    pixel0_x: u32,
    pixel0_y: u32,
}

fn mouse_position(request: &TerminalMouseRequest) -> MousePosition {
    let geometry = request.geometry.clone().unwrap_or_default();
    let cell_width = if geometry.cell_width.is_finite() && geometry.cell_width > 0.0 {
        geometry.cell_width
    } else {
        8.0
    };
    let cell_height = if geometry.cell_height.is_finite() && geometry.cell_height > 0.0 {
        geometry.cell_height
    } else {
        16.0
    };
    let padding_left = if geometry.padding_left.is_finite() && geometry.padding_left > 0.0 {
        geometry.padding_left
    } else {
        0.0
    };
    let padding_top = if geometry.padding_top.is_finite() && geometry.padding_top > 0.0 {
        geometry.padding_top
    } else {
        0.0
    };
    let x = request.x.unwrap_or(0.0).max(0.0);
    let y = request.y.unwrap_or(0.0).max(0.0);
    let col0 = request.col.unwrap_or_else(|| {
        ((f64::from(x) - padding_left) / cell_width)
            .floor()
            .max(0.0) as u32
    });
    let row0 = request.row.unwrap_or_else(|| {
        ((f64::from(y) - padding_top) / cell_height)
            .floor()
            .max(0.0) as u32
    });
    let pixel0_x = request.pixel_x.unwrap_or_else(|| x.max(0.0).floor() as u32);
    let pixel0_y = request.pixel_y.unwrap_or_else(|| y.max(0.0).floor() as u32);
    MousePosition {
        col0,
        row0,
        pixel0_x,
        pixel0_y,
    }
}

fn mouse_modifier_bits(mods: Modifiers) -> u32 {
    let mut bits = 0;
    if mods.shift {
        bits |= 4;
    }
    if mods.alt {
        bits |= 8;
    }
    if mods.ctrl {
        bits |= 16;
    }
    bits
}

fn encode_utf8_value(value: u32) -> Vec<u8> {
    char::from_u32(value)
        .unwrap_or('\u{fffd}')
        .to_string()
        .into_bytes()
}

/// Encode a mouse report for the active tracking/encoding modes.
///
/// Returns an empty byte vector when tracking is off or the action is not
/// reported by the active tracking mode (e.g. motion in mode 1000).
pub fn encode_terminal_mouse(request: &TerminalMouseRequest, modes: &TerminalModes) -> Vec<u8> {
    let tracking = modes.mouse_tracking;
    if tracking == MouseTrackingMode::None {
        return Vec::new();
    }
    let mods = Modifiers::from_names(&request.modifiers);
    let button = request.button;
    let action = request.action;
    let wheel = button.is_some_and(is_wheel);

    match action {
        TerminalMouseAction::Press => {}
        TerminalMouseAction::Release => {
            if tracking == MouseTrackingMode::X10 {
                return Vec::new();
            }
        }
        TerminalMouseAction::Motion => match tracking {
            MouseTrackingMode::Any => {}
            MouseTrackingMode::Button => {
                if button.is_none() {
                    return Vec::new();
                }
            }
            MouseTrackingMode::Normal | MouseTrackingMode::X10 | MouseTrackingMode::None => {
                return Vec::new();
            }
        },
    }
    if wheel && tracking == MouseTrackingMode::X10 {
        return Vec::new();
    }

    let position = mouse_position(request);
    let mod_bits = mouse_modifier_bits(mods);
    let mut code = match button {
        Some(button) => mouse_button_code(button),
        None => 3,
    };
    if action == TerminalMouseAction::Motion {
        code = match button {
            Some(button) => mouse_button_code(button) | 32,
            None => 3 | 32,
        };
    }
    if action == TerminalMouseAction::Release {
        // Classic protocols report release as button 3; SGR keeps the
        // releasing button code. Normalize below per protocol.
        code = 3;
    }

    match modes.mouse_encoding {
        MouseEncoding::Sgr | MouseEncoding::SgrPixels => {
            let release_button = if action == TerminalMouseAction::Release {
                button.map(mouse_button_code).unwrap_or(3)
            } else {
                code
            };
            let cb = release_button | mod_bits;
            let (x, y) = if modes.mouse_encoding == MouseEncoding::SgrPixels {
                (
                    position.pixel0_x.saturating_add(1),
                    position.pixel0_y.saturating_add(1),
                )
            } else {
                (
                    position.col0.saturating_add(1),
                    position.row0.saturating_add(1),
                )
            };
            let final_char = if action == TerminalMouseAction::Release {
                'm'
            } else {
                'M'
            };
            format!("\x1b[<{cb};{x};{y}{final_char}").into_bytes()
        }
        MouseEncoding::Urxvt => {
            let cb = 32 + code + mod_bits;
            let x = position.col0.saturating_add(1);
            let y = position.row0.saturating_add(1);
            format!("\x1b[{cb};{x};{y}M").into_bytes()
        }
        MouseEncoding::Default | MouseEncoding::Utf8 => {
            let cb = 32 + code + mod_bits;
            let raw_x = position.col0.saturating_add(1).max(1);
            let raw_y = position.row0.saturating_add(1).max(1);
            if modes.mouse_encoding == MouseEncoding::Utf8 {
                let mut out = b"\x1b[M".to_vec();
                out.extend_from_slice(&encode_utf8_value(cb));
                out.extend_from_slice(&encode_utf8_value(32 + raw_x));
                out.extend_from_slice(&encode_utf8_value(32 + raw_y));
                out
            } else {
                let x = raw_x.min(223);
                let y = raw_y.min(223);
                vec![
                    0x1b,
                    b'[',
                    b'M',
                    cb.min(255) as u8,
                    (32 + x).min(255) as u8,
                    (32 + y).min(255) as u8,
                ]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use adlo_protocol::TerminalMouseGeometry;

    fn key(name: &str) -> TerminalKeyRequest {
        TerminalKeyRequest {
            session_id: "s1".into(),
            key: name.into(),
            ..Default::default()
        }
    }

    fn with_mods(mut request: TerminalKeyRequest, mods: &[&str]) -> TerminalKeyRequest {
        request.modifiers = mods.iter().map(|value| (*value).to_string()).collect();
        request
    }

    #[test]
    fn encodes_printable_ctrl_alt_and_editing_keys() {
        let modes = TerminalModes::default();
        assert_eq!(
            encode_terminal_key(&key("a"), &modes).unwrap(),
            b"a".to_vec()
        );

        let mut upper = key("a");
        upper.text = Some("A".into());
        assert_eq!(encode_terminal_key(&upper, &modes).unwrap(), b"A".to_vec());

        let ctrl_c = with_mods(key("c"), &["ctrl"]);
        assert_eq!(encode_terminal_key(&ctrl_c, &modes).unwrap(), vec![0x03]);
        let ctrl_alt_c = with_mods(key("c"), &["ctrl", "alt"]);
        assert_eq!(
            encode_terminal_key(&ctrl_alt_c, &modes).unwrap(),
            vec![0x1b, 0x03]
        );
        let alt_x = with_mods(key("x"), &["alt"]);
        assert_eq!(
            encode_terminal_key(&alt_x, &modes).unwrap(),
            b"\x1bx".to_vec()
        );
        let ctrl_space = with_mods(key("space"), &["ctrl"]);
        assert_eq!(
            encode_terminal_key(&ctrl_space, &modes).unwrap(),
            vec![0x00]
        );

        assert_eq!(
            encode_terminal_key(&key("enter"), &modes).unwrap(),
            b"\r".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&key("backspace"), &modes).unwrap(),
            vec![0x7f]
        );
        assert_eq!(
            encode_terminal_key(&key("escape"), &modes).unwrap(),
            vec![0x1b]
        );
        assert_eq!(
            encode_terminal_key(&key("tab"), &modes).unwrap(),
            b"\t".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&with_mods(key("tab"), &["shift"]), &modes).unwrap(),
            b"\x1b[Z".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&key("space"), &modes).unwrap(),
            b" ".to_vec()
        );
    }

    #[test]
    fn encodes_cursor_navigation_function_keys_and_decckm() {
        let legacy = TerminalModes::default();
        let app = TerminalModes {
            application_cursor: true,
            ..Default::default()
        };
        assert_eq!(
            encode_terminal_key(&key("arrowup"), &legacy).unwrap(),
            b"\x1b[A".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&key("arrowup"), &app).unwrap(),
            b"\x1bOA".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&key("arrowleft"), &app).unwrap(),
            b"\x1bOD".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&key("home"), &app).unwrap(),
            b"\x1bOH".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&key("end"), &legacy).unwrap(),
            b"\x1b[F".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&with_mods(key("arrowdown"), &["ctrl"]), &legacy).unwrap(),
            b"\x1b[1;5B".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&with_mods(key("arrowright"), &["shift", "alt"]), &app).unwrap(),
            b"\x1b[1;4C".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&key("insert"), &legacy).unwrap(),
            b"\x1b[2~".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&key("delete"), &legacy).unwrap(),
            b"\x1b[3~".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&key("pageup"), &legacy).unwrap(),
            b"\x1b[5~".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&key("pagedown"), &legacy).unwrap(),
            b"\x1b[6~".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&key("f1"), &legacy).unwrap(),
            b"\x1bOP".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&key("f4"), &legacy).unwrap(),
            b"\x1bOS".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&key("f5"), &legacy).unwrap(),
            b"\x1b[15~".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&key("f12"), &legacy).unwrap(),
            b"\x1b[24~".to_vec()
        );
        assert_eq!(
            encode_terminal_key(&with_mods(key("f5"), &["ctrl"]), &legacy).unwrap(),
            b"\x1b[15;5~".to_vec()
        );
        assert_eq!(
            encode_terminal_key(
                &TerminalKeyRequest {
                    action: TerminalKeyAction::Release,
                    ..key("arrowup")
                },
                &legacy
            )
            .unwrap(),
            Vec::<u8>::new()
        );
        assert!(encode_terminal_key(&key("notakey"), &legacy).is_err());
    }

    #[test]
    fn encodes_win32_input_mode_records_when_enabled() {
        let modes = TerminalModes {
            win32_input: true,
            ..Default::default()
        };
        let mut request = with_mods(key("a"), &["ctrl", "shift"]);
        request.win32 = Some(TerminalWin32Key {
            virtual_key: 65,
            scan_code: 30,
            extended: false,
            has_unicode_char: true,
            unicode_char: 65,
        });
        let encoded = encode_terminal_key(&request, &modes).unwrap();
        assert_eq!(String::from_utf8(encoded).unwrap(), "\x1b[65;30;65;1;24;1_");
        request.action = TerminalKeyAction::Release;
        let release = encode_terminal_key(&request, &modes).unwrap();
        assert_eq!(String::from_utf8(release).unwrap(), "\x1b[65;30;65;0;24;1_");
        // Without win32 input mode the regular Ctrl+Shift+A encoding is used.
        let legacy = encode_terminal_key(&request, &TerminalModes::default()).unwrap();
        assert!(legacy.is_empty());
    }

    #[test]
    fn paste_strips_controls_converts_newlines_and_wraps_when_bracketed() {
        assert_eq!(
            encode_terminal_paste("hello", true),
            b"\x1b[200~hello\x1b[201~"
        );
        assert_eq!(encode_terminal_paste("hello", false), b"hello");
        assert_eq!(encode_terminal_paste("a\nb", false), b"a\rb".to_vec());
        assert_eq!(
            encode_terminal_paste("a\nb", true),
            b"\x1b[200~a\nb\x1b[201~".to_vec()
        );
        assert_eq!(
            encode_terminal_paste("a\u{0}b\u{1b}[201~c\u{7}\td", false),
            b"ab[201~c\td".to_vec()
        );
        assert_eq!(encode_terminal_paste("a\r\nb", false), b"a\r\rb".to_vec());
    }

    #[test]
    fn encodes_mouse_reports_for_tracking_modes_and_encodings() {
        let mut modes = TerminalModes {
            mouse_tracking: MouseTrackingMode::Normal,
            ..Default::default()
        };
        let mut press = TerminalMouseRequest {
            session_id: "s1".into(),
            action: TerminalMouseAction::Press,
            button: Some(TerminalMouseButton::Left),
            col: Some(3),
            row: Some(2),
            ..Default::default()
        };

        // Classic X10 byte encoding: CSI M (32+button) (32+1-based x) (32+1-based y).
        assert_eq!(
            encode_terminal_mouse(&press, &modes),
            vec![0x1b, b'[', b'M', 32, 36, 35]
        );
        press.modifiers = vec!["shift".into()];
        assert_eq!(
            encode_terminal_mouse(&press, &modes),
            vec![0x1b, b'[', b'M', 36, 36, 35]
        );
        press.modifiers.clear();

        // SGR encoding keeps the button code and uses M for press / m for release.
        modes.mouse_encoding = MouseEncoding::Sgr;
        assert_eq!(
            encode_terminal_mouse(&press, &modes),
            b"\x1b[<0;4;3M".to_vec()
        );
        press.action = TerminalMouseAction::Release;
        assert_eq!(
            encode_terminal_mouse(&press, &modes),
            b"\x1b[<0;4;3m".to_vec()
        );

        // Urxvt format carries coordinates after a semicolon list with M.
        modes.mouse_encoding = MouseEncoding::Urxvt;
        press.action = TerminalMouseAction::Press;
        assert_eq!(
            encode_terminal_mouse(&press, &modes),
            b"\x1b[32;4;3M".to_vec()
        );

        // UTF-8 mode encodes codepoints above 223 without truncation.
        modes.mouse_encoding = MouseEncoding::Utf8;
        press.col = Some(300);
        press.row = Some(1);
        let bytes = encode_terminal_mouse(&press, &modes);
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.starts_with("\x1b[M"));
        assert!(text.chars().nth(3).unwrap() as u32 == 32);
        assert!(text.chars().nth(4).unwrap() as u32 == 333);

        // SGR pixel mode uses pixel coordinates.
        modes.mouse_encoding = MouseEncoding::SgrPixels;
        let pixel = TerminalMouseRequest {
            session_id: "s1".into(),
            action: TerminalMouseAction::Press,
            button: Some(TerminalMouseButton::Left),
            pixel_x: Some(15),
            pixel_y: Some(23),
            ..Default::default()
        };
        assert_eq!(
            encode_terminal_mouse(&pixel, &modes),
            b"\x1b[<0;16;24M".to_vec()
        );

        // Derive cell from pixel geometry when col/row are omitted.
        modes.mouse_encoding = MouseEncoding::Sgr;
        let derived = TerminalMouseRequest {
            session_id: "s1".into(),
            action: TerminalMouseAction::Press,
            button: Some(TerminalMouseButton::Right),
            x: Some(23.0),
            y: Some(17.0),
            geometry: Some(TerminalMouseGeometry {
                cell_width: 8.0,
                cell_height: 16.0,
                padding_left: 4.0,
                padding_top: 0.0,
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(
            encode_terminal_mouse(&derived, &modes),
            b"\x1b[<2;3;2M".to_vec()
        );

        // Motion is only reported in button/any tracking; wheel maps to 64/65.
        let motion = TerminalMouseRequest {
            session_id: "s1".into(),
            action: TerminalMouseAction::Motion,
            button: None,
            col: Some(0),
            row: Some(0),
            ..Default::default()
        };
        modes.mouse_tracking = MouseTrackingMode::Normal;
        assert!(encode_terminal_mouse(&motion, &modes).is_empty());
        modes.mouse_tracking = MouseTrackingMode::Any;
        assert_eq!(
            encode_terminal_mouse(&motion, &modes),
            b"\x1b[<35;1;1M".to_vec()
        );
        let wheel = TerminalMouseRequest {
            session_id: "s1".into(),
            action: TerminalMouseAction::Press,
            button: Some(TerminalMouseButton::Four),
            col: Some(0),
            row: Some(0),
            ..Default::default()
        };
        assert_eq!(
            encode_terminal_mouse(&wheel, &modes),
            b"\x1b[<64;1;1M".to_vec()
        );
        modes.mouse_tracking = MouseTrackingMode::X10;
        assert!(
            encode_terminal_mouse(
                &TerminalMouseRequest {
                    action: TerminalMouseAction::Release,
                    button: Some(TerminalMouseButton::Left),
                    ..press.clone()
                },
                &modes
            )
            .is_empty()
        );
        modes.mouse_tracking = MouseTrackingMode::None;
        assert!(encode_terminal_mouse(&press, &modes).is_empty());
    }
    #[test]
    fn focus_reporting_only_emits_when_dec_1004_is_enabled() {
        let mut modes = TerminalModes::default();
        assert!(encode_terminal_focus(true, &modes).is_empty());
        assert!(encode_terminal_focus(false, &modes).is_empty());
        modes.focus_reporting = true;
        assert_eq!(encode_terminal_focus(true, &modes), b"\x1b[I".to_vec());
        assert_eq!(encode_terminal_focus(false, &modes), b"\x1b[O".to_vec());
    }
}
