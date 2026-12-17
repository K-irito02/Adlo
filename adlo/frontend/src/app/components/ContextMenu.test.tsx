import React from 'react';
import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { ContextMenu, type ContextMenuItem } from './ContextMenu';

const originalRect = HTMLElement.prototype.getBoundingClientRect;
const originalInnerHeight = Object.getOwnPropertyDescriptor(window, 'innerHeight');
const originalInnerWidth = Object.getOwnPropertyDescriptor(window, 'innerWidth');
const actEnv = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
const previousActEnv = actEnv.IS_REACT_ACT_ENVIRONMENT;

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

const baseItems: ContextMenuItem[] = [
  { id: 'open', label: 'Open', action: vi.fn() },
  { id: 'sep', separator: true },
  { id: 'delete', label: 'Delete', danger: true, action: vi.fn() },
];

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

describe('ContextMenu menu surface', () => {
  it('clamps to the viewport before paint', () => {
    setViewport(1200, 800);
    mockMenuRect(240, 520);
    const unmount = renderBeforePassiveEffects(
      <ContextMenu items={baseItems} position={{ x: 1100, y: 720 }} onClose={vi.fn()} />,
    );
    try {
      const menu = document.querySelector<HTMLElement>('[role="menu"]');
      expect(menu?.style.top).toBe('272px');
      expect(menu?.style.left).toBe('952px');
    } finally {
      unmount();
    }
  });

  it('dismisses on outside mousedown and Escape but not inside clicks', () => {
    const onClose = vi.fn();
    render(<ContextMenu items={baseItems} position={{ x: 20, y: 30 }} onClose={onClose} />);

    fireEvent.mouseDown(screen.getByRole('menuitem', { name: 'Open' }));
    expect(onClose).not.toHaveBeenCalled();

    fireEvent.mouseDown(document.body);
    expect(onClose).toHaveBeenCalledTimes(1);

    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it('focuses the first enabled item, shows the hint card, and closes after an action', () => {
    setViewport(1200, 800);
    mockMenuRect(240, 520);
    const action = vi.fn();
    const onClose = vi.fn();
    const items: ContextMenuItem[] = [
      { id: 'disabled', label: 'Disabled', disabled: true },
      { id: 'action', label: 'Action', action, hint: 'Hint content' },
    ];

    render(<ContextMenu items={items} position={{ x: 20, y: 30 }} onClose={onClose} />);

    const actionButton = screen.getByRole('menuitem', { name: /Action/ });
    expect(actionButton).toHaveFocus();

    fireEvent.mouseEnter(actionButton.querySelector('.adl-menu-item__hint')!);
    expect(document.querySelector('.hint-card')).toHaveTextContent('Hint content');

    fireEvent.click(actionButton);
    expect(action).toHaveBeenCalledTimes(1);
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
