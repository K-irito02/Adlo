// @vitest-environment jsdom
import { describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render } from '@testing-library/react';
import type { WorkspaceTreeNode } from '@adlo/kernel';
import { SearchIgnoreTree } from './SearchIgnoreTree';

const dir = (path: string, children: WorkspaceTreeNode[] = []): WorkspaceTreeNode => ({
  path,
  name: path.split('/').pop() ?? path,
  kind: 'directory',
  children,
});
const file = (path: string): WorkspaceTreeNode => ({
  path,
  name: path.split('/').pop() ?? path,
  kind: 'file',
  children: [],
});

const labels = {
  expandLabel: 'Expand all',
  collapseLabel: 'Collapse all',
  emptyHint: 'empty',
  checkLabel: (name: string) => `Ignore ${name}`,
  loadingLabel: 'Loading',
  retryLabel: 'Retry',
};

function rowPaths(container: HTMLElement): string[] {
  return Array.from(container.querySelectorAll('li.adl-search-ignore__item')).map(
    (row) => row.getAttribute('data-path') ?? '',
  );
}

function toggleOf(container: HTMLElement, path: string): HTMLButtonElement {
  return container.querySelector(
    `[data-path="${path}"] .adl-search-ignore__toggle`,
  ) as HTMLButtonElement;
}

function expandAllButton(container: HTMLElement): HTMLButtonElement {
  return container.querySelector(
    '.adl-search-ignore__toolbar-group:last-child button',
  ) as HTMLButtonElement;
}

