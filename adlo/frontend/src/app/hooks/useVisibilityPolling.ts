import { useEffect, useRef } from 'react';

export type VisibilityPollingTrigger = 'immediate' | 'interval' | 'resume' | 'focus';

interface VisibilityPollingOptions {
  /** 是否启用轮询；false 时清理计时器与监听器。 */
  active: boolean;
  intervalMs: number;
  tick: (trigger: VisibilityPollingTrigger) => void;
  /** 激活/挂载时是否立即 tick 一次；默认 true。 */
  immediate?: boolean;
  /** 窗口获得焦点时是否立即 tick（隐藏时仅 tick、不启动计时器）；默认 false。 */
  refreshOnFocus?: boolean;
}

function isDocumentHidden(): boolean {
  return document.hidden || document.visibilityState === 'hidden';
}

/**
 * 仅在组件激活且页面可见时轮询：
 * - `active && !document.hidden` 时按 `immediate` 立即 tick 并启动 interval；
 * - `visibilitychange` 隐藏时停表，恢复可见时立即 tick 并重启 interval；
 * - `active` 为 false 或卸载时清理计时器与监听器；
 * - `intervalMs` 变化时重建计时器；`tick` 身份变化经 ref 读取，不打断既有轮询。
 */
export function useVisibilityPolling({
  active,
  intervalMs,
  tick,
  immediate = true,
  refreshOnFocus = false,
}: VisibilityPollingOptions): void {
  const tickRef = useRef(tick);
  tickRef.current = tick;

  useEffect(() => {
    if (!active) {
      return;
    }
    let timerId: number | undefined;
    const stop = () => {
      if (timerId !== undefined) {
        window.clearInterval(timerId);
        timerId = undefined;
      }
    };
    const startTimer = () => {
      if (timerId !== undefined) {
        return;
      }
      timerId = window.setInterval(() => tickRef.current('interval'), intervalMs);
    };
    const start = () => {
      if (isDocumentHidden()) {
        return;
      }
      if (immediate) {
        tickRef.current('immediate');
      }
      startTimer();
    };
    const onVisibilityChange = () => {
      if (isDocumentHidden()) {
        stop();
        return;
      }
      // 连续两次 visible 事件也先清理旧计时器，避免泄漏或叠加 interval。
      stop();
      tickRef.current('resume');
      startTimer();
    };
    const onFocus = refreshOnFocus
      ? () => {
          tickRef.current('focus');
          if (!isDocumentHidden()) {
            startTimer();
          }
        }
      : undefined;

    start();
    document.addEventListener('visibilitychange', onVisibilityChange);
    if (onFocus) {
      window.addEventListener('focus', onFocus);
    }
    return () => {
      stop();
      document.removeEventListener('visibilitychange', onVisibilityChange);
      if (onFocus) {
        window.removeEventListener('focus', onFocus);
      }
    };
  }, [active, intervalMs, immediate, refreshOnFocus]);
}
