//! CEF key-event and clipboard script helpers shared by the CEF runtime.

#![allow(dead_code)]

use cef::sys;

pub(crate) fn key_event_fields(text: Option<&str>, named: Option<&str>) -> (i32, u16) {
    let code = named.map(named_key_code).unwrap_or(0);
    let character = text
        .and_then(|value| value.encode_utf16().next())
        .or_else(|| (code == 32).then_some(b' ' as u16))
        .unwrap_or(0);
    (code, character)
}

pub(crate) fn key_events(
    down: bool,
    text: Option<&str>,
    named: Option<&str>,
    mods: u8,
) -> (cef::KeyEvent, Option<cef::KeyEvent>) {
    let (mut windows_code, character) = key_event_fields(text, named);
    let modifiers = cef_mods(mods);
    if !down {
        let event = cef::KeyEvent {
            type_: sys::cef_key_event_type_t::KEYEVENT_KEYUP.into(),
            modifiers,
            windows_key_code: windows_code,
            native_key_code: windows_code,
            character,
            unmodified_character: character,
            ..Default::default()
        };
        return (event, None);
    }
    if named.is_none() && text.is_some() && character != 0 {
        // Printable text arrives as a character event; a RAWKEYDOWN with
        // windows_key_code 0 is ignored by Chromium's editing commands.
        windows_code = i32::from(character);
        let event = cef::KeyEvent {
            type_: sys::cef_key_event_type_t::KEYEVENT_CHAR.into(),
            modifiers,
            windows_key_code: windows_code,
            native_key_code: windows_code,
            character,
            unmodified_character: character,
            ..Default::default()
        };
        return (event, None);
    }
    let event = cef::KeyEvent {
        type_: sys::cef_key_event_type_t::KEYEVENT_RAWKEYDOWN.into(),
        modifiers,
        windows_key_code: windows_code,
        native_key_code: windows_code,
        character,
        unmodified_character: character,
        ..Default::default()
    };
    let char_event = (text.is_some() && character != 0).then(|| cef::KeyEvent {
        type_: sys::cef_key_event_type_t::KEYEVENT_CHAR.into(),
        modifiers,
        windows_key_code: windows_code,
        native_key_code: windows_code,
        character,
        unmodified_character: character,
        ..Default::default()
    });
    (event, char_event)
}

pub(crate) fn key_sequence(
    down: bool,
    text: Option<&str>,
    named: Option<&str>,
    mods: u8,
) -> Vec<cef::KeyEvent> {
    let (main, char_event) = key_events(down, text, named, mods);
    let mut events = vec![main];
    if let Some(char_event) = char_event {
        events.push(char_event);
    }
    events
}

pub(crate) fn named_key_code(named: &str) -> i32 {
    match named.to_ascii_lowercase().as_str() {
        "backspace" => 8,
        "tab" => 9,
        "enter" | "return" => 13,
        "escape" | "esc" => 27,
        "space" => 32,
        "pageup" => 33,
        "pagedown" => 34,
        "end" => 35,
        "home" => 36,
        "arrowleft" | "left" => 37,
        "arrowup" | "up" => 38,
        "arrowright" | "right" => 39,
        "arrowdown" | "down" => 40,
        "delete" => 46,
        other if other.len() == 1 => {
            let ch = other.chars().next().unwrap_or('\0');
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_uppercase() as i32
            } else {
                0
            }
        }
        _ => 0,
    }
}

pub(crate) fn cef_mods(bits: u8) -> u32 {
    let mut flags = 0u32;
    for (bit, flag) in [
        (1u8, sys::cef_event_flags_t::EVENTFLAG_SHIFT_DOWN),
        (2u8, sys::cef_event_flags_t::EVENTFLAG_CONTROL_DOWN),
        (4u8, sys::cef_event_flags_t::EVENTFLAG_ALT_DOWN),
        (8u8, sys::cef_event_flags_t::EVENTFLAG_COMMAND_DOWN),
    ] {
        if bits & bit != 0 {
            flags |= flag.0 as u32;
        }
    }
    flags
}

/// JavaScript expression returning the focused frame selection as a string.
pub(crate) fn copy_selection_script() -> &'static str {
    "(function(){try{const a=document.activeElement;if(a&&(a.tagName==='INPUT'||a.tagName==='TEXTAREA')&&a.selectionStart!=null&&a.selectionEnd!=null){return String(a.value.slice(a.selectionStart,a.selectionEnd));}return String(window.getSelection ? window.getSelection().toString() : '');}catch(_e){return '';}})()"
}

/// JavaScript statement inserting plain host-clipboard text into the focused editable target.
pub(crate) fn paste_text_script(text: &str) -> String {
    let quoted = serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        "(function(){{const t={quoted};const a=document.activeElement;try{{if(document.execCommand&&document.execCommand('insertText',false,t))return;}}catch(_e){{}}if(a&&(a.tagName==='TEXTAREA'||a.tagName==='INPUT')){{const s=a.selectionStart==null?a.value.length:a.selectionStart;const e=a.selectionEnd==null?a.value.length:a.selectionEnd;a.value=a.value.slice(0,s)+t+a.value.slice(e);a.selectionStart=a.selectionEnd=s+t.length;a.dispatchEvent(new Event('input',{{bubbles:true}}));}}else if(a&&a.isContentEditable){{document.execCommand('insertText',false,t);}}}})()"
    )
}

/// Extract the string value from a CDP Runtime.evaluate result payload.
pub(crate) fn parse_copied_text(result: &serde_json::Value) -> String {
    result
        .pointer("/result/value")
        .or_else(|| result.get("value"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string()
}
