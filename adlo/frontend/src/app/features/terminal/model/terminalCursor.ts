import type { TerminalCursor } from '@shared/ipc/terminal-protocol';

interface TerminalCursorResolveOptions {
  /** 终端输入控件（隐藏 textarea）当前是否持有焦点且应用窗口有焦点。 */
  focused: boolean;
  /** 闪烁定时器当前亮/灭相位（仅焦点在终端且 cursor.blinking 为真时生效）。 */
  blinkVisible: boolean;
  /** 输入法预编辑中：画布光标让位给预编辑覆盖层末尾的 DOM 光标块。 */
  preedit?: boolean;
}

/**
 * 光标呈现解析（对标 Ghostty `renderer/cursor.zig::style` 的优先级）：
 * 1. 光标不在视口 → 原样（不渲染）；
 * 2. preedit → 隐藏画布光标（由 preedit 覆盖层在组字末尾绘制光标）；
 * 3. 终端显式隐藏（DEC mode 25）→ 原样隐藏；
 * 4. 终端失焦 → 空心 block-hollow 且始终可见（不闪烁）；
 * 5. 聚焦且闪烁灭相位 → 隐藏；否则使用终端请求的样式。
 */
export function resolveTerminalCursor(
  cursor: TerminalCursor,
  options: TerminalCursorResolveOptions,
): TerminalCursor {
  if (!cursor.viewportHasValue) {
    return cursor;
  }
  if (options.preedit) {
    return { ...cursor, visible: false };
  }
  if (!cursor.visible) {
    return cursor;
  }
  if (!options.focused) {
    return { ...cursor, style: 'block-hollow', visible: true };
  }
  if (cursor.blinking && !options.blinkVisible) {
    return { ...cursor, visible: false };
  }
  return cursor;
}
