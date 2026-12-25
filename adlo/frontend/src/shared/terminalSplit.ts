/**
 * 终端四向分屏的共享常量与纯函数（布局 / 快捷键 / 工具栏按钮共用）。
 */

export type TerminalSplitDirection = 'up' | 'down' | 'left' | 'right';

export const TERMINAL_SPLIT_DIRECTIONS: readonly TerminalSplitDirection[] = [
  'up',
  'down',
  'left',
  'right',
];

/** 四个方向的命令 id（设置 / 快捷键绑定的稳定键）。 */
export const TERMINAL_SPLIT_COMMAND_IDS: Record<TerminalSplitDirection, string> = {
  up: 'terminal.split-up',
  down: 'terminal.split-down',
  left: 'terminal.split-left',
  right: 'terminal.split-right',
};

/** 四向命令默认键（仅终端上下文生效；原始 keybind 串，方向键名归一化为 up/down/left/right）。 */
export const TERMINAL_SPLIT_DEFAULT_KEYBINDS: Record<TerminalSplitDirection, string> = {
  up: 'alt+shift+up',
  down: 'alt+shift+down',
  left: 'alt+shift+left',
  right: 'alt+shift+right',
};

interface SplitPointRect {
  left: number;
  top: number;
  width: number;
  height: number;
}

/**
 * 指针落在按钮的哪个方向象限：
 * 对角线把按钮切成上/下/左/右四个三角区；正中心（±1.5px）回退为最常用的「右」。
 */
export function directionFromPoint(
  rect: SplitPointRect,
  clientX: number,
  clientY: number,
): TerminalSplitDirection {
  const dx = clientX - (rect.left + rect.width / 2);
  const dy = clientY - (rect.top + rect.height / 2);
  if (Math.abs(dx) < 1.5 && Math.abs(dy) < 1.5) {
    return 'right';
  }
  return Math.abs(dx) >= Math.abs(dy) ? (dx < 0 ? 'left' : 'right') : dy < 0 ? 'up' : 'down';
}
