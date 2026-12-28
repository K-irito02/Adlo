import { EditorState } from '@codemirror/state';
import { EditorView, lineNumbers } from '@codemirror/view';
import { TCopyContext } from '@i18n/TCopyContext';
import type { CopyDict } from '@i18n';
import { act, renderHook } from '@testing-library/react';
import type { ReactNode } from 'react';
import { describe, expect, it, vi } from 'vitest';
import { gutterHoverSync } from './gutterHoverSync';
import { useFoldTooltipState } from './useFoldTooltipState';

function mockRect(left: number, top: number, width: number, height: number): DOMRect {
  return {
    x: left,
    y: top,
    left,
    top,
    width,
    height,
    right: left + width,
    bottom: top + height,
    toJSON: () => ({}),
  } as DOMRect;
}

describe('useFoldTooltipState gutter hover overlay', () => {
  it('renders the hover highlight inside the gutter and repositions it on scroll without remounting', async () => {
    const view = new EditorView({
      state: EditorState.create({
        doc: 'line 1\nline 2\nline 3\nline 4\nline 5',
        extensions: [lineNumbers()],
      }),
      parent: document.body,
    });
    const wrapper = ({ children }: { children: ReactNode }) => (
      <TCopyContext.Provider value={{ t: {} as CopyDict, locale: 'zh-CN' }}>
        {children}
      </TCopyContext.Provider>
    );
    renderHook(() => useFoldTooltipState(view, true), { wrapper });

    const gutters = view.dom.querySelector('.cm-gutters') as HTMLElement;
    const rows = [...gutters.querySelectorAll<HTMLElement>('.cm-lineNumbers > .cm-gutterElement')];
    expect(rows.length).toBeGreaterThanOrEqual(4);

    const rowHeight = 20;
    let scrollTop = 0;
    const applyLayout = () => {
      const guttersTop = 100 - scrollTop;
      vi.spyOn(gutters, 'getBoundingClientRect').mockReturnValue(mockRect(50, guttersTop, 60, 400));
      rows.forEach((row, index) => {
        vi.spyOn(row, 'getBoundingClientRect').mockReturnValue(
          mockRect(50, guttersTop + index * rowHeight, 60, rowHeight),
        );
      });
    };
    applyLayout();

    await act(async () => {
      rows[1].dispatchEvent(
        new MouseEvent('mousemove', { bubbles: true, clientX: 70, clientY: 135 }),
      );
      await new Promise((resolve) => setTimeout(resolve, 10));
    });

    const overlay = gutters.querySelector<HTMLElement>(':scope > .adl-gutter-hover-overlay');
    expect(overlay).not.toBeNull();
    expect(overlay?.style.position).toBe('absolute');
    expect(overlay?.style.top).toBe('20px');
    expect(document.querySelectorAll('body > .adl-gutter-hover-overlay')).toHaveLength(0);

    scrollTop = 30;
    applyLayout();
    await act(async () => {
      view.scrollDOM.dispatchEvent(new Event('scroll'));
      await new Promise((resolve) => setTimeout(resolve, 10));
    });

    const afterScroll = gutters.querySelector<HTMLElement>(':scope > .adl-gutter-hover-overlay');
    expect(afterScroll).toBe(overlay);
    expect(afterScroll?.style.top).toBe('60px');
    expect(document.querySelectorAll('body > .adl-gutter-hover-overlay')).toHaveLength(0);

    view.destroy();
  });

  it('keeps the gutter hover highlight when hovering a content line triggers mouseover then mousemove', async () => {
    const view = new EditorView({
      state: EditorState.create({
        doc: 'line 1\nline 2\nline 3\nline 4\nline 5',
        extensions: [lineNumbers(), gutterHoverSync()],
      }),
      parent: document.body,
    });
    const wrapper = ({ children }: { children: ReactNode }) => (
      <TCopyContext.Provider value={{ t: {} as CopyDict, locale: 'zh-CN' }}>
        {children}
      </TCopyContext.Provider>
    );
    renderHook(() => useFoldTooltipState(view, true), { wrapper });

    const gutters = view.dom.querySelector('.cm-gutters') as HTMLElement;
    const rows = [...gutters.querySelectorAll<HTMLElement>('.cm-lineNumbers > .cm-gutterElement')];
    rows.forEach((row, index) => {
      vi.spyOn(row, 'getBoundingClientRect').mockReturnValue(
        mockRect(50, 100 + index * 20, 60, 20),
      );
    });
    vi.spyOn(gutters, 'getBoundingClientRect').mockReturnValue(mockRect(50, 100, 60, 400));

    const lines = [...view.contentDOM.querySelectorAll<HTMLElement>('.cm-line')];
    expect(lines.length).toBeGreaterThanOrEqual(2);
    const line = lines[1];
    vi.spyOn(line, 'getBoundingClientRect').mockReturnValue(mockRect(110, 120, 400, 20));

    await act(async () => {
      line.dispatchEvent(
        new MouseEvent('mouseover', { bubbles: true, clientX: 200, clientY: 130 }),
      );
      line.dispatchEvent(
        new MouseEvent('mousemove', { bubbles: true, clientX: 200, clientY: 130 }),
      );
      await new Promise((resolve) => setTimeout(resolve, 10));
    });

    expect(gutters.querySelector(':scope > .adl-gutter-hover-overlay')).not.toBeNull();

    view.destroy();
  });
});
