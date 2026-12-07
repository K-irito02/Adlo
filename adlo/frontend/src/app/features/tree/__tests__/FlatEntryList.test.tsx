import { describe, it, expect, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { FLAT_LIST_PAGE_SIZE, FlatEntryList, type FlatEntry } from '../FlatEntryList';

function rows(count: number): FlatEntry<number>[] {
  return Array.from({ length: count }, (_, index) => ({
    kind: 'row' as const,
    key: `k${index}`,
    icon: <span data-testid={`icon-${index}`} />,
    label: `行 ${index}`,
    source: index,
  }));
}

describe('FlatEntryList', () => {
  it('renders only the first page of a long list', () => {
    render(
      <FlatEntryList
        entries={rows(200)}
        selectedKey={null}
        onActivate={() => {}}
        onContextMenu={() => {}}
        ariaLabel="列表"
      />,
    );
    expect(screen.getAllByRole('treeitem')).toHaveLength(FLAT_LIST_PAGE_SIZE);
    // 还有下一页时保留哨兵，供 IntersectionObserver 续渲染。
    expect(document.querySelector('.adl-flat-list-sentinel')).not.toBeNull();
  });

  it('renders everything when the list fits in one page', () => {
    render(
      <FlatEntryList
        entries={rows(3)}
        selectedKey={null}
        onActivate={() => {}}
        onContextMenu={() => {}}
        ariaLabel="列表"
      />,
    );
    expect(screen.getAllByRole('treeitem')).toHaveLength(3);
    expect(document.querySelector('.adl-flat-list-sentinel')).toBeNull();
  });

  it('marks the selected row', () => {
    render(
      <FlatEntryList
        entries={rows(3)}
        selectedKey="k1"
        onActivate={() => {}}
        onContextMenu={() => {}}
        ariaLabel="列表"
      />,
    );
    const items = screen.getAllByRole('treeitem');
    expect(items[1]).toHaveAttribute('aria-selected', 'true');
    expect(items[1].className).toContain('is-selected');
    expect(items[0]).toHaveAttribute('aria-selected', 'false');
  });

  it('renders separators without making them selectable rows', () => {
    render(
      <FlatEntryList
        entries={[{ kind: 'separator', key: 's1', label: '子目录 / A' }, ...rows(2)]}
        selectedKey={null}
        onActivate={() => {}}
        onContextMenu={() => {}}
        ariaLabel="列表"
      />,
    );
    expect(screen.getByRole('separator')).toHaveTextContent('子目录 / A');
    expect(screen.getAllByRole('treeitem')).toHaveLength(2);
  });

  it('activates and opens the context menu with the entry payload', () => {
    const onActivate = vi.fn();
    const onContextMenu = vi.fn();
    render(
      <FlatEntryList
        entries={rows(2)}
        selectedKey={null}
        onActivate={onActivate}
        onContextMenu={onContextMenu}
        ariaLabel="列表"
      />,
    );
    fireEvent.click(screen.getByText('行 0'));
    expect(onActivate).toHaveBeenCalledWith(expect.objectContaining({ key: 'k0', source: 0 }));

    fireEvent.contextMenu(screen.getByText('行 1'), { clientX: 12, clientY: 34 });
    expect(onContextMenu).toHaveBeenCalledWith(expect.objectContaining({ key: 'k1' }), {
      x: 12,
      y: 34,
    });
  });

  it('lets a caller rename every derived class through baseClassName', () => {
    render(
      <FlatEntryList
        entries={[{ kind: 'separator', key: 's1', label: '分组' }, ...rows(100)]}
        selectedKey={null}
        onActivate={() => {}}
        onContextMenu={() => {}}
        ariaLabel="列表"
        baseClassName="adl-browser-entry__flat"
      />,
    );
    expect(document.querySelector('.adl-browser-entry__flat')).not.toBeNull();
    expect(document.querySelector('.adl-browser-entry__flat-separator')).not.toBeNull();
    expect(document.querySelector('.adl-browser-entry__flat-sentinel')).not.toBeNull();
  });
  it('keeps the selected row mounted even when it sits past the first page', () => {
    render(
      <FlatEntryList
        entries={rows(200)}
        selectedKey="k150"
        onActivate={() => {}}
        onContextMenu={() => {}}
        ariaLabel="列表"
      />,
    );
    expect(screen.getAllByRole('treeitem')).toHaveLength(151);
    expect(screen.getByText('行 150').closest('li')).toHaveAttribute('aria-selected', 'true');
  });
});
