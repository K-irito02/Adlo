//! Shortcut command catalog, keybind parser/formatter and real dispatch.

use adlo_protocol::Preferences;
use rune::{FileDialogOptions, Key, KeyEvent, Mods, Tx};

use crate::app::state::{AppState, SettingsGroup, ToastKind, ToolId};
use crate::app::update::{Action, dispatch};
use crate::i18n::{format_t, t};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommandGroup {
    General,
    Terminal,
    Navigation,
    View,
    Zoom,
    File,
}

impl CommandGroup {
    pub const ALL: [CommandGroup; 6] = [
        Self::General,
        Self::Terminal,
        Self::Navigation,
        Self::View,
        Self::Zoom,
        Self::File,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Terminal => "terminal",
            Self::Navigation => "navigation",
            Self::View => "view",
            Self::Zoom => "zoom",
            Self::File => "file",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::General => "settingsShortcutsGroupGeneral",
            Self::Terminal => "settingsShortcutsGroupTerminal",
            Self::Navigation => "settingsShortcutsGroupNavigation",
            Self::View => "settingsShortcutsGroupView",
            Self::Zoom => "settingsShortcutsGroupZoom",
            Self::File => "settingsShortcutsGroupFile",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandScope {
    Global,
    Terminal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandDef {
    pub id: &'static str,
    pub title_key: &'static str,
    pub group: CommandGroup,
    pub default_keybind: Option<&'static str>,
    pub scope: CommandScope,
    pub implemented: bool,
}

pub const DEFAULT_COMMANDS: [CommandDef; 22] = [
    CommandDef {
        id: "workspace.new",
        title_key: "commandWorkspaceNew",
        group: CommandGroup::Navigation,
        default_keybind: Some("mod+n"),
        scope: CommandScope::Global,
        implemented: true,
    },
    CommandDef {
        id: "workspace.open",
        title_key: "commandWorkspaceOpen",
        group: CommandGroup::Navigation,
        default_keybind: Some("mod+o"),
        scope: CommandScope::Global,
        implemented: true,
    },
    CommandDef {
        id: "settings.open",
        title_key: "commandSettingsOpen",
        group: CommandGroup::General,
        default_keybind: Some("mod+shift+comma"),
        scope: CommandScope::Global,
        implemented: true,
    },
    CommandDef {
        id: "settings.shortcuts",
        title_key: "menuShortcuts",
        group: CommandGroup::General,
        default_keybind: None,
        scope: CommandScope::Global,
        implemented: true,
    },
    CommandDef {
        id: "view.files",
        title_key: "menuOpenFilePanel",
        group: CommandGroup::View,
        default_keybind: Some("mod+shift+e"),
        scope: CommandScope::Global,
        implemented: true,
    },
    CommandDef {
        id: "view.changes",
        title_key: "menuOpenChangesPanel",
        group: CommandGroup::View,
        default_keybind: Some("mod+shift+g"),
        scope: CommandScope::Global,
        implemented: true,
    },
    CommandDef {
        id: "view.browser",
        title_key: "menuOpenBrowserPanel",
        group: CommandGroup::View,
        default_keybind: Some("mod+shift+b"),
        scope: CommandScope::Global,
        implemented: true,
    },
    CommandDef {
        id: "view.plugins",
        title_key: "menuOpenPluginsPanel",
        group: CommandGroup::View,
        default_keybind: Some("mod+shift+x"),
        scope: CommandScope::Global,
        implemented: true,
    },
    CommandDef {
        id: "view.terminal",
        title_key: "menuOpenTerminalPanel",
        group: CommandGroup::View,
        default_keybind: Some("mod+shift+`"),
        scope: CommandScope::Global,
        implemented: true,
    },
    CommandDef {
        id: "zoom.in",
        title_key: "menuZoomIn",
        group: CommandGroup::Zoom,
        default_keybind: Some("mod+shift+plus"),
        scope: CommandScope::Global,
        implemented: false,
    },
    CommandDef {
        id: "zoom.out",
        title_key: "menuZoomOut",
        group: CommandGroup::Zoom,
        default_keybind: Some("mod+-"),
        scope: CommandScope::Global,
        implemented: false,
    },
    CommandDef {
        id: "zoom.reset",
        title_key: "menuResetZoom",
        group: CommandGroup::Zoom,
        default_keybind: Some("mod+0"),
        scope: CommandScope::Global,
        implemented: false,
    },
    CommandDef {
        id: "file.copy-relative",
        title_key: "fileCopyRelativePath",
        group: CommandGroup::File,
        default_keybind: Some("mod+shift+c"),
        scope: CommandScope::Global,
        implemented: true,
    },
    CommandDef {
        id: "file.copy-full",
        title_key: "fileCopyFullPath",
        group: CommandGroup::File,
        default_keybind: Some("mod+alt+c"),
        scope: CommandScope::Global,
        implemented: true,
    },
    CommandDef {
        id: "file.toggle-word-wrap",
        title_key: "fileWordWrap",
        group: CommandGroup::File,
        default_keybind: Some("alt+z"),
        scope: CommandScope::Global,
        implemented: true,
    },
    CommandDef {
        id: "file.toggle-line-numbers",
        title_key: "fileLineNumbers",
        group: CommandGroup::File,
        default_keybind: None,
        scope: CommandScope::Global,
        implemented: true,
    },
    CommandDef {
        id: "file.save",
        title_key: "fileSave",
        group: CommandGroup::File,
        default_keybind: Some("mod+s"),
        scope: CommandScope::Global,
        implemented: true,
    },
    CommandDef {
        id: "terminal.search",
        title_key: "terminalSearchLabel",
        group: CommandGroup::Terminal,
        default_keybind: Some("mod+alt+f"),
        scope: CommandScope::Terminal,
        implemented: true,
    },
    CommandDef {
        id: "terminal.split-up",
        title_key: "terminalSplitUp",
        group: CommandGroup::Terminal,
        default_keybind: Some("alt+shift+up"),
        scope: CommandScope::Terminal,
        implemented: true,
    },
    CommandDef {
        id: "terminal.split-down",
        title_key: "terminalSplitDown",
        group: CommandGroup::Terminal,
        default_keybind: Some("alt+shift+down"),
        scope: CommandScope::Terminal,
        implemented: true,
    },
    CommandDef {
        id: "terminal.split-left",
        title_key: "terminalSplitLeft",
        group: CommandGroup::Terminal,
        default_keybind: Some("alt+shift+left"),
        scope: CommandScope::Terminal,
        implemented: true,
    },
    CommandDef {
        id: "terminal.split-right",
        title_key: "terminalSplitRight",
        group: CommandGroup::Terminal,
        default_keybind: Some("alt+shift+right"),
        scope: CommandScope::Terminal,
        implemented: true,
    },
];

pub fn command(id: &str) -> Option<&'static CommandDef> {
    DEFAULT_COMMANDS.iter().find(|command| command.id == id)
}

pub fn default_keybind_of(id: &str) -> Option<&'static str> {
    command(id).and_then(|command| command.default_keybind)
}

fn is_mac() -> bool {
    cfg!(target_os = "macos")
}

/// Raw binding currently in effect for a command ("none" when unassigned).
pub fn effective_binding(prefs: &Preferences, id: &str) -> String {
    match prefs.keybinds.get(id) {
        Some(value) if !value.trim().is_empty() => value.trim().to_ascii_lowercase(),
        _ => default_keybind_of(id)
            .unwrap_or("none")
            .to_ascii_lowercase(),
    }
}

/// Effective binding as an Option; unassigned commands yield None.
pub fn effective_keybind(prefs: &Preferences, id: &str) -> Option<String> {
    let raw = effective_binding(prefs, id);
    if raw == "none" || raw.is_empty() {
        None
    } else {
        Some(raw)
    }
}

pub fn parse_keybind(raw: &str) -> Vec<String> {
    if raw.trim().is_empty() || raw.eq_ignore_ascii_case("none") {
        return Vec::new();
    }
    raw.split('+')
        .map(|part| {
            let lower = part.trim().to_ascii_lowercase();
            match lower.as_str() {
                "control" => "ctrl".to_string(),
                "command" | "cmd" => "mod".to_string(),
                "esc" => "escape".to_string(),
                _ => lower,
            }
        })
        .filter(|part| !part.is_empty())
        .collect()
}

pub fn signature(raw: &str) -> Option<String> {
    let mut parts = parse_keybind(raw);
    if parts.is_empty() {
        return None;
    }
    parts.sort();
    Some(parts.join("+"))
}

pub fn format_keybind(raw: &str) -> String {
    let parts = parse_keybind(raw);
    if parts.is_empty() {
        return String::new();
    }
    let mac = is_mac();
    parts
        .iter()
        .map(|part| match part.as_str() {
            "mod" => {
                if mac {
                    "⌘".to_string()
                } else {
                    "Ctrl".to_string()
                }
            }
            "ctrl" => {
                if mac {
                    "⌃".to_string()
                } else {
                    "Ctrl".to_string()
                }
            }
            "meta" => {
                if mac {
                    "⌘".to_string()
                } else {
                    "Win".to_string()
                }
            }
            "alt" => {
                if mac {
                    "⌥".to_string()
                } else {
                    "Alt".to_string()
                }
            }
            "shift" => {
                if mac {
                    "⇧".to_string()
                } else {
                    "Shift".to_string()
                }
            }
            "up" => "↑".to_string(),
            "down" => "↓".to_string(),
            "left" => "←".to_string(),
            "right" => "→".to_string(),
            other => {
                let mut chars = other.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(if mac { "" } else { "+" })
}

/// Display text for a command's current binding (None when unassigned).
pub fn display_shortcut(prefs: &Preferences, id: &str) -> Option<String> {
    let raw = effective_keybind(prefs, id)?;
    let formatted = format_keybind(&raw);
    (!formatted.is_empty()).then_some(formatted)
}

/// Normalize a shortcut search query the same way the legacy page does.
pub fn normalize_shortcut_query(value: &str) -> String {
    value
        .to_lowercase()
        .replace(char::is_whitespace, "")
        .replace([',', '，'], "comma")
        .replace("control", "ctrl")
        .replace("command", "mod")
        .replace("cmd", "mod")
}

/// Three-way shortcut search match: title/id, raw binding, formatted binding.
pub fn matches_shortcut_query(
    def: &CommandDef,
    prefs: &Preferences,
    title: &str,
    query: &str,
) -> bool {
    let plain = query.trim().to_lowercase().replace(char::is_whitespace, "");
    if plain.is_empty() {
        return true;
    }
    if def.id.to_lowercase().contains(&plain)
        || title
            .to_lowercase()
            .replace(char::is_whitespace, "")
            .contains(&plain)
    {
        return true;
    }
    let raw = effective_binding(prefs, def.id);
    let formatted = format_keybind(&raw).to_lowercase();
    let tokens = parse_keybind(&raw).join("");
    let q = normalize_shortcut_query(query);
    let q_flat = q.replace('+', "");
    [raw, formatted, tokens].iter().any(|text| {
        let flat = text.replace('+', "");
        text.contains(&q) || flat.contains(&q_flat)
    })
}

fn normalize_text_key(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        if text == " " {
            return Some("space".into());
        }
        return None;
    }
    let mapped = match text {
        " " => "space",
        "," => "comma",
        "+" => "plus",
        "ArrowUp" => "up",
        "ArrowDown" => "down",
        "ArrowLeft" => "left",
        "ArrowRight" => "right",
        "Enter" => "enter",
        "Escape" => "escape",
        "Backspace" => "backspace",
        "Delete" => "delete",
        "Tab" => "tab",
        other => {
            let lower = other.to_ascii_lowercase();
            return Some(lower);
        }
    };
    Some(mapped.to_string())
}

pub fn mods_to_parts(mods: Mods) -> Vec<String> {
    let mut parts = Vec::new();
    if is_mac() {
        if mods.cmd || mods.logo {
            parts.push("mod".to_string());
        }
        if mods.ctrl {
            parts.push("ctrl".to_string());
        }
    } else {
        if mods.cmd || mods.ctrl {
            parts.push("mod".to_string());
        }
        if mods.logo {
            parts.push("meta".to_string());
        }
    }
    if mods.alt {
        parts.push("alt".to_string());
    }
    if mods.shift {
        parts.push("shift".to_string());
    }
    parts
}

fn key_base(event: &KeyEvent) -> Option<String> {
    match &event.key {
        Key::Command(ch) => Some(ch.to_ascii_lowercase().to_string()),
        Key::Text(text) => normalize_text_key(text),
        Key::Enter => Some("enter".into()),
        Key::Backspace => Some("backspace".into()),
        Key::Delete => Some("delete".into()),
        Key::Left => Some("left".into()),
        Key::Right => Some("right".into()),
        Key::Up => Some("up".into()),
        Key::Down => Some("down".into()),
        Key::Home => Some("home".into()),
        Key::End => Some("end".into()),
        Key::PageUp => Some("pageup".into()),
        Key::PageDown => Some("pagedown".into()),
        Key::Insert => Some("insert".into()),
        Key::Escape => Some("escape".into()),
        Key::Tab => Some("tab".into()),
        Key::Function(number) => Some(format!("f{number}")),
        _ => None,
    }
}

/// Convert a key event into a legacy keybind string (`mod+shift+comma`).
/// Returns None for modifier-only keys and non-bindable keys.
pub fn event_to_keybind(event: &KeyEvent) -> Option<String> {
    if matches!(&event.key, Key::Modifier { .. }) {
        return None;
    }
    let base = key_base(event)?;
    let mut parts = mods_to_parts(event.mods);
    parts.push(base);
    Some(parts.join("+"))
}

/// Modifier-only preview for capture mode (e.g. `Ctrl+Shift+…`).
pub fn modifier_preview(mods: Mods) -> Option<String> {
    let parts = mods_to_parts(mods);
    if parts.is_empty() {
        return None;
    }
    let formatted = format_keybind(&parts.join("+"));
    Some(format!("{formatted}+…"))
}

fn resolved_signature(raw: &str) -> Option<String> {
    let mut parts: Vec<String> = parse_keybind(raw)
        .into_iter()
        .map(|part| {
            if part == "mod" {
                if is_mac() {
                    "meta".to_string()
                } else {
                    "ctrl".to_string()
                }
            } else {
                part
            }
        })
        .collect();
    if parts.is_empty() {
        return None;
    }
    parts.sort();
    Some(parts.join("+"))
}

const RESERVED_SYSTEM_KEYBINDS: [&str; 11] = [
    "ctrl+space",
    "ctrl+shift+space",
    "shift+space",
    "ctrl+.",
    "ctrl+shift+f",
    "alt+tab",
    "alt+escape",
    "alt+f4",
    "ctrl+escape",
    "ctrl+shift+escape",
    "ctrl+alt+delete",
];

const RESERVED_MAC_KEYBINDS: [&str; 4] = ["mod+space", "mod+tab", "ctrl+space", "ctrl+shift+space"];

/// System/input-method reserved combinations (legacy Windows Pinyin set plus
/// macOS defaults). Any `meta` (Win key) chord is reserved off macOS.
pub fn is_reserved_system_keybind(raw: &str) -> bool {
    let parts = parse_keybind(raw);
    if parts.is_empty() {
        return false;
    }
    if !is_mac() && parts.iter().any(|part| part == "meta") {
        return true;
    }
    let Some(resolved) = resolved_signature(raw) else {
        return false;
    };
    if RESERVED_SYSTEM_KEYBINDS
        .iter()
        .chain(if is_mac() {
            RESERVED_MAC_KEYBINDS.iter()
        } else {
            [].iter()
        })
        .filter_map(|raw| resolved_signature(raw))
        .any(|reserved| reserved == resolved)
    {
        return true;
    }
    false
}

/// Commands (other than `id`) whose effective binding shares the same signature.
pub fn conflicting_commands(
    prefs: &Preferences,
    id: &str,
    keybind: &str,
) -> Vec<&'static CommandDef> {
    let Some(target) = signature(keybind) else {
        return Vec::new();
    };
    DEFAULT_COMMANDS
        .iter()
        .filter(|command| command.id != id)
        .filter(|command| {
            let current = effective_binding(prefs, command.id);
            if current == "none" {
                return false;
            }
            signature(&current).as_deref() == Some(target.as_str())
        })
        .collect()
}

pub fn is_group_at_default(prefs: &Preferences, group: CommandGroup) -> bool {
    DEFAULT_COMMANDS
        .iter()
        .filter(|command| command.group == group)
        .all(|command| {
            let current = effective_binding(prefs, command.id);
            let default = command
                .default_keybind
                .unwrap_or("none")
                .to_ascii_lowercase();
            current == default
        })
}

pub fn keybinds_at_default(prefs: &Preferences) -> bool {
    CommandGroup::ALL
        .iter()
        .all(|group| is_group_at_default(prefs, *group))
}

/// Reset one command's override in-place, matching legacy presence rules.
pub fn reset_one_binding(prefs: &mut Preferences, id: &str) {
    match default_keybind_of(id) {
        Some(default) => {
            prefs.keybinds.insert(id.to_string(), default.to_string());
        }
        None => {
            prefs.keybinds.remove(id);
        }
    }
}

/// Reset all commands of one group in-place.
pub fn reset_group_bindings(prefs: &mut Preferences, group: CommandGroup) {
    for command in DEFAULT_COMMANDS
        .iter()
        .filter(|command| command.group == group)
    {
        match command.default_keybind {
            Some(default) => {
                prefs
                    .keybinds
                    .insert(command.id.to_string(), default.to_string());
            }
            None => {
                prefs.keybinds.remove(command.id);
            }
        }
    }
}

pub fn open_workspace_folder(state: &mut AppState, tx: &mut Tx, add: bool) {
    let title = t(state.language, "workspace.pickFolder").to_string();
    tx.open_folder(
        FileDialogOptions {
            title,
            ..Default::default()
        },
        move |state: &mut AppState, result: rune::FileDialogResult, _tx: &mut Tx| match result {
            Ok(Some(path)) => {
                let path = path.to_string_lossy().into_owned();
                if add {
                    dispatch(state, Action::WorkspaceAdd(path));
                } else {
                    dispatch(state, Action::WorkspaceOpen(path));
                }
            }
            Ok(None) => {}
            Err(error) => dispatch(state, Action::WorkspaceFailed(error.to_string())),
        },
    );
}

/// Dispatch a command id to its real shell/terminal/files/chrome action.
/// Unimplemented commands (zoom group) are recorded truthfully with a warning
/// toast instead of pretending to act.
pub fn dispatch_command(state: &mut AppState, id: &str, tx: &mut Tx) -> bool {
    let Some(command) = command(id) else {
        return false;
    };
    if !command.implemented {
        state.settings_ui.last_unimplemented_shortcut = Some(id.to_string());
        let label = t(state.language, command.title_key).to_string();
        let text = format_t(
            state.language,
            "settingsShortcutsUnimplemented",
            &[("command", &label)],
        );
        state.push_toast(ToastKind::Warning, text);
        return true;
    }
    match id {
        "workspace.new" | "workspace.open" => {
            open_workspace_folder(state, tx, false);
            true
        }
        "settings.open" => {
            dispatch(state, Action::SelectTool(ToolId::Settings));
            true
        }
        "settings.shortcuts" => {
            dispatch(state, Action::OpenSettingsGroup(SettingsGroup::Shortcuts));
            true
        }
        "view.files" => {
            dispatch(state, Action::SelectTool(ToolId::Files));
            true
        }
        "view.changes" => {
            dispatch(state, Action::SelectTool(ToolId::Changes));
            true
        }
        "view.browser" => {
            dispatch(state, Action::SelectTool(ToolId::Browser));
            true
        }
        "view.plugins" => {
            dispatch(state, Action::SelectTool(ToolId::Plugins));
            true
        }
        "view.terminal" => {
            dispatch(state, Action::SelectTool(ToolId::Terminal));
            true
        }
        "file.copy-relative" | "file.copy-full" => {
            let Some(relative) = state.files.selected.clone() else {
                return true;
            };
            let text = if id == "file.copy-full" {
                let Some(root) = state
                    .files
                    .current
                    .as_ref()
                    .map(|workspace| workspace.root_path.clone())
                else {
                    return true;
                };
                let sep = if root.contains('\\') { "\\" } else { "/" };
                format!("{}{}{}", root.trim_end_matches(['/', '\\']), sep, relative)
            } else {
                relative
            };
            tx.copy(text);
            state.push_toast(
                ToastKind::Info,
                t(state.language, "workspace.pathCopied").to_string(),
            );
            true
        }
        "file.toggle-word-wrap" => {
            if state.files.editor.is_some() {
                dispatch(state, Action::WorkspaceWordWrapToggle);
            }
            true
        }
        "file.toggle-line-numbers" => {
            if state.files.editor.is_some() {
                dispatch(state, Action::WorkspaceLineNumbersToggle);
            }
            true
        }
        "file.save" => {
            if state.files.editor.is_some() {
                dispatch(state, Action::WorkspaceEditorSave);
            }
            true
        }
        "terminal.search" => {
            let Some(host) = crate::features::terminal::view::active_host(state) else {
                return false;
            };
            dispatch(
                state,
                Action::TerminalToggleSearch {
                    prefix: Some(host.to_string()),
                },
            );
            if state.terminal.search_open_for(host) {
                tx.focus(format!("{host}-search-input"), true);
            }
            true
        }
        "terminal.split-up"
        | "terminal.split-down"
        | "terminal.split-left"
        | "terminal.split-right" => {
            let direction = id.trim_start_matches("terminal.split-").to_string();
            if crate::features::terminal::view::active_host(state).is_some() {
                dispatch(state, Action::TerminalSplitSession { direction });
                true
            } else {
                false
            }
        }
        _ => false,
    }
}

/// Find the command bound to a key event, respecting terminal scope.
///
/// Terminal split commands follow the legacy rule: they only fire from a
/// focused terminal screen, never from the text composer or settings inputs.
/// Terminal search remains available whenever a terminal host is active, like
/// the legacy `TerminalView` shortcut.
pub fn command_for_event(
    state: &AppState,
    event: &KeyEvent,
    focused: Option<&str>,
    text_focused: bool,
) -> Option<&'static CommandDef> {
    if matches!(&event.key, Key::Modifier { .. }) {
        return None;
    }
    let raw = event_to_keybind(event)?;
    let target = signature(&raw)?;
    let terminal_active = crate::features::terminal::view::active_host(state).is_some();
    let screen_focused = focused.is_some_and(|key| key.ends_with("-screen"));
    DEFAULT_COMMANDS.iter().find(|command| {
        let binding = effective_binding(&state.preferences, command.id);
        if binding == "none" {
            return false;
        }
        if command.scope == CommandScope::Terminal {
            if !terminal_active {
                return false;
            }
            if command.id.starts_with("terminal.split-") && (text_focused || !screen_focused) {
                return false;
            }
        }
        signature(&binding).as_deref() == Some(target.as_str())
    })
}
