import type { Terminal } from '@xterm/xterm';

/**
 * xterm.js 光标行 reflow 的运行时补丁（xterm 6.0.0）。
 *
 * 背景（上游缺陷，2026-12 仍 Open）：
 * - #6130：缩窄时 Buffer 先按新列宽截断行、再决定「跳过光标行 reflow」，于是光标行
 *   （shell 提示符）的尾部会丢失（#6130 的复现步骤）；
 * - #5295：打开 `reflowCursorLine` 可以避免丢内容，但 xterm 只合并/拆分行，
 *   **不会移动光标列**。
 *
 * 做法：在 `Buffer.resize` 外层记录光标在「逻辑行」里的单元格偏移，原 resize 完成后
 * 按新列宽把光标放回同一逻辑偏移。`reflowCursorLine` 由终端池为实时实例打开
 * （离屏测量实例不打开，见 terminalXtermPool 的 Terminal 构造参数），因此光标行内容
 * 由 xterm 自己无损重排，我们只补它漏掉的光标位置。
 *
 * 为什么不用 pnpm patch 直接改包：`@xterm/xterm` 的运行时产物是 345KB 的压缩 bundle，
 * 在里面硬改 reflow 既难审阅也难升级；这里只依赖 Buffer 的稳定内部字段
 * （`x/y/ybase/lines/_cols/resize/_optionsService`），并在安装时校验这些字段：
 * 缺失时静默跳过（不包装 resize），不影响终端可用性。真实 xterm 的 1 列步进
 * 回归用例锁定行为（`__tests__/xtermCursorReflow.test.ts`）。
 */

interface BufferLineLike {
  readonly isWrapped: boolean;
  getTrimmedLength(): number;
}

interface RawBufferLike {
  x: number;
  y: number;
  ybase: number;
  _cols: number;
  resize(newCols: number, newRows: number): void;
  lines: { readonly length: number; get(y: number): BufferLineLike | undefined };
  _optionsService?: { rawOptions?: { reflowCursorLine?: boolean } };
}

interface BufferApiViewLike {
  /** `BufferApiView` 内部持有的原始 Buffer（非公开 API）。 */
  _buffer?: RawBufferLike;
}

function lineCellLength(line: BufferLineLike | undefined, cols: number): number {
  if (!line) {
    return 0;
  }
  return Math.max(0, Math.min(cols, line.getTrimmedLength()));
}

interface LogicalGroup {
  start: number;
  end: number;
  lengths: number[];
  total: number;
}

/** 以绝对行号计算光标所在软换行逻辑行（start/end 为绝对行）。 */
function resolveGroup(buffer: RawBufferLike, cols: number): LogicalGroup {
  // 缓冲区末尾之外没有有效行：CircularList.get 为性能不做越界检查，越界会返回
  // 环形数组里的陈旧行。reflow 缩表后（lines.length 变小）向下走会把这条陈旧行
  // 误当成 wrapped 延续，导致光标被放到视口最后一行的行首（用户 2026-12-12 反馈）。
  const maxAbs = Math.max(0, buffer.lines.length - 1);
  const cursorAbs = Math.min(buffer.ybase + buffer.y, maxAbs);
  let start = cursorAbs;
  for (let guard = 0; guard < 10_000 && start > 0; guard += 1) {
    if (!buffer.lines.get(start)?.isWrapped) {
      break;
    }
    start -= 1;
  }
  let end = start;
  for (let guard = 0; guard < 10_000 && end < maxAbs; guard += 1) {
    if (!buffer.lines.get(end + 1)?.isWrapped) {
      break;
    }
    end += 1;
  }
  const lengths: number[] = [];
  let total = 0;
  for (let row = start; row <= end; row += 1) {
    const length = lineCellLength(buffer.lines.get(row), cols);
    lengths.push(length);
    total += length;
  }
  return { start, end, lengths, total };
}

/** 光标在逻辑行内的单元格偏移；在行尾（含 pending-wrap）时取整行内容长度。 */
function readCursorOffset(buffer: RawBufferLike, cols: number, group: LogicalGroup): number {
  const cursorAbs = Math.min(buffer.ybase + buffer.y, group.end);
  const index = cursorAbs - group.start;
  const lastLen = group.lengths[group.lengths.length - 1] ?? 0;
  const atLineEnd = cursorAbs === group.end && buffer.x >= Math.min(lastLen, Math.max(cols - 1, 0));
  if (atLineEnd) {
    return group.total;
  }
  let offset = buffer.x;
  for (let i = 0; i < index; i += 1) {
    offset += group.lengths[i] ?? 0;
  }
  return offset;
}

/** 按逻辑偏移把光标放到 reflow 后的逻辑行里。 */
function applyCursorOffset(
  buffer: RawBufferLike,
  offset: number,
  cols: number,
  rows: number,
): void {
  const group = resolveGroup(buffer, cols);
  let targetRow = group.end;
  let targetCol = group.lengths[group.lengths.length - 1] ?? 0;
  if (offset > 0 && offset < group.total) {
    let acc = 0;
    for (let i = 0; i < group.lengths.length; i += 1) {
      const length = group.lengths[i] ?? 0;
      if (offset < acc + length) {
        targetRow = group.start + i;
        targetCol = offset - acc;
        break;
      }
      acc += length;
    }
  } else if (targetCol >= cols) {
    // 逻辑行恰好填满最后一行：停在最后一列（xterm 的 pending-wrap 位置）。
    targetCol = cols - 1;
  }
  buffer.x = Math.max(0, Math.min(cols - 1, targetCol));
  const visibleRow = targetRow - buffer.ybase;
  buffer.y = Math.max(0, Math.min(rows - 1, visibleRow));
}

/**
 * 给一个 Terminal 实例安装光标行 reflow 补丁（幂等）。
 * 必须在首次 `resize()` 之前调用（acquire 创建实例后立刻调用）；RIS/rekey 重建
 * Buffer 后需对新 Buffer 重新调用一次。
 */
export function installCursorLineReflowPatch(terminal: Terminal): void {
  const view = (terminal as { buffer?: { active?: BufferApiViewLike } }).buffer?.active;
  const raw = view?._buffer;
  if (
    !raw ||
    typeof raw.resize !== 'function' ||
    typeof raw.x !== 'number' ||
    typeof raw.y !== 'number' ||
    typeof raw.ybase !== 'number' ||
    typeof raw._cols !== 'number' ||
    typeof raw.lines?.get !== 'function'
  ) {
    return;
  }
  const marked = raw as RawBufferLike & { __adlCursorReflowPatched?: boolean };
  if (marked.__adlCursorReflowPatched) {
    return;
  }
  marked.__adlCursorReflowPatched = true;
  const originalResize = raw.resize;
  raw.resize = function patchedResize(this: RawBufferLike, newCols: number, newRows: number) {
    const reflowCursorLine = this._optionsService?.rawOptions?.reflowCursorLine === true;
    if (!reflowCursorLine || this._cols === newCols) {
      originalResize.call(this, newCols, newRows);
      return;
    }
    const oldCols = this._cols;
    // 必须在 resize 内「光标列被钳到新宽度」之前读取偏移：pending-wrap 时
    // resize 会先把 x 从 cols-1 钳到 newCols-1，之后再读会少算一格。
    const offset = readCursorOffset(this, oldCols, resolveGroup(this, oldCols));
    originalResize.call(this, newCols, newRows);
    applyCursorOffset(this, offset, newCols, newRows);
  };
}
