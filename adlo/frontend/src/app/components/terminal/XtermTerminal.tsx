import { forwardRef, useEffect, useImperativeHandle, useRef } from 'react';
import { terminalXtermPool } from '@features/terminal/terminalXtermPool';
import { shouldFitTerminal } from '@features/terminal/terminalFitGuard';
import { TerminalResizeController } from '@features/terminal/terminalResizeController';
import '@xterm/xterm/css/xterm.css';

export interface XtermTerminalHandle {
  clear(): void;
  getSelection(): string;
}

interface XtermTerminalProps {
  sessionId: string | null;
  className?: string;
  onData?: (data: string) => void;
  onResize?: (cols: number, rows: number) => void;
}

export const XtermTerminal = forwardRef<XtermTerminalHandle, XtermTerminalProps>(
  function XtermTerminal({ sessionId, className, onData, onResize }, ref) {
    const containerRef = useRef<HTMLDivElement | null>(null);
    const onDataRef = useRef(onData);
    const onResizeRef = useRef(onResize);
    onDataRef.current = onData;
    onResizeRef.current = onResize;

    const entryRef = useRef(terminalXtermPool.get(sessionId ?? ''));

    useImperativeHandle(
      ref,
      () => ({
        clear() {
          const entry = entryRef.current;
          if (!entry) {
            return;
          }
          entry.terminal.clear();
          setTimeout(() => {
            entry.terminal.scrollToBottom();
          }, 0);
        },
        getSelection() {
          const entry = entryRef.current;
          return entry?.terminal.getSelection() ?? '';
        },
      }),
      [],
    );

    useEffect(() => {
      const container = containerRef.current;
      if (!sessionId || !container) {
        return;
      }

      const entry = terminalXtermPool.acquire(sessionId, container);
      entryRef.current = entry;

      const disposable = entry.terminal.onData((data) => {
        onDataRef.current?.(data);
      });

      // 键盘复制粘贴：经 attachCustomKeyEventHandler 返回 false 让 xterm 跳过按键处理
      // （此时 xterm 既不发数据也不 preventDefault），浏览器原生 copy/paste 事件照常触发，
      // 由 xterm 原生监听完成复制粘贴——全程无剪贴板权限弹窗（禁用程序化 readText 方案）。
      // 复制：有选区时返回 false（避免同时向 PTY 发中断信号），无选区返回 true（保留中断行为）；
      // 带 Shift 的 C 一律 false（Ctrl+Shift+C 本意复制，无选区时吞掉误中断）。
      // 粘贴优先判定：Shift+Insert 一律粘贴（不论 Ctrl 是否按下）；Ctrl/Cmd+V 返回 false——
      // xterm 默认会把 Ctrl+V 当普通按键发给 PTY（显示 ^V）并 preventDefault 掉原生 paste，
      // 必须拦截才放行原生粘贴。
      const customKeyHandler = (event: KeyboardEvent): boolean => {
        const mod = event.ctrlKey || event.metaKey;
        const lowerKey = (event.key ?? '').toLowerCase();
        // 非拉丁键盘布局下 event.key 不是 c/v（如俄语 с/м），补 event.code 物理键判定
        const isC = lowerKey === 'c' || event.code === 'KeyC';
        const isV = lowerKey === 'v' || event.code === 'KeyV';
        const isPasteKey = (event.shiftKey && event.key === 'Insert') || (mod && isV);
        if (isPasteKey) {
          return false;
        }
        const isCopyKey = (mod && isC) || (mod && event.key === 'Insert');
        if (isCopyKey) {
          if (event.shiftKey) {
            return false;
          }
          return !entry.terminal.hasSelection();
        }
        return true;
      };
      // 注：本版本 xterm 的 attachCustomKeyEventHandler 返回 void（单槽位，后挂载直接覆盖），
      // 无需 dispose；entry 为池化共享实例，逻辑等价，重复挂载无副作用。
      entry.terminal.attachCustomKeyEventHandler(customKeyHandler);

      // 自身容器尺寸变化时测量并提交：普通 shell 约 16Hz 限频重排并同步上报 PTY
      // （内容持续跟随窗口，但避免逐帧换行点反复变化造成左右抖动）；TUI 拖动期间
      // 冻结，尺寸停止变化 100ms 后一次提交并全量重绘（避开 SIGWINCH 清屏重绘与
      // WebGL resize 黑帧）。
      //
      // 渲染器按缓冲区切换：普通 shell 用 DOM 渲染器（resize 可实时重排、无黑帧）；
      // 备用屏幕（TUI）用 WebGL 渲染器 + 冻结提交（拖动期间不 resize，避开 WebGL resize
      // 清空画布导致的持续黑屏）。切换点只在进入/离开 TUI 时发生，切换后补一次 fit 收敛。
      //
      // 最小化/面板隐藏时容器会塌缩到极小（实测 23×6）：此时 resize 会重排缓冲区，
      // 恢复后历史记录丢失。用 shouldFitTerminal 跳过隐藏/零尺寸状态，
      // 恢复可见后由 ResizeObserver 与 visibilitychange 重新收敛。
      const resizeController = new TerminalResizeController(
        {
          canFit: () => entry.hostEl.isConnected && shouldFitTerminal(container),
          isTui: () => {
            try {
              return entry.terminal.buffer.active.type === 'alternate';
            } catch {
              return false;
            }
          },
          measure: () => {
            try {
              const dims = entry.fitAddon.proposeDimensions();
              return dims ? { cols: dims.cols, rows: dims.rows } : null;
            } catch {
              return null;
            }
          },
          apply: (dims) => {
            if (entry.terminal.cols === dims.cols && entry.terminal.rows === dims.rows) {
              return;
            }
            // 旧几何下已到达、但还留在 rAF 合批里的输出必须先落地：否则它会被写进刚改
            // 尺寸的新网格，落在应用「最后一次整屏重绘之后」，成为它自己模型之外的残留
            // 单元格。opencode TUI 实测平时按差分重绘、只在 SIGWINCH 时整屏重绘，因此这些
            // 残留会一直留到下一次整屏重绘（例如再改一次尺寸）才被覆盖，期间表现为
            // 重影 / 错行；重启 TUI 同样能恢复。与 rekey 前先 flush 同一约束。
            terminalXtermPool.flushPendingWrites(entry.sessionId);
            // WebGL 渲染器 resize 时画布尺寸与纹理会短暂不同步，合成器会把旧帧拉伸到新尺寸，
            // 表现为「TUI 瞬间假变大再消失」。提交时先隐藏终端，等下一帧渲染完成再显示。
            const element = entry.terminal.element;
            if (entry.webglAddon && element) {
              element.style.visibility = 'hidden';
              try {
                entry.terminal.resize(dims.cols, dims.rows);
              } catch {
                // 实例已释放：忽略，下次可见时会重新收敛
              }
              requestAnimationFrame(() => {
                element.style.visibility = '';
              });
              return;
            }
            try {
              entry.terminal.resize(dims.cols, dims.rows);
            } catch {
              // 实例已释放：忽略，下次可见时会重新收敛
            }
          },
          report: (cols, rows) => onResizeRef.current?.(cols, rows),
          refresh: () => {
            try {
              entry.terminal.refresh(0, Math.max(0, entry.terminal.rows - 1));
            } catch {
              // refresh 失败不阻塞尺寸传播
            }
          },
        },
        {
          onMeasure: (dims) => {
            if (!import.meta.env.TEST) {
              console.debug('[adl-terminal]', 'resize.measure', {
                sessionId,
                cols: dims.cols,
                rows: dims.rows,
                width: container.clientWidth,
                height: container.clientHeight,
              });
            }
          },
        },
      );
      // 备用屏幕（TUI）切 WebGL 渲染器、回到 shell 切回 DOM 渲染器。
      // 两种渲染器测出的字符宽度不同，切换后补一次 fit 让网格对齐当前渲染器。
      let refitTimer: ReturnType<typeof setTimeout> | null = null;
      const refitAfterRendererChange = () => {
        requestAnimationFrame(() => resizeController.requestFit());
        if (refitTimer !== null) {
          clearTimeout(refitTimer);
        }
        refitTimer = setTimeout(() => resizeController.requestFit(), 80);
      };
      const buffer = entry.terminal.buffer;
      const syncRendererForBuffer = (type: string) => {
        if (type === 'alternate') {
          terminalXtermPool.enableWebgl(entry.sessionId);
        } else {
          terminalXtermPool.disableWebgl(entry.sessionId);
        }
      };
      // 挂载时按当前缓冲区对齐渲染器：池条目在标签切换/中心视图关闭期间继续存活，
      // 离屏阶段进出备用屏幕没有订阅可观察，重挂时必须主动同步一次。
      const hadWebgl = Boolean(entry.webglAddon);
      const initialBufferType = buffer?.active?.type;
      if (initialBufferType) {
        syncRendererForBuffer(initialBufferType);
        if (Boolean(entry.webglAddon) !== hadWebgl) {
          refitAfterRendererChange();
        }
      }
      const bufferSubscription = buffer?.onBufferChange
        ? buffer.onBufferChange((next) => {
            syncRendererForBuffer(next.type);
            refitAfterRendererChange();
          })
        : null;

      const observer = new ResizeObserver(() => resizeController.requestFit());
      const onVisibilityOrFocus = () => {
        if (!document.hidden) {
          resizeController.requestFit();
        }
      };
      document.addEventListener('visibilitychange', onVisibilityOrFocus);
      window.addEventListener('focus', onVisibilityOrFocus);
      observer.observe(container);

      return () => {
        observer.disconnect();
        document.removeEventListener('visibilitychange', onVisibilityOrFocus);
        window.removeEventListener('focus', onVisibilityOrFocus);
        resizeController.dispose();
        bufferSubscription?.dispose();
        if (refitTimer !== null) {
          clearTimeout(refitTimer);
        }
        disposable.dispose();
        // 不释放 pool entry — 保留 xterm 实例和 buffer，切换标签时不丢失内容。
        // 常规路径由标签/窗格关闭释放；会话替换失败、创建期间窗格被关闭或抛异常时也会释放。
        entryRef.current = undefined;
      };
    }, [sessionId]);

    return (
      <div
        ref={containerRef}
        className={className}
        style={{
          position: 'relative',
          overflow: 'hidden',
          width: '100%',
          height: '100%',
        }}
      />
    );
  },
);
