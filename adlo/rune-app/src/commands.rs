//! Default command registry and keymap for the Rune shell.
//!
//! Mirrors `adlo/frontend/src/app/commands/defaultCommands.ts` so shortcuts stay
//! 1:1 with the React shell during the migration.

use rune::{Key, KeyEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommandId {
    WorkspaceNew,
    WorkspaceOpen,
    SettingsOpen,
    SettingsShortcuts,
    ViewFiles,
    ViewChanges,
    ViewBrowser,
    ViewPlugins,
    ViewTerminal,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    FileSave,
}

impl CommandId {
    pub const ALL: [CommandId; 13] = [
        Self::WorkspaceNew,
        Self::WorkspaceOpen,
        Self::SettingsOpen,
        Self::SettingsShortcuts,
        Self::ViewFiles,
        Self::ViewChanges,
        Self::ViewBrowser,
        Self::ViewPlugins,
        Self::ViewTerminal,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::ZoomReset,
        Self::FileSave,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::WorkspaceNew => "workspace.new",
            Self::WorkspaceOpen => "workspace.open",
            Self::SettingsOpen => "settings.open",
            Self::SettingsShortcuts => "settings.shortcuts",
            Self::ViewFiles => "view.files",
            Self::ViewChanges => "view.changes",
            Self::ViewBrowser => "view.browser",
            Self::ViewPlugins => "view.plugins",
            Self::ViewTerminal => "view.terminal",
            Self::ZoomIn => "zoom.in",
            Self::ZoomOut => "zoom.out",
            Self::ZoomReset => "zoom.reset",
            Self::FileSave => "file.save",
        }
    }

    pub fn title_key(self) -> &'static str {
        match self {
            Self::WorkspaceNew => "commandWorkspaceNew",
            Self::WorkspaceOpen => "commandWorkspaceOpen",
            Self::SettingsOpen => "menuSettings",
            Self::SettingsShortcuts => "menuShortcuts",
            Self::ViewFiles => "menuOpenFilePanel",
            Self::ViewChanges => "menuOpenChangesPanel",
            Self::ViewBrowser => "menuOpenBrowserPanel",
            Self::ViewPlugins => "menuOpenPluginsPanel",
            Self::ViewTerminal => "menuOpenTerminalPanel",
            Self::ZoomIn => "menuZoomIn",
            Self::ZoomOut => "menuZoomOut",
            Self::ZoomReset => "menuResetZoom",
            Self::FileSave => "fileSave",
        }
    }

    pub fn default_keybind(self) -> Option<&'static str> {
        match self {
            Self::WorkspaceNew => Some("mod+n"),
            Self::WorkspaceOpen => Some("mod+o"),
            Self::SettingsOpen => Some("mod+shift+comma"),
            Self::SettingsShortcuts => None,
            Self::ViewFiles => Some("mod+shift+e"),
            Self::ViewChanges => Some("mod+shift+g"),
            Self::ViewBrowser => Some("mod+shift+b"),
            Self::ViewPlugins => Some("mod+shift+x"),
            Self::ViewTerminal => Some("mod+shift+`"),
            Self::ZoomIn => Some("mod+shift+plus"),
            Self::ZoomOut => Some("mod+-"),
            Self::ZoomReset => Some("mod+0"),
            Self::FileSave => Some("mod+s"),
        }
    }
}

/// Map a key event to a shell command; plain typing returns `None`.
pub fn command_for(ev: &KeyEvent) -> Option<CommandId> {
    let key = match &ev.key {
        Key::Command(ch) => ch.to_ascii_lowercase(),
        Key::Text(text) if ev.mods.cmd && text.chars().count() == 1 => {
            text.to_ascii_lowercase().chars().next()?
        },
        _ => return None,
    };
    let shift = ev.mods.shift;
    match (key, shift) {
        ('n', false) => Some(CommandId::WorkspaceNew),
        ('o', false) => Some(CommandId::WorkspaceOpen),
        (',', true) => Some(CommandId::SettingsOpen),
        ('e', true) => Some(CommandId::ViewFiles),
        ('g', true) => Some(CommandId::ViewChanges),
        ('b', true) => Some(CommandId::ViewBrowser),
        ('x', true) => Some(CommandId::ViewPlugins),
        ('`', true) => Some(CommandId::ViewTerminal),
        ('+', _) | ('=', true) => Some(CommandId::ZoomIn),
        ('-', false) => Some(CommandId::ZoomOut),
        ('0', false) => Some(CommandId::ZoomReset),
        ('s', false) => Some(CommandId::FileSave),
        _ => None,
    }
}

