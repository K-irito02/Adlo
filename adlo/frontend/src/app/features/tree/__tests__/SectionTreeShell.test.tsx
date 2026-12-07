import { describe, it, expect, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { SectionTreeShell } from '../SectionTreeShell';

interface Section {
  id: string;
}

function renderShell(props: Partial<React.ComponentProps<typeof SectionTreeShell<Section>>> = {}) {
  return render(
    <SectionTreeShell<Section>
      sections={[{ id: 'a' }, { id: 'b' }]}
      expandedState={{ a: true }}
      emptyText="空"
      onClearSelection={() => {}}
      renderSection={(section, isExpanded) => (
        <div data-testid={section.id}>{String(isExpanded)}</div>
      )}
      {...props}
    />,
  );
}

describe('SectionTreeShell', () => {
  it('renders every section and forwards the resolved expand flag', () => {
    renderShell();
    expect(screen.getByTestId('a')).toHaveTextContent('true');
    // 未登记的段按折叠处理，与文件面板工作区头一致。
    expect(screen.getByTestId('b')).toHaveTextContent('false');
  });

  it('shows the empty text when there are no sections', () => {
    renderShell({ sections: [] });
    expect(screen.getByText('空')).toBeInTheDocument();
  });

  it('adds the sticky-headers class only when requested', () => {
    const { container, unmount } = renderShell({ stickyHeaders: true });
    expect(container.firstElementChild?.className).toContain('adl-multitree--sticky-headers');
    unmount();

    const plain = renderShell();
    expect(plain.container.firstElementChild?.className).not.toContain(
      'adl-multitree--sticky-headers',
    );
  });

  it('wires drag handlers only when provided', () => {
    const onPointerDown = vi.fn();
    const { container, unmount } = renderShell({
      dndHandlers: { onPointerDown, onClickCapture: vi.fn() },
    });
    expect(container.firstElementChild?.className).toContain('adl-multitree--dnd');
    fireEvent.pointerDown(container.firstElementChild as Element);
    expect(onPointerDown).toHaveBeenCalledTimes(1);
    unmount();

    const plain = renderShell();
    expect(plain.container.firstElementChild?.className).not.toContain('adl-multitree--dnd');
  });

  it('clears selection only for clicks on its own non-interactive area', () => {
    const onClearSelection = vi.fn();
    const { container } = renderShell({ onClearSelection });

    fireEvent.mouseDown(container.firstElementChild as Element);
    expect(onClearSelection).toHaveBeenCalledTimes(1);

    onClearSelection.mockClear();
    // 树行属交互元素：清选由行自己负责，容器不得抢先清掉。
    const row = document.createElement('div');
    row.className = 'adl-filetree__row';
    container.firstElementChild?.appendChild(row);
    fireEvent.mouseDown(row);
    expect(onClearSelection).not.toHaveBeenCalled();

    // 容器外部的点击不触发（文件 / 变更面板同时挂载时互不干扰）。
    onClearSelection.mockClear();
    fireEvent.mouseDown(document.body);
    expect(onClearSelection).not.toHaveBeenCalled();
  });
});