describe('SearchIgnoreTree lazy loading', () => {
  it('delays the root Spinner, keeps it 300ms once shown, and retries on root error', () => {
    vi.useFakeTimers();
    try {
      const { container, rerender } = render(
        <SearchIgnoreTree
          nodes={[]}
          ignoredPaths={[]}
          onChange={() => {}}
          rootLoading
          {...labels}
        />,
      );
      expect(container.querySelector('.adl-spinner')).toBeNull();
      expect(container.querySelector('.adl-search-ignore__toolbar')).toBeNull();
      expect(container.querySelector('.adl-empty-hint')).toBeNull();
      act(() => {
        vi.advanceTimersByTime(149);
      });
      expect(container.querySelector('.adl-spinner')).toBeNull();
      act(() => {
        vi.advanceTimersByTime(1);
      });
      expect(container.querySelector('.adl-spinner')).toBeTruthy();

      const onRetryRoot = vi.fn();
      rerender(
        <SearchIgnoreTree
          nodes={[]}
          ignoredPaths={[]}
          onChange={() => {}}
          rootError="Permission denied"
          onRetryRoot={onRetryRoot}
          {...labels}
        />,
      );
      act(() => {
        vi.advanceTimersByTime(299);
      });
      expect(container.querySelector('.adl-spinner')).toBeTruthy();
      act(() => {
        vi.advanceTimersByTime(1);
      });
      const alert = container.querySelector('[role="alert"]');
      expect(alert?.textContent).toContain('Permission denied');
      act(() => {
        fireEvent.click(container.querySelector('.adl-search-ignore__retry') as HTMLButtonElement);
      });
      expect(onRetryRoot).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it('loads a directory only when expanded, delays the Spinner, then renders all children', () => {
    vi.useFakeTimers();
    try {
      const onLoadDir = vi.fn();
      const base = {
        ignoredPaths: [] as string[],
        onChange: () => {},
        onLoadDir,
        ...labels,
      };
      const roots = [dir('docs'), dir('src')];
      const { container, rerender } = render(
        <SearchIgnoreTree
          {...base}
          nodes={roots}
          loadedDirs={{ '': true }}
          loadingDirs={{}}
          errorDirs={{}}
        />,
      );
      expect(rowPaths(container)).toEqual(['docs', 'src']);
      expect(onLoadDir).not.toHaveBeenCalled();
      expect(toggleOf(container, 'docs').getAttribute('aria-label')).toBe('Expand all');

      act(() => {
        fireEvent.click(toggleOf(container, 'docs'));
      });
      expect(onLoadDir).toHaveBeenCalledTimes(1);
      expect(onLoadDir).toHaveBeenCalledWith('docs');
      // 展开后按钮名称保持恒定，状态只由 aria-expanded/title 表达。
      expect(toggleOf(container, 'docs').getAttribute('aria-label')).toBe('Expand all');
      expect(toggleOf(container, 'docs').getAttribute('aria-expanded')).toBe('true');

      rerender(
        <SearchIgnoreTree
          {...base}
          nodes={roots}
          loadedDirs={{ '': true }}
          loadingDirs={{ docs: true }}
          errorDirs={{}}
        />,
      );
      expect(container.querySelector('[data-path="docs"] .adl-spinner')).toBeNull();
      act(() => {
        vi.advanceTimersByTime(149);
      });
      expect(container.querySelector('[data-path="docs"] .adl-spinner')).toBeNull();
      act(() => {
        vi.advanceTimersByTime(1);
      });
      expect(container.querySelector('[data-path="docs"] .adl-spinner')).toBeTruthy();
      expect(rowPaths(container)).toEqual(['docs', 'src']);

      rerender(
        <SearchIgnoreTree
          {...base}
          nodes={[dir('docs', [dir('docs/deep'), file('docs/a.md')]), dir('src')]}
          loadedDirs={{ '': true, docs: true }}
          loadingDirs={{ docs: false }}
          errorDirs={{}}
        />,
      );
      expect(rowPaths(container)).toEqual(['docs', 'docs/deep', 'docs/a.md', 'src']);
      // 已显示的 Spinner 至少停留 300ms。
      act(() => {
        vi.advanceTimersByTime(299);
      });
      expect(container.querySelector('[data-path="docs"] .adl-spinner')).toBeTruthy();
      act(() => {
        vi.advanceTimersByTime(1);
      });
      expect(container.querySelector('[data-path="docs"] .adl-spinner')).toBeNull();

      // 更深目录只在它自己被展开时请求。
      act(() => {
        fireEvent.click(toggleOf(container, 'docs/deep'));
      });
      expect(onLoadDir).toHaveBeenLastCalledWith('docs/deep');
      expect(onLoadDir).toHaveBeenCalledTimes(2);
    } finally {
      vi.useRealTimers();
    }
  });

  it('never flashes a Spinner when a directory loads before the delay', () => {
    vi.useFakeTimers();
    try {
      const base = {
        ignoredPaths: [] as string[],
        onChange: () => {},
        onLoadDir: () => {},
        ...labels,
      };
      const { container, rerender } = render(
        <SearchIgnoreTree
          {...base}
          nodes={[dir('docs')]}
          loadedDirs={{ '': true }}
          loadingDirs={{ docs: true }}
          errorDirs={{}}
        />,
      );
      rerender(
        <SearchIgnoreTree
          {...base}
          nodes={[dir('docs', [file('docs/a.md')])]}
          loadedDirs={{ '': true, docs: true }}
          loadingDirs={{ docs: false }}
          errorDirs={{}}
        />,
      );
      act(() => {
        vi.advanceTimersByTime(1000);
      });
      expect(container.querySelector('[data-path="docs"] .adl-spinner')).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it('expand-all expands only the first layer, loads nothing deeper and keeps cache on collapse', () => {
    const onLoadDir = vi.fn();
    const base = {
      ignoredPaths: [] as string[],
      onChange: () => {},
      onLoadDir,
      ...labels,
    };
    const roots = [dir('a'), dir('b'), file('README.md')];
    const { container, rerender } = render(
      <SearchIgnoreTree
        {...base}
        nodes={roots}
        loadedDirs={{ '': true }}
        loadingDirs={{}}
        errorDirs={{}}
      />,
    );

    act(() => {
      fireEvent.click(expandAllButton(container));
    });
    expect(onLoadDir.mock.calls.map((call) => call[0])).toEqual(['a', 'b']);

    const loadedNodes = [
      dir('a', [dir('a/sub')]),
      dir('b', [file('b/one.txt')]),
      file('README.md'),
    ];
    rerender(
      <SearchIgnoreTree
        {...base}
        nodes={loadedNodes}
        loadedDirs={{ '': true, a: true, b: true }}
        loadingDirs={{ a: false, b: false }}
        errorDirs={{}}
      />,
    );
    // 第一层目录的子项可见，但 a/sub 不会被展开或请求。
    expect(rowPaths(container)).toEqual(['a', 'a/sub', 'b', 'b/one.txt', 'README.md']);
    expect(onLoadDir).toHaveBeenCalledTimes(2);

    act(() => {
      fireEvent.click(expandAllButton(container));
    });
    expect(rowPaths(container)).toEqual(['a', 'b', 'README.md']);

    act(() => {
      fireEvent.click(expandAllButton(container));
    });
    // 已加载的第一层目录复用缓存，不重复请求。
    expect(rowPaths(container)).toEqual(['a', 'a/sub', 'b', 'b/one.txt', 'README.md']);
    expect(onLoadDir).toHaveBeenCalledTimes(2);
    // 无进度条/百分比 UI。
    expect(container.querySelector('progress')).toBeNull();
    expect(container.textContent).not.toMatch(/%/);
  });

  it('shows an inline error with retry for failed directories', () => {
    const onLoadDir = vi.fn();
    const { container } = render(
      <SearchIgnoreTree
        nodes={[dir('broken')]}
        ignoredPaths={[]}
        onChange={() => {}}
        loadedDirs={{ '': true }}
        loadingDirs={{}}
        errorDirs={{ broken: 'Permission denied' }}
        onLoadDir={onLoadDir}
        {...labels}
      />,
    );
    const retry = container.querySelector(
      '[data-path="broken"] .adl-search-ignore__retry',
    ) as HTMLButtonElement;
    expect(retry).toBeTruthy();
    expect(retry.getAttribute('title')).toBe('Permission denied');
    act(() => {
      fireEvent.click(retry);
    });
    expect(onLoadDir).toHaveBeenCalledWith('broken');
  });

  it('keeps deep check/uncheck semantics with lazily loaded children', () => {
    const onChange = vi.fn();
    const { container } = render(
      <SearchIgnoreTree
        nodes={[dir('a', [dir('a/b', [file('a/b/c.md')]), file('a/x.txt')])]}
        ignoredPaths={['a']}
        onChange={onChange}
        loadedDirs={{ '': true, a: true, 'a/b': true }}
        loadingDirs={{}}
        errorDirs={{}}
        onLoadDir={() => {}}
        {...labels}
      />,
    );
    act(() => {
      fireEvent.click(toggleOf(container, 'a'));
    });
    act(() => {
      fireEvent.click(toggleOf(container, 'a/b'));
    });
    expect(rowPaths(container)).toEqual(['a', 'a/b', 'a/b/c.md', 'a/x.txt']);

    const deepCheck = container.querySelector(
      '[data-path="a/b/c.md"] [role="checkbox"]',
    ) as HTMLElement;
    act(() => {
      fireEvent.click(deepCheck);
    });
    expect(onChange).toHaveBeenCalledWith(['a/x.txt']);
  });
});
