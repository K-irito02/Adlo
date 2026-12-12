import { describe, expect, it } from 'vitest';
import { Terminal } from '@xterm/xterm';
import { installCursorLineReflowPatch } from '../xtermCursorReflow';

interface ApiView {
  baseY: number;
  length: number;
  cursorX: number;
  cursorY: number;
  getLine(
    y: number,
  ): { isWrapped: boolean; getCell(x: number): { getChars(): string } | undefined } | undefined;
}

function view(t: Terminal): ApiView {
  return t.buffer.active as unknown as ApiView;
}

function rowCellLength(
  line: { getCell(x: number): { getChars(): string } | undefined } | undefined,
  cols: number,
): number {
  if (!line) {
    return 0;
  }
  for (let x = cols - 1; x >= 0; x -= 1) {
    if ((line.getCell(x)?.getChars() ?? '') !== '') {
      return x + 1;
    }
  }
  return 0;
}

function logicalGroup(t: Terminal) {
  const b = view(t);
  // 缓冲区长度之外的索引会命中 CircularList 的陈旧槽位（无越界检查），必须夹住。
  const maxAbs = b.length - 1;
  let startAbs = Math.min(b.baseY + b.cursorY, maxAbs);
  for (let guard = 0; guard < b.length && startAbs > 0; guard += 1) {
    if (!b.getLine(startAbs)?.isWrapped) {
      break;
    }
    startAbs -= 1;
  }
  let endAbs = startAbs;
  for (let guard = 0; guard < b.length && endAbs < maxAbs; guard += 1) {
    if (!b.getLine(endAbs + 1)?.isWrapped) {
      break;
    }
    endAbs += 1;
  }
  const lengths: number[] = [];
  for (let abs = startAbs; abs <= endAbs; abs += 1) {
    lengths.push(rowCellLength(b.getLine(abs), t.cols));
  }
  return { start: startAbs - b.baseY, end: endAbs - b.baseY, lengths };
}

function logicalText(t: Terminal): string {
  const b = view(t);
  const group = logicalGroup(t);
  let text = '';
  for (let row = group.start; row <= group.end; row += 1) {
    const line = b.getLine(b.baseY + row) as unknown as {
      translateToString(trim?: boolean): string;
    };
    text += line ? line.translateToString(true) : '';
  }
  return text;
}

function expectedCursorColumn(t: Terminal): number {
  const group = logicalGroup(t);
  const last = group.lengths[group.lengths.length - 1] ?? 0;
  return last >= t.cols ? t.cols - 1 : last;
}

