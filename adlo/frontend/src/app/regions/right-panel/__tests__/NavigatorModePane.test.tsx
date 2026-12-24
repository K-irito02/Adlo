import React, { useEffect } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, render, screen, fireEvent } from '@testing-library/react';
import { NavigatorModePane } from '../NavigatorModePane';

afterEach(() => cleanup());

describe('NavigatorModePane', () => {
  it('首次激活前不挂载内容，激活后只切换显隐而不卸载重建', () => {
    let mounts = 0;
    let unmounts = 0;
    function Child() {
      useEffect(() => {
        mounts += 1;
        return () => {
          unmounts += 1;
        };
      }, []);
      return <div data-testid="pane-child">child</div>;
    }

    const { rerender } = render(
      <NavigatorModePane active={false}>
        <Child />
      </NavigatorModePane>,
    );
    expect(screen.queryByTestId('pane-child')).toBeNull();

    rerender(
      <NavigatorModePane active>
        <Child />
      </NavigatorModePane>,
    );
    const visible = screen.getByTestId('pane-child');
    expect(visible).toBeTruthy();
    expect(mounts).toBe(1);
    expect(unmounts).toBe(0);

    rerender(
      <NavigatorModePane active={false}>
        <Child />
      </NavigatorModePane>,
    );
    // 切走后仍在 DOM 中，只是隐藏（不卸载 → 不重跑挂载昂贵的树计算）。
    const hidden = screen.getByTestId('pane-child');
    expect(hidden).toBe(visible);
    expect(mounts).toBe(1);
    expect(unmounts).toBe(0);
    expect(hidden.closest('[hidden]')).toBeTruthy();

    rerender(
      <NavigatorModePane active>
        <Child />
      </NavigatorModePane>,
    );
    expect(screen.getByTestId('pane-child')).toBe(visible);
    expect(mounts).toBe(1);
    expect(unmounts).toBe(0);
  });

  it('切换按钮后隐藏态与可见态互斥', () => {
    function Harness() {
      const [active, setActive] = React.useState(true);
      return (
        <>
          <button type="button" onClick={() => setActive((prev) => !prev)}>
            toggle
          </button>
          <NavigatorModePane active={active}>
            <div data-testid="pane-child">child</div>
          </NavigatorModePane>
        </>
      );
    }

    render(<Harness />);
    const pane = screen.getByTestId('pane-child').parentElement as HTMLElement;
    expect(pane.style.display).toBe('flex');
    expect(pane.hidden).toBe(false);

    fireEvent.click(screen.getByText('toggle'));
    expect(pane.style.display).toBe('none');
    expect(pane.hidden).toBe(true);

    fireEvent.click(screen.getByText('toggle'));
    expect(pane.style.display).toBe('flex');
    expect(pane.hidden).toBe(false);
  });
});
