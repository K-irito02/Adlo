import { describe, expect, it, vi } from 'vitest';
import { getOverlayManager } from '../overlayManager';

function createDiv(className?: string): HTMLElement {
  const el = document.createElement('div');
  if (className) {
    el.className = className;
  }
  return el;
}

function setRect(el: HTMLElement, left: number, top: number, right: number, bottom: number) {
  el.getBoundingClientRect = vi.fn(
    () =>
      ({
        left,
        top,
        right,
        bottom,
        width: right - left,
        height: bottom - top,
        x: left,
        y: top,
        toJSON() {},
      }) as DOMRect,
  );
}

function flushFrames(): Promise<void> {
  return new Promise((resolve) => {
    setTimeout(resolve, 30);
  });
}

describe('OverlayManager mutation cost', () => {
  it('鼠标 hover tooltip 的挂载/属性变更不会触发全文档浮层扫描', async () => {
    const manager = getOverlayManager();
    const container = createDiv();
    document.body.appendChild(container);
    setRect(container, 0, 0, 100, 100);
    const cb = vi.fn();
    const unsubscribe = manager.subscribe(container, cb);
    cb.mockClear();

    const querySpy = vi.spyOn(document, 'querySelectorAll');
    const tooltip = createDiv('tooltip');
    document.body.appendChild(tooltip);
    tooltip.setAttribute('data-state', 'open');
    tooltip.style.left = '12px';
    await flushFrames();

    expect(querySpy).not.toHaveBeenCalled();
    unsubscribe();
    querySpy.mockRestore();
  });

  it('一批浮层变更只做一次全文档查询，多个订阅者共享结果', async () => {
    const manager = getOverlayManager();
    const container1 = createDiv();
    const container2 = createDiv();
    document.body.appendChild(container1);
    document.body.appendChild(container2);
    setRect(container1, 0, 0, 100, 100);
    setRect(container2, 200, 0, 300, 100);
    const cb1 = vi.fn();
    const cb2 = vi.fn();
    const unsubscribe1 = manager.subscribe(container1, cb1);
    const unsubscribe2 = manager.subscribe(container2, cb2);
    cb1.mockClear();
    cb2.mockClear();

    const querySpy = vi.spyOn(document, 'querySelectorAll');
    const overlay = createDiv('adl-sidebar-menu');
    document.body.appendChild(overlay);
    setRect(overlay, 50, 50, 150, 150);
    await flushFrames();

    expect(querySpy).toHaveBeenCalledTimes(1);
    expect(cb1).toHaveBeenLastCalledWith(true);
    expect(cb2).toHaveBeenLastCalledWith(false);
    unsubscribe1();
    unsubscribe2();
    querySpy.mockRestore();
  });
});
