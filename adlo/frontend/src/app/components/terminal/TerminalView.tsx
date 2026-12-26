import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useTCopy } from '@i18n/useTCopy';
import { useAppStore } from '@stores/slicedStore';
import { clampTerminalFontSize } from '@stores/slices/terminalSliceTypes';
import { EMPTY_KEYBINDS, matchesKeybind } from '@shared/keybinds';
import type { PtyControlEvent } from '@shared/ipc/pty';
import type { TerminalRenderFrame } from '@shared/ipc/terminal-protocol';
import { TerminalScreen } from '@features/terminal/model/terminalScreen';
import { TerminalImageCache } from '@features/terminal/model/terminalImageCache';
import { textColumns } from '@features/terminal/model/terminalGlyphWidth';
import { resolveTerminalCursor } from '@features/terminal/model/terminalCursor';
import {
  measureTerminalMetrics,
  readTerminalFontFamilyFromCss,
  readTerminalRenderTheme,
  type TerminalFontConfig,
  type TerminalMetrics,
  type TerminalRenderTheme,
} from '@features/terminal/renderer/terminalFont';
import {
  createTerminalRenderer,
  type TerminalRendererOptions,
} from '@features/terminal/renderer/terminalRenderer';
import type { TerminalRenderer } from '@features/terminal/renderer/terminalRendererTypes';
import type { TerminalSearchHighlight } from '@features/terminal/renderer/terminalRendererTypes';
import {
  TerminalCanvas2dRenderer,
  parseCssColor,
} from '@features/terminal/renderer/terminalCanvas2dRenderer';
import {
  cellFromClientPoint,
  clampSelectionPoint,
  lineSelectionAt,
  linkAtCell,
  selectionText,
  wordSelectionAt,
  type TerminalSelection,
} from '@features/terminal/model/terminalSelection';
import { defaultKeybindOf, TERMINAL_SEARCH_COMMAND_ID } from '../../commands/defaultCommands';
import { TerminalResizeController } from '@features/terminal/terminalResizeController';
import { shouldFitTerminal } from '@features/terminal/terminalFitGuard';
import { keyboardEventToPtyKey } from '@features/terminal/terminalInput';
import {
  createBridgeTerminalTransport,
  type TerminalTransport,
} from '@features/terminal/terminalTransport';
import {
  dropSessionCounters,
  recordOutputFlush,
  recordOutputFrame,
  recordTerminalComposingSkip,
  recordTerminalComposition,
  recordTerminalFocus,
  recordTerminalInputKey,
  recordTerminalInputText,
  recordTerminalPaste,
  recordTerminalRenderState,
  recordTerminalRendererFallback,
  recordTerminalRendererResize,
  recordTerminalResizeRequest,
  setTerminalSessionHidden,
  setTerminalSessionRendererKind,
} from '@features/terminal/terminalPerfCounters';

const EMPTY_SEARCH_RESULT = {
  total: 0,
  index: null as number | null,
};

interface PendingRelease {
  expectedRow: number;
  previewOffset: number;
  timer: ReturnType<typeof setTimeout>;
}

interface ScrollbarViewState {
  total: number;
  offset: number;
  len: number;
  mouseTracking: boolean;
}

interface ScrollbarDragState {
  pointerId: number;
  startY: number;
  startOffset: number;
  trackHeight: number;
  maxOffset: number;
  previewOffset: number;
  lastSentRow: number | null;
  rafId: number | null;
}

const SEMANTIC_UPDATE_INTERVAL_MS = 150;
/** 松手后等待后端确认目标行的兜底超时（ms）；确认前保持本地预览避免拇指回弹。 */
const SCROLLBAR_RELEASE_TIMEOUT_MS = 500;
/** 垂直滚动条拖拽灵敏度：比 1:1 略快，便于小拇指长距离滚动（对标用户体感调整）。 */
const SCROLLBAR_DRAG_GAIN = 1.5;
/** 光标闪烁半周期（ms），与 Ghostty cursor blink 默认 600ms 一致。 */
const CURSOR_BLINK_INTERVAL_MS = 600;

function estimateFrameBytes(frame: TerminalRenderFrame): number {
  let bytes = 0;
  for (const row of frame.rowsData) {
    for (const cell of row.cells) {
      bytes += cell.text.length;
    }
  }
  return bytes;
}

function mouseMods(event: React.PointerEvent | React.WheelEvent): string[] {
  const mods: string[] = [];
  if (event.ctrlKey) {
    mods.push('ctrl');
  }
  if (event.shiftKey) {
    mods.push('shift');
  }
  if (event.altKey) {
    mods.push('alt');
  }
  if (event.metaKey) {
    mods.push('super');
  }
  return mods;
}

function mouseButtonName(button: number): 'left' | 'middle' | 'right' | undefined {
  if (button === 0) {
    return 'left';
  }
  if (button === 1) {
    return 'middle';
  }
  if (button === 2) {
    return 'right';
  }
  return undefined;
}

function searchMatchToSelection(match: {
  start: { x: number; y: number };
  end: { x: number; y: number };
}): TerminalSelection {
  return {
    start: { col: match.start.x, row: match.start.y },
    end: { col: match.end.x, row: match.end.y },
  };
}

function clipboardHasImageOrFile(clipboardData: DataTransfer | null): boolean {
  if (!clipboardData) {
    return false;
  }
  const types = Array.from(clipboardData.types ?? []);
  if (types.some((type) => type.startsWith('image/') || type === 'Files')) {
    return true;
  }
  const items = Array.from(clipboardData.items ?? []);
  if (items.some((item) => item.kind === 'file' || item.type.startsWith('image/'))) {
    return true;
  }
  return Array.from(clipboardData.files ?? []).length > 0;
}

/** 后端 OSC 22 鼠标形状（W3C 名称）映射到 CSS cursor 关键字。 */
const MOUSE_SHAPE_CURSORS = new Set([
  'default',
  'context-menu',
  'help',
  'pointer',
  'progress',
  'wait',
  'cell',
  'crosshair',
  'text',
  'vertical-text',
  'alias',
  'copy',
  'move',
  'no-drop',
  'not-allowed',
  'grab',
  'grabbing',
  'all-scroll',
  'col-resize',
  'row-resize',
  'n-resize',
  'e-resize',
  's-resize',
  'w-resize',
  'ne-resize',
  'nw-resize',
  'se-resize',
  'sw-resize',
  'ew-resize',
  'ns-resize',
  'nesw-resize',
  'nwse-resize',
  'zoom-in',
  'zoom-out',
]);

function mouseShapeToCssCursor(shape: string): string {
  return MOUSE_SHAPE_CURSORS.has(shape) ? shape : 'default';
}

/** 配对 keydown press/repeat 与 keyup release 的物理键标识。 */
function keyPressId(event: KeyboardEvent): string {
  const code = event.code;
  if (code !== '' && code !== 'Unidentified') {
    return code;
  }
  return `key:${event.key.toLowerCase()}`;
}

function estimatePreeditColumns(text: string): number {
  return Math.max(1, textColumns(text));
}

function resolveImeCursorCell(screen: TerminalScreen): { col: number; row: number } {
  const cursor = screen.cursor;
  return {
    col: cursor.viewportHasValue
      ? Math.max(0, Math.min(Math.max(0, screen.cols - 1), cursor.viewportX))
      : 0,
    row: cursor.viewportHasValue
      ? Math.max(0, Math.min(Math.max(0, screen.rows - 1), cursor.viewportY))
      : 0,
  };
}

interface TerminalViewProps {
  sessionId: string | null;
  className?: string;
  hostVisible?: boolean;
  isActive?: boolean;
  /** 测试接缝：覆盖字体族/字号（生产由 store 与 CSS 字体变量驱动）。 */
  fontFamily?: string;
  fontSize?: number;
  /** 测试/宿主注入：不传时使用 window.digitalLife.pty 桥。 */
  transport?: TerminalTransport;
  /** 测试接缝：覆盖渲染器创建。 */
  rendererOptions?: TerminalRendererOptions;
  onResize?: (cols: number, rows: number, cellWidth?: number, cellHeight?: number) => void;
}

