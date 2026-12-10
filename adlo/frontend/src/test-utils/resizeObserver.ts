/**
 * 共享的 `ResizeObserver` 测试替身。
 *
 * 为什么需要：jsdom 没有 `ResizeObserver`，而组件测试经常要「模拟一次尺寸变化」。
 * 过去每个用例各自 `vi.stubGlobal` 一个空壳类，既重复又容易写出「看起来覆盖了、
 * 其实回调从未执行」的假测试（2026-12-10 实测：面板宽度恢复后的重测分支因此
 * 连续两轮没被真正锁定）。本模块统一提供：
 * - `installResizeObserverMock()`：在 setup 里装一次；
 * - `resizeObservers()`：读当前实例，`trigger()` 手动驱动回调、`observed` 断言 observe 目标；
 * - `resetResizeObservers()`：按用例清空，避免跨用例串实例。
 */

export interface CapturedResizeObserver {
  /** `observe()` 收到的目标（用于断言「观察的是设置面板而不是 documentElement」）。 */
  readonly observed: Element[];
  /** 手动触发一次回调，等价于浏览器报告尺寸变化。 */
  trigger(): void;
}

let records: CapturedResizeObserver[] = [];

/** 装到 `window.ResizeObserver`；重复调用安全（会先清空实例）。 */
export function installResizeObserverMock(): void {
  records = [];
  class ResizeObserverMock implements CapturedResizeObserver {
    readonly observed: Element[] = [];
    constructor(private readonly callback: ResizeObserverCallback) {
      records.push(this);
    }
    observe(target: Element): void {
      this.observed.push(target);
    }
    unobserve(): void {}
    disconnect(): void {}
    takeRecords(): ResizeObserverEntry[] {
      return [];
    }
    trigger(): void {
      this.callback([], this as unknown as ResizeObserver);
    }
  }
  window.ResizeObserver = ResizeObserverMock as unknown as typeof ResizeObserver;
}

/** 当前用例创建的实例（按创建顺序）。 */
export function resizeObservers(): CapturedResizeObserver[] {
  return records;
}

/** 用例之间清空，避免上一个用例的实例被误触发。 */
export function resetResizeObservers(): void {
  records = [];
}
