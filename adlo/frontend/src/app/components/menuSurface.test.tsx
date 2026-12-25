import React, { useRef } from 'react';
import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { MenuScrollArea } from './MenuScrollArea';
import { useMenuSurface, type MenuSurfacePosition } from './menuSurface';

interface RenderRecord {
  open: boolean;
  position: MenuSurfacePosition | null;
  style: { top: number; left: number };
}

function SurfaceProbe({
  open,
  position,
  onClose,
  closeOnScroll,
  onCleanup,
  records,
}: {
  open: boolean;
  position: MenuSurfacePosition | null;
  onClose?: () => void;
  closeOnScroll?: boolean;
  onCleanup?: () => void;
  records?: RenderRecord[];
}) {
  const surface = useMenuSurface({ open, position, onClose, closeOnScroll, onCleanup });
  records?.push({ open, position, style: surface.style });
  if (!open || !position) {
    return null;
  }
  return (
    <MenuScrollArea
      ref={surface.menuRef}
      role="menu"
      className="adl-sidebar-menu"
      style={surface.style}
      measureDeps={[open]}
    >
      <span data-testid="menu-inside">inside</span>
    </MenuScrollArea>
  );
}

function DismissHarness({
  onClose,
  closeOnScroll,
  open = true,
}: {
  onClose: () => void;
  closeOnScroll?: boolean;
  open?: boolean;
}) {
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const surface = useMenuSurface({
    open,
    position: { top: 10, left: 10 },
    onClose,
    closeOnScroll,
    exemptRefs: [triggerRef],
  });
  return (
    <>
      <button ref={triggerRef} type="button" data-testid="trigger">
        trigger
      </button>
      {open ? (
        <MenuScrollArea ref={surface.menuRef} role="menu" style={surface.style}>
          <span data-testid="menu-inside">inside</span>
        </MenuScrollArea>
      ) : null}
    </>
  );
}

const originalRect = HTMLElement.prototype.getBoundingClientRect;
const originalInnerHeight = Object.getOwnPropertyDescriptor(window, 'innerHeight');
const originalInnerWidth = Object.getOwnPropertyDescriptor(window, 'innerWidth');
const actEnv = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
const previousActEnv = actEnv.IS_REACT_ACT_ENVIRONMENT;

function renderBeforePassiveEffects(element: React.ReactNode): () => void {
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  actEnv.IS_REACT_ACT_ENVIRONMENT = false;
  flushSync(() => root.render(element));
  return () => {
    actEnv.IS_REACT_ACT_ENVIRONMENT = false;
    flushSync(() => root.unmount());
    container.remove();
  };
}

function setViewport(width: number, height: number) {
  Object.defineProperty(window, 'innerWidth', { configurable: true, value: width });
  Object.defineProperty(window, 'innerHeight', { configurable: true, value: height });
}

function mockMenuRect(width: number, height: number) {
  HTMLElement.prototype.getBoundingClientRect = function patchedRect() {
    if (this.classList.contains('adl-sidebar-menu')) {
      return {
        x: 0,
        y: 0,
        top: 0,
        left: 0,
        width,
        height,
        right: width,
        bottom: height,
        toJSON: () => ({}),
      } as DOMRect;
    }
    return originalRect.call(this);
  };
}

afterEach(() => {
  cleanup();
  HTMLElement.prototype.getBoundingClientRect = originalRect;
  actEnv.IS_REACT_ACT_ENVIRONMENT = previousActEnv;
  if (originalInnerHeight) {
    Object.defineProperty(window, 'innerHeight', originalInnerHeight);
  }
  if (originalInnerWidth) {
    Object.defineProperty(window, 'innerWidth', originalInnerWidth);
  }
});

