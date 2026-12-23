import { useEffect, useRef } from 'react';
import { useAppStore } from '../stores/slicedStore';
import { DEFAULT_COMMANDS } from '../commands/defaultCommands';
import type { CommandMeta } from '../commands/defaultCommands';
import { eventSignatures, signatures, EMPTY_KEYBINDS } from '../../shared/keybinds';

export interface ActionCallbacks {
  openCreateWorkspaceDialog: () => void;
  openWorkspace: () => void;
  openSettings: () => void;
  openShortcutsSettings: () => void;
  openFilesView: () => void;
  openChangesView: () => void;
  openBrowserView: () => void;
  openTerminalView: () => void;
  openPluginsView: () => void;
  zoomIn: () => void;
  zoomOut: () => void;
  resetZoom: () => void;
}

const COMMAND_HANDLERS: Record<string, (callbacks: ActionCallbacks) => void> = {
  'workspace.new': (cb) => cb.openCreateWorkspaceDialog(),
  'workspace.open': (cb) => cb.openWorkspace(),
  'settings.open': (cb) => cb.openSettings(),
  'settings.shortcuts': (cb) => cb.openShortcutsSettings(),
  'view.files': (cb) => cb.openFilesView(),
  'view.changes': (cb) => cb.openChangesView(),
  'view.browser': (cb) => cb.openBrowserView(),
  'view.terminal': (cb) => cb.openTerminalView(),
  'view.plugins': (cb) => cb.openPluginsView(),
  'zoom.in': (cb) => cb.zoomIn(),
  'zoom.out': (cb) => cb.zoomOut(),
  'zoom.reset': (cb) => cb.resetZoom(),
};

const GLOBAL_COMMANDS = DEFAULT_COMMANDS.filter(
  (cmd) => cmd.group !== 'file' && cmd.scope !== 'terminal',
);

export function findMatchingCommand(
  event: KeyboardEvent,
  commands: CommandMeta[],
  keybinds: Record<string, string | undefined>,
): CommandMeta | undefined {
  const pressed = eventSignatures(event);

  return commands.find((cmd) => {
    const kb = keybinds[cmd.id] ?? cmd.defaultKeybind;
    if (!kb || kb === 'none') {
      return false;
    }
    const sigs = signatures(kb);
    return sigs.some((signature) => pressed.includes(signature));
  });
}

export function useKeyboardShortcuts(callbacks: ActionCallbacks): void {
  const keybinds = useAppStore((s) => s.appInfo?.config?.keybinds ?? EMPTY_KEYBINDS);
  // 回调经 ref 分发：App 每次 render 传新对象字面量，effect 只随 keybinds 重绑，
  // 避免每次 render 都 remove/addEventListener。
  const callbacksRef = useRef(callbacks);
  callbacksRef.current = callbacks;

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      // 输入法组字期间的按键属于 IME；已被其他组件处理（如终端）的按键不再触发全局命令。
      if (event.isComposing || event.keyCode === 229 || event.defaultPrevented) {
        return;
      }
      const commands = GLOBAL_COMMANDS;
      const match = findMatchingCommand(event, commands, keybinds);
      if (!match) {
        return;
      }
      event.preventDefault();
      COMMAND_HANDLERS[match.id]?.(callbacksRef.current);
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [keybinds]);
}
