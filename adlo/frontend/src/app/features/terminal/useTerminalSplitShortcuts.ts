import { useCallback, type KeyboardEvent as ReactKeyboardEvent } from 'react';
import { useAppStore } from '@stores/slicedStore';
import { EMPTY_KEYBINDS, isAltGraphEvent, matchesKeybind } from '@shared/keybinds';
import {
  TERMINAL_SPLIT_COMMAND_IDS,
  TERMINAL_SPLIT_DIRECTIONS,
  type TerminalSplitDirection,
} from '@shared/terminalSplit';
import { defaultKeybindOf } from '../../commands/defaultCommands';

/**
 * 面板内真实输入框（布局卡片标注、标签重命名、搜索框等）不拦截快捷键；
 * 终端自身的隐藏 IME textarea（`data-terminal-input="true"`）属于终端输入焦点，需要放行。
 */
function isEditableShortcutTarget(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) {
    return false;
  }
  if (target.closest('[data-terminal-input="true"]')) {
    return false;
  }
  return target.closest('input, select, textarea, [contenteditable="true"], .cm-editor') !== null;
}

/**
 * 判断键盘事件是否命中某条四向分屏命令（纯函数，便于单测）。
 * 复用 keybinds 匹配语义：用户改绑 / 清空（none）立即生效；IME 组字与 AltGraph 不拦截；
 * 焦点在可编辑控件上（终端隐藏 textarea 除外）不拦截。
 */
export function resolveTerminalSplitShortcut(
  event: KeyboardEvent,
  keybinds: Record<string, string | undefined>,
): TerminalSplitDirection | null {
  if (
    event.defaultPrevented ||
    event.isComposing ||
    event.keyCode === 229 ||
    isAltGraphEvent(event) ||
    isEditableShortcutTarget(event.target)
  ) {
    return null;
  }
  for (const direction of TERMINAL_SPLIT_DIRECTIONS) {
    const commandId = TERMINAL_SPLIT_COMMAND_IDS[direction];
    const bound = keybinds[commandId] ?? defaultKeybindOf(commandId);
    if (bound && bound !== 'none' && matchesKeybind(event, bound)) {
      return direction;
    }
  }
  return null;
}

/**
 * 终端上下文快捷键：挂在中心终端 / 右侧终端面板根节点的 onKeyDownCapture 上。
 * 只有焦点位于该终端面板内（终端窗格、工具栏、键盘回退菜单）且不在可编辑控件上的按键
 * 才会触发（用户 2026-12-25 第二轮 Q1 选定：仅终端上下文，输入框不拦截）；
 * 焦点在编辑器 / 设置输入框 / 侧栏等其他区域时不经过本处理器。
 * 命中即在捕获阶段 preventDefault + stopPropagation，避免 Alt+Shift+方向键被转发进 PTY。
 */
export function useTerminalSplitShortcuts(
  onSplit: (direction: TerminalSplitDirection) => void,
): (event: ReactKeyboardEvent<HTMLElement>) => void {
  const keybinds = useAppStore((s) => s.appInfo?.config?.keybinds ?? EMPTY_KEYBINDS);
  return useCallback(
    (event: ReactKeyboardEvent<HTMLElement>) => {
      const direction = resolveTerminalSplitShortcut(event.nativeEvent, keybinds);
      if (!direction) {
        return;
      }
      event.preventDefault();
      event.stopPropagation();
      onSplit(direction);
    },
    [keybinds, onSplit],
  );
}