describe('useMenuSurface', () => {
  it('clamps to the 8px viewport margin during layout before passive effects run', () => {
    setViewport(1200, 800);
    mockMenuRect(240, 520);
    const unmount = renderBeforePassiveEffects(
      <SurfaceProbe open position={{ top: 720, left: 1100 }} />,
    );
    try {
      const menu = document.querySelector<HTMLElement>('[role="menu"]');
      // 底部：800 - 520 - 8 = 272；右侧：1200 - 240 - 8 = 952
      expect(menu?.style.top).toBe('272px');
      expect(menu?.style.left).toBe('952px');
    } finally {
      unmount();
    }
  });

  it('keeps a position that already fits inside the viewport', () => {
    setViewport(1200, 800);
    mockMenuRect(240, 520);

    render(<SurfaceProbe open position={{ top: 100, left: 120 }} />);

    const menu = screen.getByRole('menu');
    expect(menu.style.top).toBe('100px');
    expect(menu.style.left).toBe('120px');
  });

  it('reopening elsewhere never reuses the previous menu position', () => {
    setViewport(1200, 800);
    mockMenuRect(240, 520);
    const records: RenderRecord[] = [];
    const { rerender } = render(
      <SurfaceProbe open position={{ top: 720, left: 1100 }} records={records} />,
    );

    rerender(<SurfaceProbe open={false} position={null} records={records} />);
    records.length = 0;
    rerender(<SurfaceProbe open position={{ top: 80, left: 90 }} records={records} />);

    const firstOpenRender = records.find((record) => record.open && record.position?.top === 80);
    expect(firstOpenRender?.style).toEqual({ top: 80, left: 90 });
  });

  it('dismisses on outside mousedown and Escape while ignoring inside and exempt targets', () => {
    mockMenuRect(100, 100);
    const onClose = vi.fn();
    render(<DismissHarness onClose={onClose} />);

    fireEvent.mouseDown(screen.getByTestId('menu-inside'));
    fireEvent.mouseDown(screen.getByTestId('trigger'));
    expect(onClose).not.toHaveBeenCalled();

    fireEvent.mouseDown(document.body);
    expect(onClose).toHaveBeenCalledTimes(1);

    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(2);

    fireEvent.keyDown(document, { key: 'a' });
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it('dismisses on outside pointerdown even when the target suppresses compatibility mousedown', () => {
    mockMenuRect(100, 100);
    const onClose = vi.fn();
    render(<DismissHarness onClose={onClose} />);

    // 终端主内容区在 pointerdown 里 preventDefault（抑制兼容 mousedown）并 stopPropagation。
    const suppressPointerDown = document.createElement('div');
    suppressPointerDown.addEventListener('pointerdown', (event) => {
      event.preventDefault();
      event.stopPropagation();
    });
    document.body.appendChild(suppressPointerDown);

    fireEvent.pointerDown(screen.getByTestId('menu-inside'));
    fireEvent.pointerDown(screen.getByTestId('trigger'));
    expect(onClose).not.toHaveBeenCalled();

    fireEvent.pointerDown(suppressPointerDown, { button: 0 });
    expect(onClose).toHaveBeenCalledTimes(1);
    suppressPointerDown.remove();
  });

  it('closes on ancestor scroll only when closeOnScroll is enabled', () => {
    const onCloseWithScroll = vi.fn();
    const withScroll = render(<DismissHarness onClose={onCloseWithScroll} closeOnScroll />);
    fireEvent.scroll(document.body);
    expect(onCloseWithScroll).toHaveBeenCalledTimes(1);
    withScroll.unmount();

    const onCloseWithoutScroll = vi.fn();
    render(<DismissHarness onClose={onCloseWithoutScroll} />);
    fireEvent.scroll(document.body);
    expect(onCloseWithoutScroll).not.toHaveBeenCalled();
  });

  it('runs cleanup when the surface tears down', () => {
    mockMenuRect(100, 100);
    const onCleanup = vi.fn();
    const { unmount } = render(
      <SurfaceProbe open position={{ top: 10, left: 10 }} onCleanup={onCleanup} />,
    );
    unmount();
    expect(onCleanup).toHaveBeenCalledTimes(1);
  });
});