/// Render a keybind like `mod+shift+e` for menus (`Ctrl+Shift+E` / `⇧⌘E`).
pub fn display_keybind(keybind: &str, mac: bool) -> String {
    let mut parts = Vec::new();
    let tokens: Vec<&str> = keybind.split('+').collect();
    for token in &tokens {
        match *token {
            "mod" => parts.push(if mac { "⌘".to_string() } else { "Ctrl".to_string() }),
            "ctrl" => parts.push(if mac { "⌃".to_string() } else { "Ctrl".to_string() }),
            "meta" => parts.push(if mac { "⌘".to_string() } else { "Win".to_string() }),
            "alt" => parts.push(if mac { "⌥".to_string() } else { "Alt".to_string() }),
            "shift" => parts.push(if mac { "⇧".to_string() } else { "Shift".to_string() }),
            "up" => parts.push("↑".to_string()),
            "down" => parts.push("↓".to_string()),
            "left" => parts.push("←".to_string()),
            "right" => parts.push("→".to_string()),
            other => {
                let mut chars = other.chars();
                let first = chars.next().map(|c| c.to_ascii_uppercase()).unwrap_or_default();
                parts.push(format!("{first}{}", chars.as_str()));
            },
        }
    }
    if mac { parts.join("") } else { parts.join("+") }
}

pub fn display_shortcut(command: CommandId, mac: bool) -> Option<String> {
    command.default_keybind().map(|keybind| display_keybind(keybind, mac))
}

/// Clamp and step the UI zoom (1:1 with `useAppZoom`: 0.1 step, 0.5..=2.0).
pub fn step_zoom(current: f32, delta: f32) -> f32 {
    let base = if current.is_finite() { current } else { 1.0 };
    (((base + delta).clamp(0.5, 2.0)) * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Mods;

    fn cmd(ch: char, shift: bool) -> KeyEvent {
        KeyEvent { key: Key::Command(ch), mods: Mods { cmd: true, shift, ..Mods::default() } }
    }

    #[test]
    fn default_shortcuts_map_to_commands() {
        assert_eq!(command_for(&cmd('n', false)), Some(CommandId::WorkspaceNew));
        assert_eq!(command_for(&cmd('o', false)), Some(CommandId::WorkspaceOpen));
        assert_eq!(command_for(&cmd(',', true)), Some(CommandId::SettingsOpen));
        assert_eq!(command_for(&cmd('e', true)), Some(CommandId::ViewFiles));
        assert_eq!(command_for(&cmd('g', true)), Some(CommandId::ViewChanges));
        assert_eq!(command_for(&cmd('b', true)), Some(CommandId::ViewBrowser));
        assert_eq!(command_for(&cmd('x', true)), Some(CommandId::ViewPlugins));
        assert_eq!(command_for(&cmd('`', true)), Some(CommandId::ViewTerminal));
        assert_eq!(command_for(&cmd('+', true)), Some(CommandId::ZoomIn));
        assert_eq!(command_for(&cmd('=', true)), Some(CommandId::ZoomIn));
        assert_eq!(command_for(&cmd('-', false)), Some(CommandId::ZoomOut));
        assert_eq!(command_for(&cmd('0', false)), Some(CommandId::ZoomReset));
        assert_eq!(command_for(&cmd('s', false)), Some(CommandId::FileSave));
        assert_eq!(display_shortcut(CommandId::FileSave, false).as_deref(), Some("Ctrl+S"));
    }

    #[test]
    fn plain_typing_is_not_swallowed() {
        let ev = KeyEvent { key: Key::Text("e".into()), mods: Mods::default() };
        assert_eq!(command_for(&ev), None);
        let ev = KeyEvent { key: Key::Text("n".into()), mods: Mods::default() };
        assert_eq!(command_for(&ev), None);
        assert_eq!(command_for(&KeyEvent::from(Key::Enter)), None);
    }

    #[test]
    fn display_shortcuts_follow_platform_conventions() {
        assert_eq!(display_shortcut(CommandId::ViewFiles, false).as_deref(), Some("Ctrl+Shift+E"));
        assert_eq!(display_shortcut(CommandId::ViewFiles, true).as_deref(), Some("⌘⇧E"));
        assert_eq!(display_shortcut(CommandId::ZoomOut, false).as_deref(), Some("Ctrl+-"));
        assert_eq!(display_shortcut(CommandId::SettingsShortcuts, false), None);
    }

    #[test]
    fn zoom_steps_by_tenth_and_clamps() {
        assert_eq!(step_zoom(1.0, 0.1), 1.1);
        assert_eq!(step_zoom(1.9, 0.1), 2.0);
        assert_eq!(step_zoom(2.0, 0.1), 2.0);
        assert_eq!(step_zoom(0.5, -0.1), 0.5);
        assert_eq!(step_zoom(f32::NAN, 0.1), 1.1);
    }
}
