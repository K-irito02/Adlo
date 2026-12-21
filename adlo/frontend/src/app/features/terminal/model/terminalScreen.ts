import type {
  TerminalCell,
  TerminalColors,
  TerminalCursor,
  TerminalImagePlacement,
  TerminalRenderFrame,
  TerminalRgb,
  TerminalRow,
} from '@shared/ipc/terminal-protocol';

const DEFAULT_COLORS: TerminalColors = {
  background: { r: 12, g: 12, b: 12 },
  foreground: { r: 212, g: 212, b: 212 },
  cursor: { r: 212, g: 212, b: 212 },
  cursorHasValue: false,
};

function blankCell(fg: TerminalRgb, bg: TerminalRgb): TerminalCell {
  return { text: '', flags: 0, fg, bg, underlineColor: undefined, selected: false };
}

function blankRow(y: number, cols: number, colors: TerminalColors): TerminalRow {
  const cells = Array.from({ length: cols }, () => blankCell(colors.foreground, colors.background));
  return { y, dirty: false, cells };
}

/**
 * 终端屏幕状态：消费后端全量首帧与脏行差分帧，保留服务端已解析的样式/选区/颜色。
 *
 * 只承载可见视口（后端 render state 语义）；不重新解析 VT。
 */
export class TerminalScreen {
  cols = 80;
  rows = 24;
  cursor: TerminalCursor = {
    viewportX: 0,
    viewportY: 0,
    viewportHasValue: false,
    wideTail: false,
    visible: true,
    blinking: false,
    passwordInput: false,
    style: 'block',
  };
  colors: TerminalColors = DEFAULT_COLORS;
  rowsData: TerminalRow[] = [];
  images: TerminalImagePlacement[] = [];
  imagePlacementsGeneration = 0;
  revision = 0;
  /** 本次 applyFrame 实际变更的行（供增量重绘使用）；空数组表示需全量重绘。 */
  dirtyRows: number[] = [];

  constructor(cols = 80, rows = 24) {
    this.cols = cols;
    this.rows = rows;
    this.rowsData = Array.from({ length: rows }, (_, y) => blankRow(y, cols, this.colors));
  }

  applyFrame(frame: TerminalRenderFrame): void {
    const resized = frame.cols !== this.cols || frame.rows !== this.rows;
    const resetGrid = frame.full || resized;
    if (frame.colors.palette) {
      this.colors = { ...frame.colors, palette: frame.colors.palette };
    } else {
      this.colors = {
        ...this.colors,
        background: frame.colors.background,
        foreground: frame.colors.foreground,
        cursor: frame.colors.cursor,
        cursorHasValue: frame.colors.cursorHasValue,
      };
    }
    this.cursor = { ...frame.cursor };
    this.images = frame.images;
    this.imagePlacementsGeneration = frame.imagePlacementsGeneration;

    const normalizeCells = (cells: TerminalCell[]): TerminalCell[] => {
      if (cells.length === this.cols) {
        return cells;
      }
      if (cells.length > this.cols) {
        return cells.slice(0, this.cols);
      }
      while (cells.length < this.cols) {
        cells.push(blankCell(this.colors.foreground, this.colors.background));
      }
      return cells;
    };

    const nextDirty: number[] = [];
    if (resetGrid) {
      this.cols = frame.cols;
      this.rows = frame.rows;
      const nextRows = new Array<TerminalRow | undefined>(frame.rows);
      for (const row of frame.rowsData) {
        if (!Number.isInteger(row.y) || row.y < 0 || row.y >= this.rows) {
          continue;
        }
        nextRows[row.y] = {
          y: row.y,
          dirty: row.dirty,
          selection: row.selection,
          cells: normalizeCells(row.cells),
        };
      }
      for (let y = 0; y < frame.rows; y += 1) {
        if (!nextRows[y]) {
          nextRows[y] = blankRow(y, frame.cols, this.colors);
        }
      }
      this.rowsData = nextRows as TerminalRow[];
      this.dirtyRows = [];
    } else {
      this.dirtyRows = [];
      for (const row of frame.rowsData) {
        if (!Number.isInteger(row.y) || row.y < 0 || row.y >= this.rows) {
          continue;
        }
        this.rowsData[row.y] = {
          y: row.y,
          dirty: row.dirty,
          selection: row.selection,
          cells: normalizeCells(row.cells),
        };
        nextDirty.push(row.y);
      }
    }
    if (frame.full || resized) {
      this.revision += 1;
    } else if (nextDirty.length > 0) {
      this.dirtyRows = nextDirty;
      this.revision += 1;
    } else if (frame.dirty !== 0) {
      this.revision += 1;
    }
  }

  rowText(y: number): string {
    const row = this.rowsData[y];
    if (!row) {
      return '';
    }
    return row.cells
      .map((cell) => (cell.text === '' ? ' ' : cell.text))
      .join('')
      .trimEnd();
  }

  visibleText(): string[] {
    const lines: string[] = [];
    for (let y = 0; y < this.rows; y += 1) {
      lines.push(this.rowText(y));
    }
    return lines;
  }
}