export function TerminalView({
  sessionId,
  className,
  hostVisible = true,
  isActive = true,
  fontFamily,
  fontSize,
  transport,
  rendererOptions,
  onResize,
}: TerminalViewProps) {
  const { t, formatT } = useTCopy();
  const storeFontSize = useAppStore((s) => s.terminalFontSize);
  const keybinds = useAppStore((s) => s.appInfo?.config?.keybinds ?? EMPTY_KEYBINDS);
  const searchKeybind =
    keybinds[TERMINAL_SEARCH_COMMAND_ID] ?? defaultKeybindOf(TERMINAL_SEARCH_COMMAND_ID);
  const searchKeybindRef = useRef(searchKeybind);
  searchKeybindRef.current = searchKeybind;
  const effectiveFontSize = clampTerminalFontSize(fontSize ?? storeFontSize);
  const effectiveFontFamily = useMemo(
    () => fontFamily ?? readTerminalFontFamilyFromCss(),
    [fontFamily],
  );
  const fontConfig = useMemo<TerminalFontConfig>(
    () => ({ fontFamily: effectiveFontFamily, fontSize: effectiveFontSize, ligatures: true }),
    [effectiveFontFamily, effectiveFontSize],
  );

  const containerRef = useRef<HTMLDivElement | null>(null);
  const hostRef = useRef<HTMLDivElement | null>(null);
  const inputRef = useRef<HTMLTextAreaElement | null>(null);
  const preeditOverlayRef = useRef<HTMLDivElement | null>(null);
  const preeditCaretRef = useRef<HTMLSpanElement | null>(null);
  const preeditTextRef = useRef('');
  const composingRef = useRef(false);
  const ignoreCompositionEndRef = useRef(false);
  const imeCommitGuardRef = useRef(false);
  const [preeditText, setPreeditText] = useState('');
  const [preeditCaret, setPreeditCaret] = useState(0);
  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const searchOpenRef = useRef(false);
  const searchQueryRef = useRef('');
  const searchHighlightRef = useRef<TerminalSearchHighlight | null>(null);
  const [searchOpen, setSearchOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState('');
  const [searchResult, setSearchResult] = useState(EMPTY_SEARCH_RESULT);
  const [focused, setFocused] = useState(false);
  const [inputFocused, setInputFocused] = useState(false);
  const [windowFocused, setWindowFocused] = useState(true);
  const terminalInputFocusedRef = useRef(false);
  const windowFocusedRef = useRef(true);
  const isActiveRef = useRef(isActive);
  const sentFocusRef = useRef(false);
  const cursorBlinkVisibleRef = useRef(true);
  const cursorBlinkTimerRef = useRef<ReturnType<typeof setInterval> | null>(null);
  const resetCursorBlinkRef = useRef<() => void>(() => {});
  /** 终端通过 OSC 22 请求的指针形状（null = 尚未收到请求）。 */
  const terminalMouseShapeRef = useRef<string | null>(null);
  const hoverLinkRef = useRef(false);
  /** 已向 PTY 发送 press/repeat 的物理键，用于避免向 win32 应用发送无配对 release。 */
  const pressedKeyIdsRef = useRef<Set<string>>(new Set());
  const semanticLayerRef = useRef<HTMLDivElement | null>(null);
  const semanticRowsRef = useRef<HTMLDivElement | null>(null);
  const semanticTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const semanticLastUpdateRef = useRef(0);
  const semanticLastTextRef = useRef('');
  const semanticLastCursorRef = useRef('');
  const screenRef = useRef<TerminalScreen>(new TerminalScreen());
  const imageCacheRef = useRef<TerminalImageCache | null>(null);
  if (imageCacheRef.current === null) {
    imageCacheRef.current = new TerminalImageCache();
  }
  const sessionIdRef = useRef(sessionId);
  const perfSessionIdRef = useRef('');
  const perfPendingBytesRef = useRef(0);
  const perfPendingFlushRef = useRef(false);
  const perfCanvasGeometryRef = useRef<{ width: number; height: number; dpr: number } | null>(null);
  const rendererRef = useRef<TerminalRenderer | null>(null);
  const metricsRef = useRef<TerminalMetrics>(measureTerminalMetrics(fontConfig));
  const fontConfigRef = useRef(fontConfig);
  fontConfigRef.current = fontConfig;
  const themeRef = useRef<TerminalRenderTheme>(readTerminalRenderTheme());
  const rafRef = useRef<number | null>(null);
  const dirtyRef = useRef(true);
  const hostVisibleRef = useRef(hostVisible);
  const transportRef = useRef<TerminalTransport | null>(null);
  const callbacksRef = useRef({ onResize });
  const selectionRef = useRef<TerminalSelection | null>(null);
  /** 后端最近确认的滚动条状态（权威，用于把本地预览行映射与回执对齐）。 */
  const scrollbarRef = useRef<ScrollbarViewState>({
    total: 0,
    offset: 0,
    len: 0,
    mouseTracking: false,
  });
  /** 当前渲染的滚动条状态（拖拽期间为本地浮点预览）。 */
  const scrollbarViewRef = useRef<ScrollbarViewState>({
    total: 0,
    offset: 0,
    len: 0,
    mouseTracking: false,
  });
  const [scrollbar, setScrollbar] = useState<ScrollbarViewState>({
    total: 0,
    offset: 0,
    len: 0,
    mouseTracking: false,
  });
  const [scrollbarDragging, setScrollbarDragging] = useState(false);
  const scrollbarDragRef = useRef<ScrollbarDragState | null>(null);
  const scrollbarReleaseRef = useRef<PendingRelease | null>(null);
  const wheelRafRef = useRef<number | null>(null);
  const pendingWheelDeltaRef = useRef(0);
  const lastThemeKeyRef = useRef('');
  const dragRef = useRef<{
    mode: 'select' | 'mouse';
    pointerId: number;
    button: string;
    anchorRow: number;
    anchorCol: number;
    moved: boolean;
    clickCount: number;
  } | null>(null);
  const lastClickRef = useRef({ time: 0, row: -1, col: -1, count: 0 });
  const [rendererKind, setRendererKind] = useState<TerminalRenderer['kind']>('canvas2d');

  callbacksRef.current = { onResize };
  hostVisibleRef.current = hostVisible;
  isActiveRef.current = isActive;
  sessionIdRef.current = sessionId;

  const effectiveTransport = useMemo<TerminalTransport | null>(() => {
    if (transport) {
      return transport;
    }
    if (!sessionId) {
      return null;
    }
    return createBridgeTerminalTransport(sessionId);
  }, [transport, sessionId]);
  transportRef.current = effectiveTransport;

  const syncTerminalFocus = useCallback((): void => {
    const next =
      terminalInputFocusedRef.current &&
      windowFocusedRef.current &&
      hostVisibleRef.current &&
      isActiveRef.current;
    if (sentFocusRef.current === next) {
      return;
    }
    sentFocusRef.current = next;
    transportRef.current?.sendFocus(next);
  }, []);

  const isHiddenNow = useCallback((): boolean => {
    if (!hostVisibleRef.current) {
      return true;
    }
    if (typeof document !== 'undefined' && document.hidden) {
      return true;
    }
    const host = hostRef.current;
    return Boolean(host && (host.clientWidth === 0 || host.clientHeight === 0));
  }, []);

  /** Anchors the hidden IME textarea and inline preedit overlay inside the terminal viewport. */
  const positionImeOverlays = useCallback((): void => {
    const host = hostRef.current;
    if (!host) {
      return;
    }
    const metrics = metricsRef.current;
    const screen = screenRef.current;
    const viewportWidth = Math.max(1, host.clientWidth);
    const viewportHeight = Math.max(1, host.clientHeight);
    const cellWidth = Math.max(1, metrics.cellWidth || 1);
    const cellHeight = Math.max(1, metrics.cellHeight || 1);
    const { col, row } = resolveImeCursorCell(screen);
    const cursorLeft = col * cellWidth;
    const cursorTop = row * cellHeight;

    const input = inputRef.current;
    if (input) {
      const inputHeight = Math.max(1, Math.min(cellHeight, viewportHeight));
      const maxTop = Math.max(0, viewportHeight - inputHeight);
      // 隐藏 textarea 铺满整行视口，用 paddingLeft 把文本/caret 锚定到光标列：
      // 组字文本横向增长时在 textarea 内部自然排布，不再用 1 格宽控件 + 反复
      // 重置 scrollLeft 触发 WebView2/TSF 候选框重定位；无关重绘也不再改写样式。
      const anchorLeft = Math.max(0, Math.min(Math.max(0, viewportWidth - cellWidth), cursorLeft));
      const nextTop = `${Math.max(0, Math.min(maxTop, cursorTop))}px`;
      const nextHeight = `${inputHeight}px`;
      const nextWidth = `${viewportWidth}px`;
      const nextPaddingLeft = `${anchorLeft}px`;
      const fontSize = `${metrics.fontSize}px`;
      const lineHeight = `${cellHeight}px`;
      if (input.style.left !== '0px') {
        input.style.left = '0px';
      }
      if (input.style.top !== nextTop) {
        input.style.top = nextTop;
      }
      if (input.style.width !== nextWidth) {
        input.style.width = nextWidth;
      }
      if (input.style.height !== nextHeight) {
        input.style.height = nextHeight;
      }
      if (input.style.paddingLeft !== nextPaddingLeft) {
        input.style.paddingLeft = nextPaddingLeft;
      }
      if (input.style.fontFamily !== metrics.fontFamily) {
        input.style.fontFamily = metrics.fontFamily;
      }
      if (input.style.fontSize !== fontSize) {
        input.style.fontSize = fontSize;
      }
      if (input.style.lineHeight !== lineHeight) {
        input.style.lineHeight = lineHeight;
      }
    }

    const overlay = preeditOverlayRef.current;
    if (overlay) {
      const text = preeditTextRef.current;
      if (!text) {
        if (overlay.style.display !== 'none') {
          overlay.style.display = 'none';
        }
      } else {
        if (overlay.style.display !== 'block') {
          overlay.style.display = 'block';
        }
        if (overlay.style.fontFamily !== metrics.fontFamily) {
          overlay.style.fontFamily = metrics.fontFamily;
        }
        const fontSize = `${metrics.fontSize}px`;
        if (overlay.style.fontSize !== fontSize) {
          overlay.style.fontSize = fontSize;
        }
        const lineHeight = `${cellHeight}px`;
        if (overlay.style.lineHeight !== lineHeight) {
          overlay.style.lineHeight = lineHeight;
        }
        const estimatedWidth = (estimatePreeditColumns(text) + 1) * cellWidth;
        const measuredWidth = overlay.offsetWidth > 0 ? overlay.offsetWidth : estimatedWidth;
        const clampedWidth = Math.min(measuredWidth, viewportWidth);
        const maxLeft = Math.max(0, viewportWidth - clampedWidth);
        const maxTop = Math.max(0, viewportHeight - Math.min(cellHeight, viewportHeight));
        const left = `${Math.max(0, Math.min(maxLeft, cursorLeft))}px`;
        const top = `${Math.max(0, Math.min(maxTop, cursorTop))}px`;
        const maxWidth = `${viewportWidth}px`;
        if (overlay.style.left !== left) {
          overlay.style.left = left;
        }
        if (overlay.style.top !== top) {
          overlay.style.top = top;
        }
        if (overlay.style.maxWidth !== maxWidth) {
          overlay.style.maxWidth = maxWidth;
        }
        const caret = preeditCaretRef.current;
        if (caret) {
          const caretWidth = `${cellWidth}px`;
          const caretHeight = `${cellHeight}px`;
          if (caret.style.width !== caretWidth) {
            caret.style.width = caretWidth;
          }
          if (caret.style.height !== caretHeight) {
            caret.style.height = caretHeight;
          }
        }
      }
    }
  }, []);

  const syncPreeditCaret = useCallback((): void => {
    if (!composingRef.current) {
      return;
    }
    const textarea = inputRef.current;
    if (!textarea) {
      return;
    }
    const text = preeditTextRef.current;
    const clampIndex = (value: number | null): number =>
      Math.max(
        0,
        Math.min(
          text.length,
          typeof value === 'number' && Number.isFinite(value) ? Math.trunc(value) : text.length,
        ),
      );
    const start = clampIndex(textarea.selectionStart);
    const end = clampIndex(textarea.selectionEnd);
    const caret = start === end ? start : textarea.selectionDirection === 'backward' ? start : end;
    setPreeditCaret((previous) => (previous === caret ? previous : caret));
  }, []);

  useLayoutEffect(() => {
    preeditTextRef.current = preeditText;
    positionImeOverlays();
  }, [preeditText, preeditCaret, positionImeOverlays]);

  useEffect(() => {
    if (!preeditText) {
      return;
    }
    const handleSelectionChange = (): void => {
      syncPreeditCaret();
    };
    document.addEventListener('selectionchange', handleSelectionChange);
    return () => document.removeEventListener('selectionchange', handleSelectionChange);
  }, [preeditText, syncPreeditCaret]);

  const updateSemanticLayer = useCallback((): void => {
    semanticTimerRef.current = null;
    if (isHiddenNow()) {
      return;
    }
    const rows = semanticRowsRef.current;
    const layer = semanticLayerRef.current;
    if (!rows || !layer) {
      return;
    }
    const screen = screenRef.current;
    const lines = screen.visibleText();
    const text = lines.join('\n');
    if (text !== semanticLastTextRef.current) {
      semanticLastTextRef.current = text;
      while (rows.children.length > lines.length) {
        rows.lastElementChild?.remove();
      }
      for (let y = 0; y < lines.length; y += 1) {
        let row = rows.children[y] as HTMLElement | undefined;
        if (!row) {
          row = document.createElement('div');
          row.setAttribute('role', 'listitem');
          row.setAttribute('data-semantic-row', String(y));
          rows.appendChild(row);
        }
        if (row.textContent !== lines[y]) {
          row.textContent = lines[y];
        }
      }
    }
    const cursor = screen.cursor;
    const cursorText = cursor.viewportHasValue
      ? `${cursor.viewportY + 1}:${cursor.viewportX + 1}`
      : '';
    if (cursorText !== semanticLastCursorRef.current) {
      semanticLastCursorRef.current = cursorText;
      if (cursorText) {
        layer.setAttribute('data-semantic-cursor', cursorText);
        layer.setAttribute(
          'aria-description',
          formatT(t, 'terminalCursorDescription', {
            row: cursor.viewportY + 1,
            col: cursor.viewportX + 1,
          }),
        );
      } else {
        layer.removeAttribute('data-semantic-cursor');
        layer.removeAttribute('aria-description');
      }
    }
    semanticLastUpdateRef.current = Date.now();
  }, [formatT, isHiddenNow, t]);

  const scheduleSemanticUpdate = useCallback((): void => {
    if (isHiddenNow()) {
      return;
    }
    if (semanticTimerRef.current !== null) {
      return;
    }
    const elapsed = Date.now() - semanticLastUpdateRef.current;
    if (semanticLastUpdateRef.current === 0 || elapsed >= SEMANTIC_UPDATE_INTERVAL_MS) {
      updateSemanticLayer();
      return;
    }
    const wait = SEMANTIC_UPDATE_INTERVAL_MS - elapsed;
    semanticTimerRef.current = setTimeout(() => {
      updateSemanticLayer();
    }, wait);
  }, [isHiddenNow, updateSemanticLayer]);

  // 语言切换时刷新光标描述文案（即使光标未移动）：取消待触发的旧语言节流 timer，
  // 重置更新时刻让新闭包立即写入新文案。
  useEffect(() => {
    if (semanticTimerRef.current !== null) {
      clearTimeout(semanticTimerRef.current);
      semanticTimerRef.current = null;
    }
    semanticLastCursorRef.current = '';
    semanticLastUpdateRef.current = 0;
    scheduleSemanticUpdate();
  }, [formatT, scheduleSemanticUpdate, t]);

  useEffect(
    () => () => {
      if (semanticTimerRef.current !== null) {
        clearTimeout(semanticTimerRef.current);
        semanticTimerRef.current = null;
      }
    },
    [],
  );

  const drawNow = useCallback((): void => {
    rafRef.current = null;
    if (dirtyRef.current) {
      themeRef.current = readTerminalRenderTheme();
    }
    if (isHiddenNow()) {
      dirtyRef.current = true;
      return;
    }
    const host = hostRef.current;
    const renderer = rendererRef.current;
    if (!host || !renderer) {
      return;
    }
    const rect = host.getBoundingClientRect();
    const width = rect.width > 0 ? rect.width : host.clientWidth;
    const height = rect.height > 0 ? rect.height : host.clientHeight;
    if (width <= 0 || height <= 0) {
      return;
    }
    if (sessionIdRef.current && !perfSessionIdRef.current) {
      perfSessionIdRef.current = sessionIdRef.current;
    }
    const perfSessionId = perfSessionIdRef.current;
    const liveDpr =
      typeof window !== 'undefined' ? window.devicePixelRatio || 1 : metricsRef.current.dpr;
    if (liveDpr !== metricsRef.current.dpr) {
      metricsRef.current = measureTerminalMetrics(fontConfigRef.current, liveDpr);
    }
    const metrics = metricsRef.current;
    renderer.resize(width, height, metrics.dpr);
    const previousGeometry = perfCanvasGeometryRef.current;
    if (
      !previousGeometry ||
      previousGeometry.width !== width ||
      previousGeometry.height !== height ||
      previousGeometry.dpr !== metrics.dpr
    ) {
      perfCanvasGeometryRef.current = { width, height, dpr: metrics.dpr };
      if (perfSessionId) {
        recordTerminalRendererResize(perfSessionId);
      }
    }
    const perfFlush = perfPendingFlushRef.current;
    const perfStartedAt = perfFlush ? performance.now() : 0;
    const cursorOverride = resolveTerminalCursor(screenRef.current.cursor, {
      focused: terminalInputFocusedRef.current && windowFocusedRef.current,
      blinkVisible: cursorBlinkVisibleRef.current,
      preedit: preeditTextRef.current.length > 0,
    });
    const activePreeditText = preeditTextRef.current;
    const preedit = activePreeditText
      ? {
          ...resolveImeCursorCell(screenRef.current),
          columns: estimatePreeditColumns(activePreeditText) + 1,
        }
      : null;
    renderer.render(
      screenRef.current,
      metrics,
      themeRef.current,
      selectionRef.current,
      searchHighlightRef.current,
      imageCacheRef.current?.resources(),
      cursorOverride,
      preedit,
    );
    recordTerminalRenderState(perfSessionId, {
      rendererKind: renderer.kind,
      cols: screenRef.current.cols,
      rows: screenRef.current.rows,
      viewportWidth: width,
      viewportHeight: height,
      dpr: metrics.dpr,
      cellWidth: metrics.cellWidth,
      cellHeight: metrics.cellHeight,
    });
    if (perfFlush) {
      const perfBytes = perfPendingBytesRef.current;
      perfPendingBytesRef.current = 0;
      perfPendingFlushRef.current = false;
      recordOutputFlush(
        perfSessionIdRef.current,
        perfBytes,
        Math.max(0, performance.now() - perfStartedAt),
      );
    }
    positionImeOverlays();
    dirtyRef.current = false;
  }, [isHiddenNow, positionImeOverlays]);

  const scheduleDraw = useCallback((): void => {
    dirtyRef.current = true;
    if (isHiddenNow()) {
      return;
    }
    if (rafRef.current !== null) {
      return;
    }
    rafRef.current = requestAnimationFrame(() => {
      drawNow();
    });
  }, [drawNow, isHiddenNow]);

  /**
   * 计算并应用终端宿主鼠标指针：
   * 非 mouseTracking 时链接优先；否则按 OSC 22 请求形状，未请求时文本区用 I-beam、
   * 应用接管鼠标（mouseTracking）用默认箭头，避免退出 TUI/模式切换后残留旧 cursor。
   */
  const applyHostCursor = useCallback((): void => {
    const host = hostRef.current;
    if (!host) {
      return;
    }
    const mouseTracking = scrollbarRef.current.mouseTracking;
    if (!mouseTracking && hoverLinkRef.current) {
      host.style.cursor = 'pointer';
      return;
    }
    const requested = terminalMouseShapeRef.current;
    if (requested !== null) {
      host.style.cursor = mouseShapeToCssCursor(requested);
      return;
    }
    host.style.cursor = mouseTracking ? 'default' : 'text';
  }, []);

  /** 重置光标闪烁相位为可见并重启节拍（光标移动/输入后保持可见，直到空闲满 600ms）。 */
  const resetCursorBlink = useCallback((): void => {
    resetCursorBlinkRef.current();
  }, []);

  const publishScrollbarView = useCallback((next: ScrollbarViewState): void => {
    const prev = scrollbarViewRef.current;
    if (
      prev.total === next.total &&
      prev.offset === next.offset &&
      prev.len === next.len &&
      prev.mouseTracking === next.mouseTracking
    ) {
      return;
    }
    scrollbarViewRef.current = next;
    setScrollbar(next);
  }, []);

  const clearScrollbarRelease = useCallback((): void => {
    const pending = scrollbarReleaseRef.current;
    if (!pending) {
      return;
    }
    clearTimeout(pending.timer);
    scrollbarReleaseRef.current = null;
    publishScrollbarView(scrollbarRef.current);
  }, [publishScrollbarView]);

  /**
   * 每帧至多触发一次：按最新本地预览位置更新拇指并把目标行提交后端。
   * 目标行未变化时不发 scroll 命令（对标 Ghostty `lastSentRow` 去重）。
   */
  const flushScrollbarDrag = useCallback(
    (drag: ScrollbarDragState): void => {
      if (drag.rafId !== null) {
        cancelAnimationFrame(drag.rafId);
        drag.rafId = null;
      }
      const confirmed = scrollbarRef.current;
      const maxOffset = Math.max(0, confirmed.total - confirmed.len);
      const preview = Math.max(0, Math.min(maxOffset, drag.previewOffset));
      drag.previewOffset = preview;
      const row = Math.max(0, Math.min(maxOffset, Math.round(preview)));
      if (row !== drag.lastSentRow) {
        drag.lastSentRow = row;
        if (selectionRef.current) {
          selectionRef.current = null;
          scheduleDraw();
        }
        transportRef.current?.scroll({ action: 'row', row });
      }
      publishScrollbarView({ ...confirmed, offset: preview });
    },
    [publishScrollbarView, scheduleDraw],
  );

  const scheduleScrollbarDragFlush = useCallback(
    (drag: ScrollbarDragState): void => {
      if (drag.rafId !== null) {
        return;
      }
      drag.rafId = requestAnimationFrame(() => {
        drag.rafId = null;
        if (scrollbarDragRef.current === drag) {
          flushScrollbarDrag(drag);
        }
      });
    },
    [flushScrollbarDrag],
  );

  const flushWheelScroll = useCallback((): void => {
    if (wheelRafRef.current !== null) {
      cancelAnimationFrame(wheelRafRef.current);
      wheelRafRef.current = null;
    }
    const delta = pendingWheelDeltaRef.current;
    pendingWheelDeltaRef.current = 0;
    if (delta !== 0) {
      transportRef.current?.scroll({ action: 'delta', delta });
    }
  }, []);

  const scheduleWheelFlush = useCallback((): void => {
    if (wheelRafRef.current !== null) {
      return;
    }
    wheelRafRef.current = requestAnimationFrame(() => {
      wheelRafRef.current = null;
      flushWheelScroll();
    });
  }, [flushWheelScroll]);

  // Renderer lifecycle: WebGL2 primary, Canvas2D fallback and context-loss fallback.
  useEffect(() => {
    const host = hostRef.current;
    if (!host) {
      return;
    }
    let disposed = false;
    const setRenderer = (renderer: TerminalRenderer): void => {
      rendererRef.current = renderer;
      setRendererKind(renderer.kind);
      if (sessionIdRef.current) {
        setTerminalSessionRendererKind(sessionIdRef.current, renderer.kind);
      }
      if (containerRef.current) {
        containerRef.current.dataset.renderer = renderer.kind;
      }
      scheduleDraw();
    };
    const fallbackToCanvas2d = (): void => {
      if (disposed) {
        return;
      }
      recordTerminalRendererFallback();
      try {
        rendererRef.current?.dispose();
      } catch {
        // ignore dispose failure after context loss
      }
      try {
        const fallback = new TerminalCanvas2dRenderer(host);
        setRenderer(fallback);
      } catch {
        // 测试/受限环境无 canvas 上下文：保持组件可交互，仅不绘制。
        rendererRef.current = null;
        setRendererKind('canvas2d');
        if (sessionIdRef.current) {
          setTerminalSessionRendererKind(sessionIdRef.current, 'none');
        }
        if (containerRef.current) {
          containerRef.current.dataset.renderer = 'canvas2d';
        }
      }
    };
    try {
      const renderer = createTerminalRenderer(host, {
        ...rendererOptions,
        onContextLost: fallbackToCanvas2d,
      });
      setRenderer(renderer);
    } catch {
      fallbackToCanvas2d();
    }
    return () => {
      disposed = true;
      imageCacheRef.current?.clear();
      if (rafRef.current !== null) {
        cancelAnimationFrame(rafRef.current);
        rafRef.current = null;
      }
      try {
        rendererRef.current?.dispose();
      } catch {
        // ignore
      }
      rendererRef.current = null;
    };
  }, [rendererOptions, scheduleDraw]);

  // Font metrics update and redraw.
  useEffect(() => {
    const dpr = typeof window !== 'undefined' ? window.devicePixelRatio || 1 : 1;
    metricsRef.current = measureTerminalMetrics(fontConfig, dpr);
    positionImeOverlays();
    scheduleDraw();
  }, [fontConfig, positionImeOverlays, scheduleDraw]);

  const syncThemeToTransport = useCallback((): void => {
    const activeTransport = transportRef.current;
    if (!activeTransport) {
      return;
    }
    const theme = readTerminalRenderTheme();
    const key = `${theme.background}|${theme.foreground}|${theme.cursor}`;
    if (key === lastThemeKeyRef.current) {
      return;
    }
    lastThemeKeyRef.current = key;
    const fg = parseCssColor(theme.foreground);
    const bg = parseCssColor(theme.background);
    const cursor = parseCssColor(theme.cursor);
    activeTransport.setTheme({
      foreground: [fg.r, fg.g, fg.b],
      background: [bg.r, bg.g, bg.b],
      cursor: [cursor.r, cursor.g, cursor.b],
    });
  }, []);

  // Theme changes via data-theme attribute.
  useEffect(() => {
    if (typeof MutationObserver === 'undefined' || typeof document === 'undefined') {
      return;
    }
    const observer = new MutationObserver(() => {
      themeRef.current = readTerminalRenderTheme();
      syncThemeToTransport();
      scheduleDraw();
    });
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme'],
    });
    return () => observer.disconnect();
  }, [scheduleDraw, syncThemeToTransport]);

  // Frames/events subscription.
  useEffect(() => {
    const activeTransport = effectiveTransport;
    if (!activeTransport) {
      return;
    }
    const onFrame = (frame: TerminalRenderFrame): void => {
      if (sessionId && frame.sessionId !== sessionId) {
        return;
      }
      const previousCursor = screenRef.current.cursor;
      screenRef.current.applyFrame(frame);
      const nextCursor = screenRef.current.cursor;
      if (
        previousCursor.viewportX !== nextCursor.viewportX ||
        previousCursor.viewportY !== nextCursor.viewportY ||
        previousCursor.viewportHasValue !== nextCursor.viewportHasValue ||
        previousCursor.wideTail !== nextCursor.wideTail ||
        previousCursor.visible !== nextCursor.visible ||
        previousCursor.blinking !== nextCursor.blinking ||
        previousCursor.style !== nextCursor.style
      ) {
        resetCursorBlink();
      }
      imageCacheRef.current?.prune(new Set(frame.images.map((placement) => placement.imageId)));
      const perfBytes = estimateFrameBytes(frame);
      perfSessionIdRef.current = frame.sessionId;
      perfPendingBytesRef.current += perfBytes;
      perfPendingFlushRef.current = true;
      recordOutputFrame(frame.sessionId, perfBytes);
      positionImeOverlays();
      scheduleSemanticUpdate();
      scheduleDraw();
    };
    const onEvent = (event: PtyControlEvent): void => {
      if (sessionId && event.sessionId !== sessionId) {
        return;
      }
      if (event.kind === 'scrollbar') {
        const next: ScrollbarViewState = {
          total: event.total,
          offset: event.offset,
          len: event.len,
          mouseTracking: event.mouseTracking,
        };
        scrollbarRef.current = next;
        applyHostCursor();
        const drag = scrollbarDragRef.current;
        if (drag) {
          // 拖动中不让后端旧 offset 覆盖本地预览（对标 Ghostty live scroll 不抢用户位置）。
          const maxOffset = Math.max(0, next.total - next.len);
          drag.previewOffset = Math.max(0, Math.min(maxOffset, drag.previewOffset));
          publishScrollbarView({ ...next, offset: drag.previewOffset });
          return;
        }
        const pending = scrollbarReleaseRef.current;
        if (pending) {
          if (next.offset === pending.expectedRow) {
            clearScrollbarRelease();
            publishScrollbarView(next);
          } else {
            const maxOffset = Math.max(0, next.total - next.len);
            publishScrollbarView({
              ...next,
              offset: Math.max(0, Math.min(maxOffset, pending.previewOffset)),
            });
          }
          return;
        }
        publishScrollbarView(next);
      } else if (event.kind === 'search') {
        if (!searchOpenRef.current || event.query !== searchQueryRef.current) {
          return;
        }
        const matches = (event.matches ?? []).map(searchMatchToSelection);
        const selected = event.selected ? searchMatchToSelection(event.selected) : null;
        searchHighlightRef.current = { matches, current: selected };
        setSearchResult({ total: event.total, index: event.index });
        scheduleDraw();
      } else if (event.kind === 'mouseShape') {
        terminalMouseShapeRef.current = event.shape;
        applyHostCursor();
      } else if (event.kind === 'image') {
        if (imageCacheRef.current?.apply(event)) {
          scheduleDraw();
        }
      }
    };
    lastThemeKeyRef.current = '';
    syncThemeToTransport();
    const unsubFrames = activeTransport.subscribeFrames(onFrame);
    const unsubEvents = activeTransport.subscribeEvents(onEvent);
    return () => {
      unsubFrames();
      unsubEvents();
    };
  }, [
    applyHostCursor,
    clearScrollbarRelease,
    effectiveTransport,
    positionImeOverlays,
    publishScrollbarView,
    resetCursorBlink,
    scheduleDraw,
    scheduleSemanticUpdate,
    sessionId,
    syncThemeToTransport,
  ]);

  // 终端输入焦点变化：失焦后光标显示静止空心块，聚焦后按 600ms 周期闪烁。
  useEffect(() => {
    const onWindowFocus = (): void => {
      windowFocusedRef.current = true;
      setWindowFocused(true);
      syncTerminalFocus();
    };
    const onWindowBlur = (): void => {
      pressedKeyIdsRef.current.clear();
      windowFocusedRef.current = false;
      setWindowFocused(false);
      syncTerminalFocus();
    };
    window.addEventListener('focus', onWindowFocus);
    window.addEventListener('blur', onWindowBlur);
    return () => {
      window.removeEventListener('focus', onWindowFocus);
      window.removeEventListener('blur', onWindowBlur);
    };
  }, [syncTerminalFocus]);

  useEffect(() => {
    const restart = (): void => {
      cursorBlinkVisibleRef.current = true;
      if (cursorBlinkTimerRef.current !== null) {
        clearInterval(cursorBlinkTimerRef.current);
        cursorBlinkTimerRef.current = null;
      }
      if (!inputFocused || !hostVisible || !windowFocused) {
        scheduleDraw();
        return;
      }
      cursorBlinkTimerRef.current = setInterval(() => {
        // 程序关闭光标闪烁（DEC mode 12 = off）时保持实心静止，不触发无意义重绘。
        if (!screenRef.current.cursor.blinking) {
          cursorBlinkVisibleRef.current = true;
          return;
        }
        cursorBlinkVisibleRef.current = !cursorBlinkVisibleRef.current;
        scheduleDraw();
      }, CURSOR_BLINK_INTERVAL_MS);
      scheduleDraw();
    };
    resetCursorBlinkRef.current = restart;
    restart();
    return () => {
      resetCursorBlinkRef.current = () => {};
      if (cursorBlinkTimerRef.current !== null) {
        clearInterval(cursorBlinkTimerRef.current);
        cursorBlinkTimerRef.current = null;
      }
    };
  }, [hostVisible, inputFocused, scheduleDraw, windowFocused]);

  // Session change resets screen state, selection, IME state and scrollbar state.
  useEffect(() => {
    if (sessionId) {
      perfSessionIdRef.current = sessionId;
      perfPendingBytesRef.current = 0;
      perfPendingFlushRef.current = false;
      perfCanvasGeometryRef.current = null;
      setTerminalSessionHidden(
        sessionId,
        !hostVisibleRef.current || (typeof document !== 'undefined' && document.hidden),
      );
    }
    return () => {
      if (sessionId) {
        dropSessionCounters(sessionId);
      }
    };
  }, [sessionId]);

  useEffect(() => {
    screenRef.current = new TerminalScreen();
    imageCacheRef.current?.clear();
    selectionRef.current = null;
    composingRef.current = false;
    preeditTextRef.current = '';
    ignoreCompositionEndRef.current = false;
    imeCommitGuardRef.current = false;
    setPreeditText('');
    setPreeditCaret(0);
    if (inputRef.current) {
      inputRef.current.value = '';
    }
    searchOpenRef.current = false;
    setSearchOpen(false);
    searchQueryRef.current = '';
    setSearchQuery('');
    searchHighlightRef.current = null;
    setSearchResult({ ...EMPTY_SEARCH_RESULT });
    terminalMouseShapeRef.current = null;
    hoverLinkRef.current = false;
    pressedKeyIdsRef.current.clear();
    if (hostRef.current) {
      hostRef.current.style.cursor = '';
    }
    const resetScrollbar = { total: 0, offset: 0, len: 0, mouseTracking: false };
    scrollbarRef.current = resetScrollbar;
    scrollbarViewRef.current = resetScrollbar;
    scrollbarDragRef.current = null;
    scrollbarReleaseRef.current = null;
    setScrollbar(resetScrollbar);
    setScrollbarDragging(false);
    if (wheelRafRef.current !== null) {
      cancelAnimationFrame(wheelRafRef.current);
      wheelRafRef.current = null;
    }
    pendingWheelDeltaRef.current = 0;
    semanticLastTextRef.current = '';
    semanticLastCursorRef.current = '';
    semanticLastUpdateRef.current = 0;
    resetCursorBlink();
    positionImeOverlays();
    scheduleSemanticUpdate();
    scheduleDraw();
    return () => {
      const drag = scrollbarDragRef.current;
      if (drag?.rafId != null) {
        cancelAnimationFrame(drag.rafId);
        drag.rafId = null;
      }
      scrollbarDragRef.current = null;
      clearScrollbarRelease();
      if (wheelRafRef.current !== null) {
        cancelAnimationFrame(wheelRafRef.current);
        wheelRafRef.current = null;
      }
      pendingWheelDeltaRef.current = 0;
    };
  }, [
    clearScrollbarRelease,
    positionImeOverlays,
    resetCursorBlink,
    scheduleDraw,
    scheduleSemanticUpdate,
    sessionId,
  ]);

  // Resize measurement -> per-rAF coalesced backend resize (continuous reflow, Ghostty-style).
  useEffect(() => {
    const host = hostRef.current;
    if (!host) {
      return;
    }
    const measureGrid = (): { cols: number; rows: number } | null => {
      const metrics = metricsRef.current;
      const rect = host.getBoundingClientRect();
      const width = rect.width > 0 ? rect.width : host.clientWidth;
      const height = rect.height > 0 ? rect.height : host.clientHeight;
      if (width <= 0 || height <= 0 || metrics.cellWidth <= 0 || metrics.cellHeight <= 0) {
        return null;
      }
      const cols = Math.max(1, Math.floor(width / metrics.cellWidth));
      const rows = Math.max(1, Math.floor(height / metrics.cellHeight));
      return { cols, rows };
    };
    const controller = new TerminalResizeController({
      canFit: () => host.isConnected && shouldFitTerminal(host),
      measure: measureGrid,
      apply: (dims) => {
        if (sessionIdRef.current) {
          recordTerminalResizeRequest(sessionIdRef.current);
        }
        const metrics = metricsRef.current;
        if (callbacksRef.current.onResize) {
          callbacksRef.current.onResize(
            dims.cols,
            dims.rows,
            metrics.cellWidth,
            metrics.cellHeight,
          );
        } else {
          transportRef.current?.resize(dims.cols, dims.rows, metrics.cellWidth, metrics.cellHeight);
        }
      },
    });
    const observer = new ResizeObserver(() => {
      // 每帧最多提交一次最新网格（controller 内 rAF 合并）；同时立即按宿主新尺寸
      // 重设 backing store 与 CSS 像素尺寸并重绘当前网格，避免旧尺寸画布被拉伸。
      controller.requestFit();
      scheduleDraw();
    });
    const onVisibilityOrResize = (): void => {
      if (!document.hidden) {
        controller.requestFit();
        scheduleDraw();
      }
    };
    observer.observe(host);
    document.addEventListener('visibilitychange', onVisibilityOrResize);
    window.addEventListener('resize', onVisibilityOrResize);
    controller.requestFit();
    return () => {
      observer.disconnect();
      document.removeEventListener('visibilitychange', onVisibilityOrResize);
      window.removeEventListener('resize', onVisibilityOrResize);
      controller.dispose();
    };
  }, [scheduleDraw, effectiveFontFamily, effectiveFontSize, sessionId]);

  // Visibility changes notify backend and redraw when visible again.
  useEffect(() => {
    const activeTransport = effectiveTransport;
    const hidden = !hostVisible || (typeof document !== 'undefined' && document.hidden);
    activeTransport?.setVisibility(hidden);
    if (sessionId) {
      setTerminalSessionHidden(sessionId, hidden);
    }
    if (hidden && semanticTimerRef.current !== null) {
      clearTimeout(semanticTimerRef.current);
      semanticTimerRef.current = null;
    }
    if (!hidden) {
      scheduleSemanticUpdate();
      scheduleDraw();
    }
    const onDocumentVisibility = (): void => {
      const nextHidden = !hostVisibleRef.current || document.hidden;
      transportRef.current?.setVisibility(nextHidden);
      if (sessionIdRef.current) {
        setTerminalSessionHidden(sessionIdRef.current, nextHidden);
      }
      if (nextHidden && semanticTimerRef.current !== null) {
        clearTimeout(semanticTimerRef.current);
        semanticTimerRef.current = null;
      }
      if (!nextHidden) {
        scheduleSemanticUpdate();
        scheduleDraw();
      }
    };
    document.addEventListener('visibilitychange', onDocumentVisibility);
    return () => document.removeEventListener('visibilitychange', onDocumentVisibility);
  }, [effectiveTransport, hostVisible, scheduleDraw, scheduleSemanticUpdate, sessionId]);

  const focusTerminal = useCallback((): void => {
    positionImeOverlays();
    inputRef.current?.focus({ preventScroll: true });
  }, [positionImeOverlays]);

  // 新会话/新传输：先向旧 transport 撤销焦点上报，再重置并补发当前焦点状态
  // （覆盖同一 textarea 跨 session 不重触发 focus，以及卸载/切会话后后台会话保持聚焦的情况）。
  useEffect(() => {
    sentFocusRef.current = false;
    syncTerminalFocus();
    return () => {
      if (!sentFocusRef.current) {
        return;
      }
      sentFocusRef.current = false;
      effectiveTransport?.sendFocus(false);
    };
  }, [effectiveTransport, sessionId, syncTerminalFocus]);

  // 切换标签 / 激活已存活窗格后把键盘焦点交还活动终端（查找栏打开时保留其焦点）。
  useEffect(() => {
    if (!sessionId || !isActive || !hostVisible || searchOpenRef.current) {
      return;
    }
    focusTerminal();
  }, [focusTerminal, hostVisible, isActive, sessionId]);

  useEffect(() => {
    syncTerminalFocus();
  }, [hostVisible, isActive, syncTerminalFocus]);

  const writeClipboard = useCallback((text: string): void => {
    if (!text) {
      return;
    }
    const fallback = (): void => {
      try {
        void navigator.clipboard?.writeText(text).catch(() => {});
      } catch {
        // ignore clipboard fallback failure
      }
    };
    try {
      const helper = document.createElement('textarea');
      helper.value = text;
      helper.style.position = 'fixed';
      helper.style.left = '-9999px';
      helper.style.opacity = '0';
      document.body.appendChild(helper);
      helper.select();
      const ok = typeof document.execCommand === 'function' && document.execCommand('copy');
      helper.remove();
      if (!ok) {
        fallback();
      }
    } catch {
      fallback();
    }
  }, []);

  const copySelection = useCallback((): boolean => {
    const selection = selectionRef.current;
    if (!selection) {
      return false;
    }
    const text = selectionText(screenRef.current, selection);
    if (!text) {
      return false;
    }
    writeClipboard(text);
    return true;
  }, [writeClipboard]);

  const openUrl = useCallback((url: string): void => {
    try {
      const external = typeof window !== 'undefined' ? window.digitalLife?.window : undefined;
      if (external?.openExternal) {
        void external.openExternal(url);
        return;
      }
      window.open(url, '_blank', 'noopener,noreferrer');
    } catch {
      // ignore external open failure
    }
  }, []);

  const pointerCell = useCallback((clientX: number, clientY: number) => {
    const host = hostRef.current;
    if (!host) {
      return { col: 0, row: 0 };
    }
    const rect = host.getBoundingClientRect();
    const metrics = metricsRef.current;
    const point = cellFromClientPoint(
      clientX,
      clientY,
      {
        left: rect.left,
        top: rect.top,
        width: rect.width,
        height: rect.height,
      },
      metrics.cellWidth,
      metrics.cellHeight,
    );
    return clampSelectionPoint(point, screenRef.current.cols, screenRef.current.rows);
  }, []);

  const sendMouseAt = useCallback(
    (
      event: React.PointerEvent | React.WheelEvent,
      action: 'press' | 'release' | 'motion',
      button?: string,
    ): void => {
      const host = hostRef.current;
      if (!host) {
        return;
      }
      const metrics = metricsRef.current;
      const rect = host.getBoundingClientRect();
      transportRef.current?.sendMouse({
        action,
        button: button as 'left' | 'right' | 'middle' | 'four' | 'five' | undefined,
        mods: mouseMods(event),
        x: Math.max(0, event.clientX - rect.left),
        y: Math.max(0, event.clientY - rect.top),
        geometry: {
          screenWidth: rect.width,
          screenHeight: rect.height,
          cellWidth: metrics.cellWidth,
          cellHeight: metrics.cellHeight,
          paddingTop: 0,
          paddingBottom: 0,
          paddingLeft: 0,
          paddingRight: 0,
        },
      });
    },
    [],
  );

  const handlePointerDown = useCallback(
    (event: React.PointerEvent<HTMLDivElement>): void => {
      // 终端的可编辑元素是隐藏 textarea（pointer-events: none），点击落在 canvas 宿主上。
      // 指针按下先程序聚焦 textarea；主按键同时取消默认动作，避免随后浏览器对不可聚焦
      // 宿主的默认 mousedown 聚焦把焦点移回 body（回归用例覆盖）。右键保留默认菜单。
      // onMouseDown 兜底兼容只派发鼠标事件的 WebView。
      clearScrollbarRelease();
      if (event.button === 0) {
        event.preventDefault();
      }
      focusTerminal();
      const host = hostRef.current;
      if (!host) {
        return;
      }
      event.stopPropagation();
      const cell = pointerCell(event.clientX, event.clientY);
      try {
        event.currentTarget.setPointerCapture?.(event.pointerId);
      } catch {
        // synthetic events / jsdom may not support pointer capture
      }
      if (scrollbarRef.current.mouseTracking) {
        const button = mouseButtonName(event.button) ?? 'left';
        dragRef.current = {
          mode: 'mouse',
          pointerId: event.pointerId,
          button,
          anchorRow: cell.row,
          anchorCol: cell.col,
          moved: false,
          clickCount: 1,
        };
        sendMouseAt(event, 'press', button);
        return;
      }
      if (event.button !== 0) {
        return;
      }
      const now = Date.now();
      const last = lastClickRef.current;
      const sameCell = last.row === cell.row && last.col === cell.col && now - last.time < 400;
      const clickCount = sameCell ? Math.min(3, last.count + 1) : 1;
      lastClickRef.current = { time: now, row: cell.row, col: cell.col, count: clickCount };
      if (clickCount === 2) {
        selectionRef.current = wordSelectionAt(screenRef.current, cell.row, cell.col);
      } else if (clickCount === 3) {
        selectionRef.current = lineSelectionAt(
          screenRef.current,
          cell.row,
          screenRef.current.cols - 1,
        );
      } else {
        selectionRef.current = {
          start: { row: cell.row, col: cell.col },
          end: { row: cell.row, col: cell.col },
        };
      }
      dragRef.current = {
        mode: 'select',
        pointerId: event.pointerId,
        button: 'left',
        anchorRow: cell.row,
        anchorCol: cell.col,
        moved: false,
        clickCount,
      };
      scheduleDraw();
    },
    [clearScrollbarRelease, focusTerminal, pointerCell, scheduleDraw, sendMouseAt],
  );

  const handlePointerMove = useCallback(
    (event: React.PointerEvent<HTMLDivElement>): void => {
      if (!hostRef.current) {
        return;
      }
      const drag = dragRef.current;
      const cell = pointerCell(event.clientX, event.clientY);
      if (drag?.mode === 'mouse') {
        if (cell.row !== drag.anchorRow || cell.col !== drag.anchorCol) {
          drag.moved = true;
          drag.anchorRow = cell.row;
          drag.anchorCol = cell.col;
        }
        sendMouseAt(event, 'motion', drag.button);
        return;
      }
      if (drag?.mode === 'select' && event.buttons !== 0) {
        if (cell.row !== drag.anchorRow || cell.col !== drag.anchorCol) {
          drag.moved = true;
        }
        if (drag.moved) {
          selectionRef.current = {
            start: { row: drag.anchorRow, col: drag.anchorCol },
            end: { row: cell.row, col: cell.col },
          };
          scheduleDraw();
        }
        return;
      }
      const link = linkAtCell(screenRef.current, cell.row, cell.col);
      hoverLinkRef.current = link !== null;
      if (scrollbarRef.current.mouseTracking) {
        sendMouseAt(event, 'motion');
        applyHostCursor();
        return;
      }
      applyHostCursor();
    },
    [applyHostCursor, pointerCell, scheduleDraw, sendMouseAt],
  );

  const handlePointerUp = useCallback(
    (event: React.PointerEvent<HTMLDivElement>): void => {
      const drag = dragRef.current;
      dragRef.current = null;
      if (!drag) {
        return;
      }
      if (drag.mode === 'mouse') {
        sendMouseAt(event, 'release', drag.button);
        return;
      }
      if (!drag.moved) {
        const cell = pointerCell(event.clientX, event.clientY);
        const link = linkAtCell(screenRef.current, cell.row, cell.col);
        if (link && drag.clickCount === 1) {
          openUrl(link.url);
          selectionRef.current = null;
          scheduleDraw();
        } else if (drag.clickCount === 1) {
          selectionRef.current = null;
          scheduleDraw();
        }
      }
    },
    [openUrl, pointerCell, scheduleDraw, sendMouseAt],
  );

  const handleWheel = useCallback(
    (event: React.WheelEvent<HTMLDivElement>): void => {
      event.preventDefault();
      clearScrollbarRelease();
      if (scrollbarRef.current.mouseTracking) {
        const button = event.deltaY < 0 ? 'four' : 'five';
        sendMouseAt(event, 'press', button);
        sendMouseAt(event, 'release', button);
        return;
      }
      if (selectionRef.current) {
        selectionRef.current = null;
        scheduleDraw();
      }
      const steps = Math.max(1, Math.min(10, Math.round(Math.abs(event.deltaY) / 40) || 1));
      const delta = (event.deltaY < 0 ? -1 : 1) * steps * 3;
      // 触控板/高刷滚轮事件的 delta 按帧合并，避免每个事件触发一帧后端全量重排。
      pendingWheelDeltaRef.current += delta;
      scheduleWheelFlush();
    },
    [clearScrollbarRelease, scheduleDraw, scheduleWheelFlush, sendMouseAt],
  );

  const handleScrollbarPointerDown = (event: React.PointerEvent<HTMLDivElement>): void => {
    event.preventDefault();
    event.stopPropagation();
    const target = event.currentTarget;
    const rect = target.getBoundingClientRect();
    if (rect.height <= 0) {
      return;
    }
    // 新的滚动条交互接管：先清理旧松手预览，再读取一致的起点（避免确认 offset 覆盖新预览）。
    clearScrollbarRelease();
    const view = scrollbarViewRef.current;
    const confirmed = scrollbarRef.current;
    const maxOffset = Math.max(0, view.total - view.len);
    const isThumb = (event.target as HTMLElement | null)?.dataset?.scrollbarThumb === 'true';
    let startOffset = view.offset;
    if (!isThumb) {
      const ratio = Math.max(0, Math.min(1, (event.clientY - rect.top) / rect.height));
      startOffset = ratio * maxOffset;
      // 轨道点击立即本地定位拇指（不比等后端回包），再由 rAF 合并提交目标行。
      publishScrollbarView({ ...view, offset: startOffset });
    }
    try {
      target.setPointerCapture?.(event.pointerId);
    } catch {
      // synthetic events may not support pointer capture
    }
    const drag: ScrollbarDragState = {
      pointerId: event.pointerId,
      startY: event.clientY,
      startOffset,
      trackHeight: rect.height,
      maxOffset,
      previewOffset: startOffset,
      lastSentRow:
        isThumb && Math.abs(view.offset - confirmed.offset) < 0.001
          ? Math.round(confirmed.offset)
          : null,
      rafId: null,
    };
    scrollbarDragRef.current = drag;
    setScrollbarDragging(true);
    if (!isThumb) {
      scheduleScrollbarDragFlush(drag);
    }
  };

  const handleScrollbarPointerMove = (event: React.PointerEvent<HTMLDivElement>): void => {
    const drag = scrollbarDragRef.current;
    if (!drag || drag.pointerId !== event.pointerId || drag.trackHeight <= 0) {
      return;
    }
    event.preventDefault();
    const deltaRows = ((event.clientY - drag.startY) / drag.trackHeight) * drag.maxOffset;
    const confirmed = scrollbarRef.current;
    const maxOffset = Math.max(0, confirmed.total - confirmed.len);
    drag.previewOffset = Math.max(
      0,
      Math.min(maxOffset, drag.startOffset + deltaRows * SCROLLBAR_DRAG_GAIN),
    );
    scheduleScrollbarDragFlush(drag);
  };

  const endScrollbarDrag = (event: React.PointerEvent<HTMLDivElement>): void => {
    const drag = scrollbarDragRef.current;
    if (!drag || drag.pointerId !== event.pointerId) {
      return;
    }
    scrollbarDragRef.current = null;
    flushScrollbarDrag(drag);
    setScrollbarDragging(false);
    const confirmed = scrollbarRef.current;
    if (drag.lastSentRow !== null && drag.lastSentRow !== confirmed.offset) {
      // 保持最终预览直到后端回执确认目标行，避免松手瞬间拇指被旧 offset 拉回。
      clearScrollbarRelease();
      const pending: PendingRelease = {
        expectedRow: drag.lastSentRow,
        previewOffset: drag.previewOffset,
        timer: setTimeout(() => {
          if (scrollbarReleaseRef.current !== pending) {
            return;
          }
          scrollbarReleaseRef.current = null;
          publishScrollbarView(scrollbarRef.current);
        }, SCROLLBAR_RELEASE_TIMEOUT_MS),
      };
      scrollbarReleaseRef.current = pending;
    } else {
      clearScrollbarRelease();
      publishScrollbarView(confirmed);
    }
  };

  const openSearch = useCallback((): void => {
    if (!hostVisibleRef.current) {
      return;
    }
    searchOpenRef.current = true;
    setSearchOpen(true);
    searchQueryRef.current = '';
    setSearchQuery('');
    searchHighlightRef.current = null;
    setSearchResult({ ...EMPTY_SEARCH_RESULT });
    transportRef.current?.search({ action: 'clear' });
    scheduleDraw();
  }, [scheduleDraw]);

  const closeSearch = useCallback(
    (restoreFocus: boolean): void => {
      searchOpenRef.current = false;
      setSearchOpen(false);
      searchQueryRef.current = '';
      setSearchQuery('');
      searchHighlightRef.current = null;
      setSearchResult({ ...EMPTY_SEARCH_RESULT });
      transportRef.current?.search({ action: 'clear' });
      scheduleDraw();
      if (restoreFocus) {
        positionImeOverlays();
        inputRef.current?.focus({ preventScroll: true });
      }
    },
    [positionImeOverlays, scheduleDraw],
  );

  const handleSearchQueryChange = useCallback(
    (value: string): void => {
      searchQueryRef.current = value;
      setSearchQuery(value);
      searchHighlightRef.current = null;
      setSearchResult({ ...EMPTY_SEARCH_RESULT });
      if (value) {
        transportRef.current?.search({ action: 'set', query: value });
      } else {
        transportRef.current?.search({ action: 'clear' });
      }
      scheduleDraw();
    },
    [scheduleDraw],
  );

  const handleSearchKeyDown = useCallback(
    (event: React.KeyboardEvent<HTMLInputElement>): void => {
      event.stopPropagation();
      if (event.key === 'Escape') {
        event.preventDefault();
        closeSearch(true);
        return;
      }
      if (event.key === 'Enter') {
        event.preventDefault();
        transportRef.current?.search({ action: event.shiftKey ? 'prev' : 'next' });
      }
    },
    [closeSearch],
  );

  useEffect(() => {
    if (!searchOpen) {
      return;
    }
    const input = searchInputRef.current;
    if (!input) {
      return;
    }
    input.focus({ preventScroll: true });
    input.select();
  }, [searchOpen]);

  useEffect(() => {
    if (!hostVisible && searchOpenRef.current) {
      closeSearch(false);
    }
  }, [hostVisible, closeSearch]);

  const handleKeyDown = useCallback(
    (event: React.KeyboardEvent<HTMLTextAreaElement>): void => {
      // 输入按键会让后端把滚动视口拉回底部；丢弃松手后未确认的本地滚动预览，避免挡住新 offset。
      clearScrollbarRelease();
      if (event.nativeEvent.isComposing || composingRef.current || event.keyCode === 229) {
        if (sessionIdRef.current) {
          recordTerminalComposingSkip(sessionIdRef.current);
        }
        if (composingRef.current) {
          queueMicrotask(syncPreeditCaret);
          if (typeof requestAnimationFrame === 'function') {
            requestAnimationFrame(syncPreeditCaret);
          }
        }
        return;
      }
      resetCursorBlink();
      const mod = event.ctrlKey || event.metaKey;
      const lower = event.key.toLowerCase();
      if (matchesKeybind(event.nativeEvent, searchKeybindRef.current)) {
        if (!hostVisibleRef.current) {
          return;
        }
        event.preventDefault();
        event.stopPropagation();
        openSearch();
        return;
      }
      const isC = lower === 'c' || event.code === 'KeyC';
      const isV = lower === 'v' || event.code === 'KeyV';
      const isCopy = (mod && isC) || (mod && event.key === 'Insert');
      const isPaste = (event.shiftKey && event.key === 'Insert') || (mod && isV);
      if (isPaste && !isCopy) {
        // 交给浏览器触发原生 paste 事件（不产生权限弹窗）。
        return;
      }
      if (isCopy) {
        event.preventDefault();
        const forceCopy = event.shiftKey || event.key === 'Insert';
        if (forceCopy) {
          copySelection();
          return;
        }
        if (mod && isC) {
          if (copySelection()) {
            return;
          }
          const input = keyboardEventToPtyKey(event.nativeEvent);
          if (input) {
            pressedKeyIdsRef.current.add(keyPressId(event.nativeEvent));
            transportRef.current?.sendKey(input);
            if (sessionIdRef.current) {
              recordTerminalInputKey(sessionIdRef.current, input.text?.length ?? 0);
            }
          }
        }
        return;
      }
      const input = keyboardEventToPtyKey(event.nativeEvent);
      if (!input) {
        return;
      }
      event.preventDefault();
      if (selectionRef.current) {
        selectionRef.current = null;
        scheduleDraw();
      }
      pressedKeyIdsRef.current.add(keyPressId(event.nativeEvent));
      transportRef.current?.sendKey(input);
      if (sessionIdRef.current) {
        recordTerminalInputKey(sessionIdRef.current, input.text?.length ?? 0);
      }
    },
    [
      clearScrollbarRelease,
      copySelection,
      openSearch,
      resetCursorBlink,
      scheduleDraw,
      syncPreeditCaret,
    ],
  );

  const handleKeyUp = useCallback(
    (event: React.KeyboardEvent<HTMLTextAreaElement>): void => {
      if (composingRef.current || event.nativeEvent.isComposing || event.keyCode === 229) {
        if (composingRef.current) {
          syncPreeditCaret();
        }
        return;
      }
      if (!pressedKeyIdsRef.current.delete(keyPressId(event.nativeEvent))) {
        // keydown 被粘贴/复制/搜索等路径消费或未发送给 PTY：不发送无配对 release。
        return;
      }
      const input = keyboardEventToPtyKey(event.nativeEvent, 'release');
      if (input) {
        transportRef.current?.sendKey(input);
      }
    },
    [syncPreeditCaret],
  );

  const handlePaste = useCallback(
    (event: React.ClipboardEvent<HTMLTextAreaElement>): void => {
      const clipboardData = event.clipboardData;
      const text = clipboardData?.getData('text/plain') ?? '';
      if (!text) {
        // 图片等非文本剪贴板：浏览器没有可粘贴文本；把 Ctrl+V 交给应用
        // （TUI 自行读取系统剪贴板，可插入图片附件），而不是吞掉无操作。
        if (clipboardHasImageOrFile(clipboardData)) {
          event.preventDefault();
          clearScrollbarRelease();
          resetCursorBlink();
          const syntheticCtrlV = {
            key: 'v',
            mods: ['ctrl'],
            unshiftedCodepoint: 118,
          };
          transportRef.current?.sendKey({ ...syntheticCtrlV, action: 'press' });
          transportRef.current?.sendKey({ ...syntheticCtrlV, action: 'release' });
          if (sessionIdRef.current) {
            recordTerminalPaste(sessionIdRef.current, 0);
          }
        }
        return;
      }
      event.preventDefault();
      clearScrollbarRelease();
      resetCursorBlink();
      transportRef.current?.paste(text, false);
      if (sessionIdRef.current) {
        recordTerminalPaste(sessionIdRef.current, text.length);
      }
    },
    [clearScrollbarRelease, resetCursorBlink],
  );

  const handleCopy = useCallback((event: React.ClipboardEvent<HTMLTextAreaElement>): void => {
    const selection = selectionRef.current;
    if (selection && event.clipboardData) {
      const text = selectionText(screenRef.current, selection);
      if (text) {
        event.clipboardData.setData('text/plain', text);
        event.preventDefault();
        return;
      }
    }
    event.preventDefault();
  }, []);

  const handleCompositionStart = useCallback(
    (event: React.CompositionEvent<HTMLTextAreaElement>): void => {
      composingRef.current = true;
      ignoreCompositionEndRef.current = false;
      imeCommitGuardRef.current = false;
      event.currentTarget.scrollLeft = 0;
      event.currentTarget.scrollTop = 0;
      const text = event.data ?? '';
      preeditTextRef.current = text;
      setPreeditText(text);
      setPreeditCaret(text.length);
      positionImeOverlays();
      scheduleDraw();
      if (sessionIdRef.current) {
        recordTerminalComposition(sessionIdRef.current, 'start');
      }
    },
    [positionImeOverlays, scheduleDraw],
  );

  const handleCompositionUpdate = useCallback(
    (event: React.CompositionEvent<HTMLTextAreaElement>): void => {
      composingRef.current = true;
      const textarea = event.currentTarget;
      const text = event.data ?? textarea.value;
      preeditTextRef.current = text;
      setPreeditText(text);
      syncPreeditCaret();
      positionImeOverlays();
      scheduleDraw();
      if (sessionIdRef.current) {
        recordTerminalComposition(sessionIdRef.current, 'update');
      }
    },
    [positionImeOverlays, scheduleDraw, syncPreeditCaret],
  );

  const handleCompositionEnd = useCallback(
    (event: React.CompositionEvent<HTMLTextAreaElement>): void => {
      const textarea = event.currentTarget;
      composingRef.current = false;
      preeditTextRef.current = '';
      setPreeditText('');
      setPreeditCaret(0);
      const data = event.data ?? textarea.value;
      textarea.value = '';
      textarea.scrollLeft = 0;
      textarea.scrollTop = 0;
      if (sessionIdRef.current) {
        recordTerminalComposition(sessionIdRef.current, 'end');
      }
      clearScrollbarRelease();
      if (ignoreCompositionEndRef.current) {
        ignoreCompositionEndRef.current = false;
        positionImeOverlays();
        scheduleDraw();
        return;
      }
      if (data) {
        imeCommitGuardRef.current = true;
        resetCursorBlink();
        transportRef.current?.sendText(data);
        if (sessionIdRef.current) {
          recordTerminalInputText(sessionIdRef.current, data.length);
        }
        queueMicrotask(() => {
          imeCommitGuardRef.current = false;
        });
      }
      positionImeOverlays();
      scheduleDraw();
    },
    [clearScrollbarRelease, positionImeOverlays, resetCursorBlink, scheduleDraw],
  );

  const handleInput = useCallback(
    (event: React.FormEvent<HTMLTextAreaElement>): void => {
      const textarea = event.currentTarget;
      if (composingRef.current) {
        return;
      }
      if (imeCommitGuardRef.current) {
        textarea.value = '';
        imeCommitGuardRef.current = false;
        return;
      }
      const value = textarea.value;
      if (value) {
        clearScrollbarRelease();
        resetCursorBlink();
        transportRef.current?.sendText(value);
        if (sessionIdRef.current) {
          recordTerminalInputText(sessionIdRef.current, value.length);
        }
        textarea.value = '';
      }
    },
    [clearScrollbarRelease, resetCursorBlink],
  );

  const handleInputFocus = useCallback((): void => {
    terminalInputFocusedRef.current = true;
    setInputFocused(true);
    positionImeOverlays();
    syncTerminalFocus();
    if (sessionIdRef.current) {
      recordTerminalFocus(sessionIdRef.current, true);
    }
  }, [positionImeOverlays, syncTerminalFocus]);

  const handleInputBlur = useCallback((): void => {
    terminalInputFocusedRef.current = false;
    setInputFocused(false);
    pressedKeyIdsRef.current.clear();
    const textarea = inputRef.current;
    if (composingRef.current || preeditTextRef.current) {
      const pending = preeditTextRef.current || textarea?.value || '';
      composingRef.current = false;
      preeditTextRef.current = '';
      ignoreCompositionEndRef.current = true;
      setPreeditText('');
      setPreeditCaret(0);
      if (textarea) {
        textarea.value = '';
        textarea.scrollLeft = 0;
        textarea.scrollTop = 0;
      }
      if (pending) {
        clearScrollbarRelease();
        transportRef.current?.sendText(pending);
        if (sessionIdRef.current) {
          recordTerminalInputText(sessionIdRef.current, pending.length);
        }
      }
      positionImeOverlays();
    }
    syncTerminalFocus();
    if (sessionIdRef.current) {
      recordTerminalFocus(sessionIdRef.current, false);
    }
  }, [clearScrollbarRelease, positionImeOverlays, syncTerminalFocus]);

  const handleInputSelect = useCallback((): void => {
    syncPreeditCaret();
  }, [syncPreeditCaret]);

  const trackHeightPercent = Math.max(8, (scrollbar.len / Math.max(1, scrollbar.total)) * 100);
  const maxScrollOffset = Math.max(1, scrollbar.total - scrollbar.len);
  const thumbTopPercent = (scrollbar.offset / maxScrollOffset) * (100 - trackHeightPercent);
  const preeditCaretIndex = Math.max(0, Math.min(preeditText.length, preeditCaret));
  const showScrollbar = scrollbar.total > scrollbar.len && scrollbar.len > 0;
  const searchCountLabel = !searchQuery.trim()
    ? ''
    : searchResult.total > 0 && searchResult.index !== null
      ? `${searchResult.index + 1}/${searchResult.total}`
      : '0/0';

  return (
    <div
      ref={containerRef}
      className={className}
      data-terminal-view="true"
      data-renderer={rendererKind}
      data-terminal-active={isActive ? 'true' : 'false'}
      data-terminal-focused={focused ? 'true' : 'false'}
      role="region"
      aria-label={t.terminalRegionLabel}
      aria-current={isActive ? 'true' : undefined}
      onFocusCapture={() => setFocused(true)}
      onBlurCapture={(event) => {
        const next = event.relatedTarget as Node | null;
        if (!next || !event.currentTarget.contains(next)) {
          setFocused(false);
        }
      }}
      onPointerDown={(event) => {
        const target = event.target as HTMLElement | null;
        if (target?.closest?.('[data-terminal-search]')) {
          return;
        }
        clearScrollbarRelease();
        if (event.button === 0) {
          event.preventDefault();
        }
        focusTerminal();
      }}
      onMouseDown={(event) => {
        const target = event.target as HTMLElement | null;
        if (target?.closest?.('[data-terminal-search]')) {
          return;
        }
        if (event.button === 0) {
          event.preventDefault();
        }
        focusTerminal();
      }}
    >
      <div
        ref={hostRef}
        className="adl-terminal-view__host"
        data-terminal-host="true"
        onPointerDown={handlePointerDown}
        onMouseDown={(event) => {
          event.stopPropagation();
          if (event.button === 0) {
            event.preventDefault();
          }
          focusTerminal();
        }}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerCancel={handlePointerUp}
        onPointerLeave={() => {
          hoverLinkRef.current = false;
          const host = hostRef.current;
          if (host) {
            host.style.cursor = '';
          }
        }}
        onWheel={handleWheel}
        onContextMenu={(event) => {
          if (scrollbarRef.current.mouseTracking) {
            event.preventDefault();
          }
        }}
        style={{
          position: 'absolute',
          top: 'var(--space-2, 8px)',
          left: 'var(--space-2, 8px)',
          right: 0,
          bottom: 'var(--space-2, 8px)',
          overflow: 'hidden',
          touchAction: 'none',
        }}
      >
        {preeditText && (
          <div
            ref={preeditOverlayRef}
            className="adl-terminal-view__preedit"
            data-terminal-preedit="true"
            aria-hidden="true"
            style={{
              position: 'absolute',
              zIndex: 2,
              left: 0,
              top: 0,
              display: 'block',
              pointerEvents: 'none',
              whiteSpace: 'pre',
              padding: '0 1px',
              margin: 0,
              borderRadius: 2,
              boxSizing: 'border-box',
              color: 'var(--text-primary, #d4d4d4)',
              background: 'var(--editor-selection, #264f78)',
              textDecoration: 'underline',
              textUnderlineOffset: 2,
              overflow: 'hidden',
            }}
          >
            {preeditText.slice(0, preeditCaretIndex)}
            <span
              ref={preeditCaretRef}
              data-terminal-preedit-caret="true"
              aria-hidden="true"
              style={{
                display: 'inline-block',
                verticalAlign: 'top',
                background: 'var(--text-primary, #d4d4d4)',
              }}
            />
            {preeditText.slice(preeditCaretIndex)}
          </div>
        )}
        <textarea
          ref={inputRef}
          className="adl-terminal-view__input"
          data-terminal-input="true"
          aria-label={t.terminalInputLabel}
          autoCapitalize="off"
          autoCorrect="off"
          spellCheck={false}
          tabIndex={-1}
          onKeyDown={handleKeyDown}
          onKeyUp={handleKeyUp}
          onPaste={handlePaste}
          onCopy={handleCopy}
          onCut={handleCopy}
          onInput={handleInput}
          onSelect={handleInputSelect}
          onCompositionStart={handleCompositionStart}
          onCompositionUpdate={handleCompositionUpdate}
          onCompositionEnd={handleCompositionEnd}
          onFocus={handleInputFocus}
          onBlur={handleInputBlur}
          style={{
            position: 'absolute',
            width: 1,
            height: 1,
            padding: 0,
            border: 0,
            margin: 0,
            opacity: 0,
            left: 0,
            top: 0,
            resize: 'none',
            overflow: 'hidden',
            whiteSpace: 'pre',
            pointerEvents: 'none',
            zIndex: 3,
            color: 'transparent',
            background: 'transparent',
            caretColor: 'transparent',
            boxSizing: 'border-box',
          }}
        />
      </div>
      <div
        ref={semanticLayerRef}
        data-terminal-semantic="true"
        role="log"
        aria-live="polite"
        aria-atomic="false"
        aria-relevant="additions text"
        aria-label={t.terminalOutputLabel}
        style={{
          position: 'absolute',
          width: 1,
          height: 1,
          padding: 0,
          margin: -1,
          overflow: 'hidden',
          clip: 'rect(0, 0, 0, 0)',
          clipPath: 'inset(50%)',
          whiteSpace: 'nowrap',
          border: 0,
        }}
      >
        <div ref={semanticRowsRef} role="list" aria-label={t.terminalLinesLabel} />
      </div>
      {searchOpen && (
        <div
          data-terminal-search="true"
          role="search"
          onPointerDown={(event) => event.stopPropagation()}
          style={{
            position: 'absolute',
            top: 'var(--space-2, 8px)',
            left: 'var(--space-2, 8px)',
            right: 20,
            zIndex: 4,
            display: 'flex',
            alignItems: 'center',
            gap: 6,
            padding: '4px 8px',
            borderRadius: 6,
            border: '1px solid var(--border-default, #3c3c3c)',
            background: 'var(--bg-elevated, var(--bg-surface, #1f1f1f))',
            color: 'var(--text-primary, #d4d4d4)',
            fontSize: 12,
          }}
        >
          <input
            ref={searchInputRef}
            data-terminal-search-input="true"
            aria-label={t.terminalSearchLabel}
            placeholder={t.terminalSearchPlaceholder}
            value={searchQuery}
            onChange={(event) => handleSearchQueryChange(event.currentTarget.value)}
            onKeyDown={handleSearchKeyDown}
            autoCapitalize="off"
            autoCorrect="off"
            autoComplete="off"
            spellCheck={false}
            style={{
              flex: 1,
              minWidth: 0,
              padding: 0,
              border: 'none',
              outline: 'none',
              background: 'transparent',
              color: 'inherit',
              fontFamily: 'inherit',
              fontSize: 'inherit',
            }}
          />
          <span
            data-terminal-search-count="true"
            aria-live="polite"
            style={{
              minWidth: 40,
              textAlign: 'right',
              fontSize: 11,
              color: 'var(--text-muted, #999)',
              fontVariantNumeric: 'tabular-nums',
            }}
          >
            {searchCountLabel}
          </span>
        </div>
      )}
      {showScrollbar && (
        <div
          className={`adl-terminal-view__scrollbar${scrollbarDragging ? ' is-dragging' : ''}`}
          data-terminal-scrollbar="true"
          onPointerDown={handleScrollbarPointerDown}
          onPointerMove={handleScrollbarPointerMove}
          onPointerUp={endScrollbarDrag}
          onPointerCancel={endScrollbarDrag}
        >
          <div
            className="adl-terminal-view__scrollbar-thumb"
            data-scrollbar-thumb="true"
            style={{
              top: `${thumbTopPercent}%`,
              height: `${trackHeightPercent}%`,
            }}
          />
        </div>
      )}
    </div>
  );
}
