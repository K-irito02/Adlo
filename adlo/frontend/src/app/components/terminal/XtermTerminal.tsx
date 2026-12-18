import { useEffect, useRef } from 'react';
import { terminalXtermPool } from '@features/terminal/terminalXtermPool';
import { setTerminalHostVisibility } from '@features/terminal/terminalHostVisibility';
import { shouldFitTerminal } from '@features/terminal/terminalFitGuard';
import {
  TERMINAL_RENDERER_REFIT_MS,
  scheduleTerminalFrame,
} from '@features/terminal/terminalTiming';
import { TerminalResizeController } from '@features/terminal/terminalResizeController';
import '@xterm/xterm/css/xterm.css';

interface XtermTerminalProps {
  sessionId: string | null;
  className?: string;
  /** 宿主是否在屏幕上（右面板工具切换 / 折叠由父级传入）；写入预算据此选择。 */
  hostVisible?: boolean;
  onData?: (data: string) => void;
  onResize?: (cols: number, rows: number) => void;
}

export function XtermTerminal({
  sessionId,
  className,
  hostVisible = true,
  onData,
  onResize,
}: XtermTerminalProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const onDataRef = useRef(onData);
  const onResizeRef = useRef(onResize);
  const hostVisibleRef = useRef(hostVisible);
  const refitAfterRendererChangeRef = useRef<(() => void) | null>(null);
  onDataRef.current = onData;
  onResizeRef.current = onResize;
  hostVisibleRef.current = hostVisible;

  useEffect(() => {
    const container = containerRef.current;
    if (!sessionId || !container) {
      return;
    }

    const entry = terminalXtermPool.acquire(sessionId, container);

    // 尺寸上报：池内网格变更（resize / 字号 / 重挂补 fit）统一经 `onGridApplied`
    // 回调，保证 PTY 与 xterm 网格同源；回调在网格生效之后触发，否则应用会在旧网格上重绘。
    const handleGridApplied = (cols: number, rows: number): void => {
      onResizeRef.current?.(cols, rows);
    };
    entry.onGridApplied = handleGridApplied;

    const disposable = entry.terminal.onData((data) => {
      onDataRef.current?.(data);
    });

    // 键盘复制粘贴：经 attachCustomKeyEventHandler 返回 false 让 xterm 跳过按键处理
    // （此时 xterm 既不发数据也不 preventDefault），浏览器原生 copy/paste 事件照常触发，
    // 由 xterm 原生监听完成复制粘贴——全程无剪贴板权限弹窗（禁用程序化 readText 方案）。
    // 复制：有选区时返回 false（避免同时向 PTY 发中断信号），无选区返回 true（保留中断行为）；
    // 带 Shift 的 C 返回 false（Ctrl+Shift+C 本意复制，无选区时吞掉误中断）。
    // 粘贴优先判定：Shift+Insert 按粘贴处理（不论 Ctrl 是否按下）；Ctrl/Cmd+V 返回 false——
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

    // 自身容器尺寸变化时测量并提交：拖拽期间冻结网格（不 resize、不上报 PTY），
    // 尺寸安静 `TERMINAL_RESIZE_SETTLE_MS` 后一次提交——长行折行点不再逐帧变化，
    // 提示符不会左右抖动；网格真的变化时附带一次全量重绘（避开 SIGWINCH 清屏
    // 重绘与 WebGL resize 黑帧）。
    //
    // 渲染器按缓冲区切换：普通 shell 用 DOM 渲染器（resize 不产生 WebGL 黑帧；
    // 拖拽期仍由控制器冻结）；备用屏幕（TUI）用 WebGL 渲染器 + 冻结提交（拖动期间
    // 不 resize，避开 WebGL resize 清空画布导致的持续黑屏）。切换点只在进入/离开 TUI
    // 时发生，切换后补一次 fit 收敛。
    //
    // 最小化/面板隐藏时跳过 fit：最小化时容器被 CSS 最小尺寸托到约 200×120，
    // 直接 fit 会得到 23×6 的极小网格（实测），重排可能丢失历史。用 shouldFitTerminal
    // 跳过隐藏/视口坍缩/零尺寸状态；恢复可见后由 ResizeObserver、visibilitychange
    // 与窗口 resize 重新收敛。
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
          // 网格变更统一走池的排队入口：先落地 rAF 合批输出，再排到 xterm 解析队列
          // 末尾才 resize（xterm 的 write 是异步解析，直接 resize 会让旧几何帧落进
          // 新网格，留下应用模型之外的残留单元格）。网格真变化后池回调
          // `onGridApplied`，由本组件上报 PTY。
          terminalXtermPool.applyGrid(entry.sessionId, dims.cols, dims.rows);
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
      scheduleTerminalFrame(() => resizeController.requestFit());
      if (refitTimer !== null) {
        clearTimeout(refitTimer);
      }
      refitTimer = setTimeout(() => resizeController.requestFit(), TERMINAL_RENDERER_REFIT_MS);
    };
    refitAfterRendererChangeRef.current = refitAfterRendererChange;
    const buffer = entry.terminal.buffer;
    const syncRendererForBuffer = (type: string) => {
      // 宿主不可见 / 窗口隐藏时释放 WebGL 上下文（GPU 内存）；恢复可见后
      // 按当前缓冲区类型重新对齐渲染器，避免隐藏 TUI 长期占用 GPU context。
      const hadWebgl = Boolean(entry.webglAddon);
      if (type === 'alternate' && hostVisibleRef.current && !document.hidden) {
        terminalXtermPool.enableWebgl(sessionId);
      } else {
        terminalXtermPool.disableWebgl(sessionId);
      }
      return Boolean(entry.webglAddon) !== hadWebgl;
    };
    const currentBufferType = (): string => {
      try {
        return entry.terminal.buffer?.active?.type ?? 'normal';
      } catch {
        return 'normal';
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
    const onVisibilityOrResize = () => {
      if (syncRendererForBuffer(currentBufferType())) {
        refitAfterRendererChange();
      }
      if (!document.hidden) {
        resizeController.requestFit();
      }
    };
    document.addEventListener('visibilitychange', onVisibilityOrResize);
    window.addEventListener('resize', onVisibilityOrResize);
    observer.observe(container);

    return () => {
      // 标签切走后组件卸载，池条目仍保留复用；显式降级为不可见并释放 WebGL，
      // 后台会话走 8 KiB 预算且不占 GPU context。
      setTerminalHostVisibility(sessionId, false);
      terminalXtermPool.disableWebgl(sessionId);
      observer.disconnect();
      document.removeEventListener('visibilitychange', onVisibilityOrResize);
      window.removeEventListener('resize', onVisibilityOrResize);
      resizeController.dispose();
      bufferSubscription?.dispose();
      if (refitTimer !== null) {
        clearTimeout(refitTimer);
      }
      if (refitAfterRendererChangeRef.current === refitAfterRendererChange) {
        refitAfterRendererChangeRef.current = null;
      }
      disposable.dispose();
      if (entry.onGridApplied === handleGridApplied) {
        entry.onGridApplied = undefined;
      }
      // 不释放 pool entry — 保留 xterm 实例和 buffer，切换标签时不丢失内容。
      // 常规路径由标签/窗格关闭释放；会话替换失败、创建期间窗格被关闭或抛异常时也会释放。
    };
  }, [sessionId]);

  useEffect(() => {
    if (!sessionId) {
      return;
    }
    setTerminalHostVisibility(sessionId, hostVisible);
    const entry = terminalXtermPool.get(sessionId);
    if (!entry) {
      return;
    }
    let type = 'normal';
    try {
      type = entry.terminal.buffer?.active?.type ?? 'normal';
    } catch {
      type = 'normal';
    }
    const hadWebgl = Boolean(entry.webglAddon);
    if (hostVisible && !document.hidden && type === 'alternate') {
      terminalXtermPool.enableWebgl(sessionId);
    } else {
      terminalXtermPool.disableWebgl(sessionId);
    }
    if (Boolean(entry.webglAddon) !== hadWebgl) {
      // 渲染器切换改变字符宽度度量：需要延迟 fit 收敛网格（隐藏 TUI 恢复路径）。
      refitAfterRendererChangeRef.current?.();
    }
  }, [sessionId, hostVisible]);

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
}