describe('xtermCursorReflow（xterm 光标行 reflow 补丁）', () => {
  /**
   * 回归背景（用户 2026-12-12）：xterm #6130 缩窄先截断光标行、#5295 reflow 不移动光标。
   * 补丁打开 reflowCursorLine 后按逻辑偏移重放光标；本用例用真实 xterm 逐列扫描，
   * 覆盖缩小 / 放大 / 往返，断言提示符内容一列不丢、光标始终在逻辑行末尾。
   */
  it('keeps prompt and cursor across a 1-column shrink/grow sweep', async () => {
    const terminal = new Terminal({
      cols: 40,
      rows: 12,
      scrollback: 1000,
      allowProposedApi: true,
      reflowCursorLine: true,
    });
    installCursorLineReflowPatch(terminal);
    // 幂等：重复安装不叠加包装。
    installCursorLineReflowPatch(terminal);

    const prompt = 'PS E:\\AI-DIGITAL-LIFE\\Git-Test-Repository-worktrees\\feature-no-upstream-3>';
    await new Promise<void>((resolve) => terminal.write(prompt, resolve));

    const failures: unknown[] = [];
    const sweep = [
      39, 38, 37, 36, 35, 34, 33, 32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 22,
      30, 40, 48, 56,
    ];
    for (const cols of sweep) {
      terminal.resize(cols, 12);
      const b = view(terminal);
      const text = logicalText(terminal);
      const expected = expectedCursorColumn(terminal);
      if (text !== prompt || b.cursorX !== expected) {
        failures.push({
          cols,
          textLength: text.length,
          cursor: { x: b.cursorX, y: b.cursorY },
          expected,
          lengths: logicalGroup(terminal).lengths,
          text,
        });
      }
    }
    terminal.dispose();
    expect(failures, JSON.stringify(failures[0])).toEqual([]);
  });

  it('after widening a wrapped prompt into one row, typing lands at the prompt end', async () => {
    const terminal = new Terminal({
      cols: 40,
      rows: 12,
      scrollback: 1000,
      allowProposedApi: true,
      reflowCursorLine: true,
    });
    installCursorLineReflowPatch(terminal);
    const prompt = 'PS E:\\AI-DIGITAL-LIFE\\Git-Test-Repository-worktrees\\feature-no-upstream-3>';
    await new Promise<void>((resolve) => terminal.write(prompt, resolve));
    expect(logicalText(terminal)).toBe(prompt);
    expect(view(terminal).cursorY).toBe(1);

    terminal.resize(100, 12);
    const widened = view(terminal);
    expect(logicalText(terminal)).toBe(prompt);
    expect({ x: widened.cursorX, y: widened.cursorY }).toEqual({ x: prompt.length, y: 0 });

    await new Promise<void>((resolve) => terminal.write('clear', resolve));
    expect(logicalText(terminal)).toBe(`${prompt}clear`);
    expect(widened.cursorX).toBe(prompt.length + 'clear'.length);
    terminal.dispose();
  });

  it('keeps the prompt end after widening when the buffer already has scrollback', async () => {
    const terminal = new Terminal({
      cols: 40,
      rows: 12,
      scrollback: 1000,
      allowProposedApi: true,
      reflowCursorLine: true,
    });
    installCursorLineReflowPatch(terminal);
    const prompt = 'PS E:\\AI-DIGITAL-LIFE\\Git-Test-Repository-worktrees\\feature-no-upstream-3>';
    for (let line = 0; line < 30; line += 1) {
      await new Promise<void>((resolve) => terminal.write(`output line ${line}\r\n`, resolve));
    }
    await new Promise<void>((resolve) => terminal.write(prompt, resolve));
    expect(view(terminal).baseY).toBeGreaterThan(0);
    expect(logicalText(terminal)).toBe(prompt);

    terminal.resize(100, 12);
    expect(logicalText(terminal)).toBe(prompt);
    expect(view(terminal).cursorX).toBe(prompt.length);

    await new Promise<void>((resolve) => terminal.write('clear', resolve));
    expect(logicalText(terminal)).toBe(`${prompt}clear`);
    expect(view(terminal).cursorX).toBe(prompt.length + 'clear'.length);
    terminal.dispose();
  });

  it('re-installs after RIS (rekey) so the reused terminal still remaps the cursor', async () => {
    const terminal = new Terminal({
      cols: 40,
      rows: 12,
      scrollback: 1000,
      allowProposedApi: true,
      reflowCursorLine: true,
    });
    installCursorLineReflowPatch(terminal);
    const prompt = 'PS E:\\AI-DIGITAL-LIFE\\Git-Test-Repository-worktrees\\feature-no-upstream-3>';
    await new Promise<void>((resolve) => terminal.write(prompt, resolve));
    const bufferBeforeReset = (terminal.buffer.active as unknown as { _buffer: unknown })._buffer;

    // rekey 的 RIS 会重建 Buffer；补丁必须对新 Buffer 重新安装一次。
    await new Promise<void>((resolve) => terminal.write('\x1bc', resolve));
    const bufferAfterReset = (terminal.buffer.active as unknown as { _buffer: unknown })._buffer;
    expect(bufferAfterReset).not.toBe(bufferBeforeReset);
    installCursorLineReflowPatch(terminal);

    await new Promise<void>((resolve) => terminal.write(prompt, resolve));
    terminal.resize(100, 12);
    expect(logicalText(terminal)).toBe(prompt);
    expect(view(terminal).cursorX).toBe(prompt.length);
    terminal.dispose();
  });

  it('does not patch a buffer missing required internal fields', () => {
    const base = {
      resize: () => {},
      x: 0,
      y: 0,
      ybase: 0,
      _cols: 80,
      lines: { get: () => undefined },
    };
    for (const field of ['resize', 'x', 'y', 'ybase', '_cols', 'lines'] as const) {
      const raw: Record<string, unknown> = { ...base };
      delete raw[field];
      const terminal = { buffer: { active: { _buffer: raw } } } as unknown as Terminal;
      expect(() => installCursorLineReflowPatch(terminal), field).not.toThrow();
      expect(raw.__adlCursorReflowPatched, field).toBeUndefined();
    }
  });
});
