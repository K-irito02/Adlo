import React from 'react';
import { describe, it, expect } from 'vitest';
import { render, fireEvent, waitFor } from '@testing-library/react';
import { MenuScrollArea } from './MenuScrollArea';

function setOverflow(
  area: HTMLElement,
  box: {
    scrollHeight: number;
    clientHeight: number;
    scrollWidth: number;
    clientWidth: number;
  },
) {
  Object.defineProperties(area, {
    scrollHeight: { configurable: true, get: () => box.scrollHeight },
    clientHeight: { configurable: true, get: () => box.clientHeight },
    scrollWidth: { configurable: true, get: () => box.scrollWidth },
    clientWidth: { configurable: true, get: () => box.clientWidth },
  });
}

describe('MenuScrollArea', () => {
  it('renders only the thin vertical overlay scrollbar when content overflows both axes', async () => {
    const { container } = render(
      <MenuScrollArea measureDeps={[1]}>
        <div>content</div>
      </MenuScrollArea>,
    );
    const area = container.querySelector('.adl-menu-scroll-area') as HTMLElement;
    setOverflow(area, { scrollHeight: 400, clientHeight: 100, scrollWidth: 400, clientWidth: 100 });
    fireEvent.scroll(area);

    await waitFor(() =>
      expect(container.querySelectorAll('[data-reveal-scrollbar]')).toHaveLength(1),
    );
    const bars = Array.from(container.querySelectorAll<HTMLElement>('[data-reveal-scrollbar]'));
    expect(bars[0].className).toBe('adl-reveal-scrollbar');
    expect(bars[0].dataset.visible).toBe('true');

    const verticalThumb = bars[0].querySelector<HTMLElement>('.adl-reveal-scrollbar__thumb')!;
    expect(verticalThumb.style.height).toBe('25px');
    expect(verticalThumb.style.transform).toBe('translateY(0px)');

    area.scrollTop = 100;
    fireEvent.scroll(area);
    await waitFor(() => expect(verticalThumb.style.transform).toBe('translateY(25px)'));
  });

  it('renders no scrollbar when only content width overflows', async () => {
    const { container } = render(
      <MenuScrollArea measureDeps={[1]}>
        <div>content</div>
      </MenuScrollArea>,
    );
    const area = container.querySelector('.adl-menu-scroll-area') as HTMLElement;
    setOverflow(area, { scrollHeight: 100, clientHeight: 100, scrollWidth: 400, clientWidth: 100 });
    fireEvent.scroll(area);

    await waitFor(() =>
      expect(container.querySelectorAll('[data-reveal-scrollbar]')).toHaveLength(0),
    );
  });

  it('renders no scrollbars when content fits both axes', () => {
    const { container } = render(
      <MenuScrollArea measureDeps={[1]}>
        <div>content</div>
      </MenuScrollArea>,
    );
    const area = container.querySelector('.adl-menu-scroll-area') as HTMLElement;
    setOverflow(area, { scrollHeight: 100, clientHeight: 100, scrollWidth: 100, clientWidth: 100 });
    fireEvent.scroll(area);
    expect(container.querySelectorAll('[data-reveal-scrollbar]')).toHaveLength(0);
  });
});
