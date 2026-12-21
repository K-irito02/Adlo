import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useAppStore } from '@stores/slicedStore';
import { clampTerminalFontSize } from '@stores/slices/terminalSliceTypes';
import type { PtyControlEvent } from '@shared/ipc/pty';
import type { TerminalRenderFrame } from '@shared/ipc/terminal-protocol';
import { TerminalScreen } from '@features/terminal/model/terminalScreen';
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
import { TerminalCanvas2dRenderer } from '@features/terminal/renderer/terminalCanvas2dRenderer';
import { TerminalResizeController } from '@features/terminal/terminalResizeController';
import { shouldFitTerminal } from '@features/terminal/terminalFitGuard';
import { keyboardEventToPtyKey } from '@features/terminal/terminalInput';
import {
  createBridgeTerminalTransport,
  type TerminalTransport,
} from '@features/terminal/terminalTransport';

const RESIZE_CONFIRM_TIMEOUT_MS = 2000;

interface TerminalViewProps {
  sessionId: string | null;
  className?: string;
  hostVisible?: boolean;
  fontFamily?: string;
  fontSize?: number;
  ligatures?: boolean;
  forceCanvas2d?: boolean;
  /** 测试/宿主注入：不传时使用 window.digitalLife.pty 桥。 */
  transport?: TerminalTransport;
  /** 测试接缝：覆盖渲染器创建。 */
  rendererOptions?: TerminalRendererOptions;
  onResize?: (cols: number, rows: number) => void;
  onCwd?: (cwd: string) => void;
  onTitle?: (title: string) => void;
  onBell?: () => void;
  onRendererChange?: (kind: TerminalRenderer['kind']) => void;
}

interface PendingGrid {
  cols: number;
  rows: number;
  timer: ReturnType<typeof setTimeout>;
}

