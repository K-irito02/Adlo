import type { CopyKey } from '../i18n/types';
import { formatKeybind } from '../../shared/keybinds';
import {
  TERMINAL_SPLIT_COMMAND_IDS,
  TERMINAL_SPLIT_DEFAULT_KEYBINDS,
  TERMINAL_SPLIT_DIRECTIONS,
  type TerminalSplitDirection,
} from '../../shared/terminalSplit';

export type CommandGroup = 'general' | 'terminal' | 'navigation' | 'view' | 'zoom' | 'file';

/** 四向分屏命令的标题 i18n key（设置列表 / 工具栏提示共用）。 */
export const TERMINAL_SPLIT_TITLE_KEYS: Record<TerminalSplitDirection, CopyKey> = {
  up: 'terminalSplitUp',
  down: 'terminalSplitDown',
  left: 'terminalSplitLeft',
  right: 'terminalSplitRight',
};

export interface CommandMeta {
  id: string;
  titleKey: CopyKey;
  group: CommandGroup;
  defaultKeybind?: string;
  /** global：应用级快捷键；terminal：终端上下文专用（由终端组件在终端上下文中自行处理，如 TerminalView 的查找与终端面板的四向分屏）。 */
  scope?: 'global' | 'terminal';
}

export const DEFAULT_COMMANDS: CommandMeta[] = [
  {
    id: 'workspace.new',
    titleKey: 'commandWorkspaceNew',
    group: 'navigation',
    defaultKeybind: 'mod+n',
  },
  {
    id: 'workspace.open',
    titleKey: 'commandWorkspaceOpen',
    group: 'navigation',
    defaultKeybind: 'mod+o',
  },
  {
    id: 'settings.open',
    titleKey: 'commandSettingsOpen',
    group: 'general',
    defaultKeybind: 'mod+shift+comma',
  },
  {
    id: 'settings.shortcuts',
    titleKey: 'menuShortcuts',
    group: 'general',
  },
  { id: 'view.files', titleKey: 'menuOpenFilePanel', group: 'view', defaultKeybind: 'mod+shift+e' },
  {
    id: 'view.changes',
    titleKey: 'menuOpenChangesPanel',
    group: 'view',
    defaultKeybind: 'mod+shift+g',
  },
  {
    id: 'view.browser',
    titleKey: 'menuOpenBrowserPanel',
    group: 'view',
    defaultKeybind: 'mod+shift+b',
  },
  {
    id: 'view.plugins',
    titleKey: 'menuOpenPluginsPanel',
    group: 'view',
    defaultKeybind: 'mod+shift+x',
  },
  {
    id: 'view.terminal',
    titleKey: 'menuOpenTerminalPanel',
    group: 'view',
    defaultKeybind: 'mod+shift+`',
  },
  { id: 'zoom.in', titleKey: 'menuZoomIn', group: 'zoom', defaultKeybind: 'mod+shift+plus' },
  { id: 'zoom.out', titleKey: 'menuZoomOut', group: 'zoom', defaultKeybind: 'mod+-' },
  { id: 'zoom.reset', titleKey: 'menuResetZoom', group: 'zoom', defaultKeybind: 'mod+0' },
  {
    id: 'file.copy-relative',
    titleKey: 'fileCopyRelativePath',
    group: 'file',
    defaultKeybind: 'mod+shift+c',
  },
  {
    id: 'file.copy-full',
    titleKey: 'fileCopyFullPath',
    group: 'file',
    defaultKeybind: 'mod+alt+c',
  },
  { id: 'file.toggle-word-wrap', titleKey: 'fileWordWrap', group: 'file', defaultKeybind: 'alt+z' },
  { id: 'file.toggle-line-numbers', titleKey: 'fileLineNumbers', group: 'file' },
  { id: 'file.save', titleKey: 'fileSave', group: 'file', defaultKeybind: 'mod+s' },
  {
    // 终端内查找仅由 TerminalView 处理；默认避开 Microsoft Pinyin 的 Ctrl+Shift+F（简繁切换）。
    // 2026-12-25 第二轮 Q4 选定：归入「终端」分组（view.terminal 仍留在「视图」组）。
    id: 'terminal.search',
    titleKey: 'terminalSearchLabel',
    group: 'terminal',
    defaultKeybind: 'mod+alt+f',
    scope: 'terminal',
  },
  ...TERMINAL_SPLIT_DIRECTIONS.map(
    (direction): CommandMeta => ({
      id: TERMINAL_SPLIT_COMMAND_IDS[direction],
      titleKey: TERMINAL_SPLIT_TITLE_KEYS[direction],
      group: 'terminal',
      defaultKeybind: TERMINAL_SPLIT_DEFAULT_KEYBINDS[direction],
      scope: 'terminal',
    }),
  ),
];

export const TERMINAL_SEARCH_COMMAND_ID = 'terminal.search';

export function defaultKeybindOf(id: string): string | undefined {
  return DEFAULT_COMMANDS.find((cmd) => cmd.id === id)?.defaultKeybind;
}

/**
 * 菜单/tooltip 展示用快捷键文本（单点）：`none` 或无绑定时返回 undefined（调用方隐藏），
 * 否则用户覆盖 ?? 命令默认 → 本地化显示。
 */
export function displayShortcut(
  keybinds: Record<string, string | undefined>,
  id: string,
): string | undefined {
  const raw = keybinds[id];
  if (raw === 'none') {
    return undefined;
  }
  return formatKeybind(raw ?? defaultKeybindOf(id) ?? 'none') || undefined;
}