export function TerminalView({
  sessionId,
  className,
  hostVisible = true,
  fontFamily,
  fontSize,
  ligatures = true,
  forceCanvas2d = false,
  transport,
  rendererOptions,
  onResize,
  onCwd,
  onTitle,
  onBell,
  onRendererChange,
}: TerminalViewProps) {
  const storeFontSize = useAppStore((s) => s.terminalFontSize);
  const effectiveFontSize = clampTerminalFontSize(fontSize ?? storeFontSize);
  const effectiveFontFamily = useMemo(
    () => fontFamily ?? readTerminalFontFamilyFromCss(),
    [fontFamily],
  );
  const fontConfig = useMemo<TerminalFontConfig>(
    () => ({ fontFamily: effectiveFontFamily, fontSize: effectiveFontSize, ligatures }),
    [effectiveFontFamily, effectiveFontSize, ligatures],
  );

  const containerRef = useRef<HTMLDivElement | null>(null);
  const hostRef = useRef<HTMLDivElement | null>(null);
  const inputRef = useRef<HTMLTextAreaElement | null>(null);
  const screenRef = useRef<TerminalScreen>(new TerminalScreen());
  const rendererRef = useRef<TerminalRenderer | null>(null);
  const metricsRef = useRef<TerminalMetrics>(measureTerminalMetrics(fontConfig));
  const themeRef = useRef<TerminalRenderTheme>(readTerminalRenderTheme());
  const rafRef = useRef<number | null>(null);
  const dirtyRef = useRef(true);
  const pendingGridRef = useRef<PendingGrid | null>(null);
  const lastRequestedGridRef = useRef<{ cols: number; rows: number } | null>(null);
  const hostVisibleRef = useRef(hostVisible);
  const transportRef = useRef<TerminalTransport | null>(null);
  const callbacksRef = useRef({ onResize, onCwd, onTitle, onBell, onRendererChange });
  const [rendererKind, setRendererKind] = useState<TerminalRenderer['kind']>('canvas2d');

  callbacksRef.current = { onResize, onCwd, onTitle, onBell, onRendererChange };
  hostVisibleRef.current = hostVisible;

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
    const width = host.clientWidth;
    const height = host.clientHeight;
    if (width <= 0 || height <= 0) {
      return;
    }
    const metrics = metricsRef.current;
    renderer.resize(width, height, metrics.dpr);
    renderer.render(screenRef.current, metrics, themeRef.current);
    dirtyRef.current = false;
  }, [isHiddenNow]);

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
      callbacksRef.current.onRendererChange?.(renderer.kind);
      if (containerRef.current) {
        containerRef.current.dataset.renderer = renderer.kind;
      }
      scheduleDraw();
    };
    const fallbackToCanvas2d = (): void => {
      if (disposed) {
        return;
      }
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
        if (containerRef.current) {
          containerRef.current.dataset.renderer = 'canvas2d';
        }
        callbacksRef.current.onRendererChange?.('canvas2d');
      }
    };
    try {
      const renderer = createTerminalRenderer(host, {
        ...rendererOptions,
        forceCanvas2d,
        onContextLost: fallbackToCanvas2d,
      });
      setRenderer(renderer);
    } catch {
      fallbackToCanvas2d();
    }
    return () => {
      disposed = true;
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
  }, [forceCanvas2d, rendererOptions, scheduleDraw]);

  // Font metrics update and redraw.
  useEffect(() => {
    const dpr = typeof window !== 'undefined' ? window.devicePixelRatio || 1 : 1;
    metricsRef.current = measureTerminalMetrics(fontConfig, dpr);
    scheduleDraw();
  }, [fontConfig, scheduleDraw]);

  // Theme changes via data-theme attribute.
  useEffect(() => {
    if (typeof MutationObserver === 'undefined' || typeof document === 'undefined') {
      return;
    }
    const observer = new MutationObserver(() => {
      themeRef.current = readTerminalRenderTheme();
      scheduleDraw();
    });
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme'],
    });
    return () => observer.disconnect();
  }, [scheduleDraw]);

  // Frames/events subscription.
  useEffect(() => {
    const activeTransport = effectiveTransport;
    if (!activeTransport) {
      return;
    }
    const onFrame = (frame: TerminalRenderFrame): void => {
      const pending = pendingGridRef.current;
      if (pending && (frame.cols !== pending.cols || frame.rows !== pending.rows)) {
        // 当前实现丢弃旧几何帧，等待后端 resize 后的匹配帧。
        return;
      }
      if (pending && frame.cols === pending.cols && frame.rows === pending.rows) {
        clearTimeout(pending.timer);
        pendingGridRef.current = null;
      }
      screenRef.current.applyFrame(frame);
      scheduleDraw();
    };
    const onEvent = (event: PtyControlEvent): void => {
      if (event.kind === 'pwd') {
        callbacksRef.current.onCwd?.(event.cwd);
      } else if (event.kind === 'title') {
        callbacksRef.current.onTitle?.(event.title);
      } else if (event.kind === 'bell') {
        callbacksRef.current.onBell?.();
      }
    };
    const unsubFrames = activeTransport.subscribeFrames(onFrame);
    const unsubEvents = activeTransport.subscribeEvents(onEvent);
    return () => {
      unsubFrames();
      unsubEvents();
      if (pendingGridRef.current) {
        clearTimeout(pendingGridRef.current.timer);
        pendingGridRef.current = null;
      }
    };
  }, [effectiveTransport, scheduleDraw]);

  // Session change resets screen state.
  useEffect(() => {
    screenRef.current = new TerminalScreen();
    lastRequestedGridRef.current = null;
    scheduleDraw();
  }, [sessionId, scheduleDraw]);

  // Resize measurement -> backend resize -> frame confirmation.
  useEffect(() => {
    const host = hostRef.current;
    if (!host) {
      return;
    }
    const measureGrid = (): { cols: number; rows: number } | null => {
      const metrics = metricsRef.current;
      const width = host.clientWidth;
      const height = host.clientHeight;
      if (width <= 0 || height <= 0 || metrics.cellWidth <= 0 || metrics.cellHeight <= 0) {
        return null;
      }
      const cols = Math.max(1, Math.floor(width / metrics.cellWidth));
      const rows = Math.max(1, Math.floor(height / metrics.cellHeight));
      return { cols, rows };
    };
    const controller = new TerminalResizeController({
      canFit: () => host.isConnected && shouldFitTerminal(host),
      isTui: () => false,
      measure: measureGrid,
      apply: (dims) => {
        const previous = lastRequestedGridRef.current;
        if (previous && previous.cols === dims.cols && previous.rows === dims.rows) {
          return;
        }
        lastRequestedGridRef.current = { cols: dims.cols, rows: dims.rows };
        if (pendingGridRef.current) {
          clearTimeout(pendingGridRef.current.timer);
        }
        const timer = setTimeout(() => {
          pendingGridRef.current = null;
        }, RESIZE_CONFIRM_TIMEOUT_MS);
        pendingGridRef.current = { cols: dims.cols, rows: dims.rows, timer };
        if (callbacksRef.current.onResize) {
          callbacksRef.current.onResize(dims.cols, dims.rows);
        } else {
          transportRef.current?.resize(dims.cols, dims.rows);
        }
      },
    });
    const observer = new ResizeObserver(() => controller.requestFit());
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
    if (!hidden) {
      scheduleDraw();
    }
    const onDocumentVisibility = (): void => {
      const nextHidden = !hostVisibleRef.current || document.hidden;
      transportRef.current?.setVisibility(nextHidden);
      if (!nextHidden) {
        scheduleDraw();
      }
    };
    document.addEventListener('visibilitychange', onDocumentVisibility);
    return () => document.removeEventListener('visibilitychange', onDocumentVisibility);
  }, [effectiveTransport, hostVisible, scheduleDraw]);

  const focusTerminal = useCallback((): void => {
    inputRef.current?.focus({ preventScroll: true });
  }, []);

  const handleKeyDown = useCallback((event: React.KeyboardEvent<HTMLTextAreaElement>): void => {
    if (event.nativeEvent.isComposing) {
      return;
    }
    const mod = event.ctrlKey || event.metaKey;
    const lower = event.key.toLowerCase();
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
      if (event.shiftKey || event.key === 'Insert') {
        // 复制快捷键由 copy 事件/选区处理；无选区时吞掉，避免误发中断。
        return;
      }
      if (mod && isC) {
        const input = keyboardEventToPtyKey(event.nativeEvent);
        if (input) {
          transportRef.current?.sendKey(input);
        }
      }
      return;
    }
    const input = keyboardEventToPtyKey(event.nativeEvent);
    if (!input) {
      return;
    }
    event.preventDefault();
    transportRef.current?.sendKey(input);
  }, []);

  const handlePaste = useCallback((event: React.ClipboardEvent<HTMLTextAreaElement>): void => {
    const text = event.clipboardData?.getData('text/plain') ?? '';
    if (!text) {
      return;
    }
    event.preventDefault();
    transportRef.current?.paste(text, false);
  }, []);

  const handleCopy = useCallback((event: React.ClipboardEvent<HTMLTextAreaElement>): void => {
    // 选区复制在工单 06 完善；这里阻止文本域内空/脏内容写入剪贴板。
    event.preventDefault();
  }, []);

  const handleInput = useCallback((event: React.FormEvent<HTMLTextAreaElement>): void => {
    const textarea = event.currentTarget;
    const value = textarea.value;
    if (value) {
      transportRef.current?.sendText(value);
      textarea.value = '';
    }
  }, []);

  return (
    <div
      ref={containerRef}
      className={className}
      data-terminal-view="true"
      data-renderer={rendererKind}
      onPointerDown={focusTerminal}
    >
      <div
        ref={hostRef}
        className="adl-terminal-view__host"
        data-terminal-host="true"
        style={{
          position: 'absolute',
          top: 'var(--space-2, 8px)',
          left: 'var(--space-2, 8px)',
          right: 0,
          bottom: 'var(--space-2, 8px)',
          overflow: 'hidden',
        }}
      />
      <textarea
        ref={inputRef}
        className="adl-terminal-view__input"
        data-terminal-input="true"
        aria-hidden="true"
        aria-label="Terminal input"
        autoCapitalize="off"
        autoCorrect="off"
        spellCheck={false}
        tabIndex={-1}
        onKeyDown={handleKeyDown}
        onPaste={handlePaste}
        onCopy={handleCopy}
        onInput={handleInput}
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
          pointerEvents: 'none',
        }}
      />
    </div>
  );
}
