import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import React from 'react';
import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { render, screen, fireEvent } from '@testing-library/react';
import { TCopyProvider } from '../../../i18n/TCopyContext';
import { BrowserDownloadContextMenu } from '../BrowserDownloadContextMenu';
import type { DownloadRecord } from '@shared/ipc/download';

const mockT = {
  browserDownloadOpenFile: 'Open file',
  browserDownloadShowInFolder: 'Show in folder',
  browserDownloadCopyLink: 'Copy link',
  browserDownloadRemoveRecord: 'Remove record',
  browserDownloadDeleteFile: 'Delete file',
  browserDownloadRedownload: 'Redownload',
};

function makeRecord(overrides: Partial<DownloadRecord> = {}): DownloadRecord {
  return {
    id: 'dl-1',
    url: 'https://example.com/file.zip',
    file_name: 'file.zip',
    file_path: '/downloads/file.zip',
    total_bytes: 1000,
    bytes_received: 1000,
    mime_type: 'application/zip',
    status: 'completed',
    interrupt_reason: null,
    created_at: Date.now() / 1000,
    completed_at: Date.now() / 1000,
    source_tab_id: null,
    resumable: null,
    ...overrides,
  };
}

const originalRect = HTMLElement.prototype.getBoundingClientRect;
const originalInnerHeight = Object.getOwnPropertyDescriptor(window, 'innerHeight');
const originalInnerWidth = Object.getOwnPropertyDescriptor(window, 'innerWidth');
const actEnv = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
const previousActEnv = actEnv.IS_REACT_ACT_ENVIRONMENT;

function setViewport(width: number, height: number) {
  Object.defineProperty(window, 'innerWidth', { configurable: true, value: width });
  Object.defineProperty(window, 'innerHeight', { configurable: true, value: height });
}

function mockMenuRectByStyle(width = 240, height = 520) {
  HTMLElement.prototype.getBoundingClientRect = function patchedRect() {
    if (this.classList.contains('adl-sidebar-menu')) {
      const left = Number.parseFloat(this.style.left) || 0;
      const top = Number.parseFloat(this.style.top) || 0;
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

describe('BrowserDownloadContextMenu', () => {
  const defaultProps = {
    position: { x: 100, y: 100 },
    onClose: vi.fn(),
    onOpenFile: vi.fn(),
    onShowInFolder: vi.fn(),
    onDeleteFile: vi.fn(),
    onRemoveRecord: vi.fn(),
    onCopyLink: vi.fn(),
    onRedownload: vi.fn(),
  };

  beforeEach(() => {
    vi.clearAllMocks();
  });

  afterEach(() => {
    HTMLElement.prototype.getBoundingClientRect = originalRect;
    actEnv.IS_REACT_ACT_ENVIRONMENT = previousActEnv;
    if (originalInnerHeight) {
      Object.defineProperty(window, 'innerHeight', originalInnerHeight);
    }
    if (originalInnerWidth) {
      Object.defineProperty(window, 'innerWidth', originalInnerWidth);
    }
  });

  it('hides redownload for http(s) completed record with existing file', () => {
    const record = makeRecord({ status: 'completed', file_path: '/downloads/file.zip' });
    render(
      <TCopyProvider t={mockT as any} locale="en-US">
        <BrowserDownloadContextMenu
          {...defaultProps}
          record={record}
          fileState={{ id: record.id, exists: true, in_default_dir: true, error: null }}
        />
      </TCopyProvider>,
    );
    expect(
      screen.queryByRole('menuitem', { name: mockT.browserDownloadRedownload }),
    ).not.toBeInTheDocument();
  });

  it('shows redownload for completed record with missing file', () => {
    const record = makeRecord({ status: 'completed', file_path: '' });
    render(
      <TCopyProvider t={mockT as any} locale="en-US">
        <BrowserDownloadContextMenu
          {...defaultProps}
          record={record}
          fileState={{ id: record.id, exists: false, in_default_dir: true, error: null }}
        />
      </TCopyProvider>,
    );
    expect(
      screen.getByRole('menuitem', { name: mockT.browserDownloadRedownload }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole('menuitem', { name: mockT.browserDownloadOpenFile }),
    ).not.toBeInTheDocument();
    expect(
      screen.queryByRole('menuitem', { name: mockT.browserDownloadShowInFolder }),
    ).not.toBeInTheDocument();
    expect(
      screen.queryByRole('menuitem', { name: mockT.browserDownloadDeleteFile }),
    ).not.toBeInTheDocument();
    expect(
      screen.getByRole('menuitem', { name: mockT.browserDownloadRemoveRecord }),
    ).toBeInTheDocument();
  });

  it('shows redownload for failed record', () => {
    const record = makeRecord({ status: 'failed', file_path: '' });
    render(
      <TCopyProvider t={mockT as any} locale="en-US">
        <BrowserDownloadContextMenu {...defaultProps} record={record} />
      </TCopyProvider>,
    );
    expect(
      screen.getByRole('menuitem', { name: mockT.browserDownloadRedownload }),
    ).toBeInTheDocument();
  });

  it('shows redownload for canceled record', () => {
    const record = makeRecord({ status: 'canceled', file_path: '' });
    render(
      <TCopyProvider t={mockT as any} locale="en-US">
        <BrowserDownloadContextMenu {...defaultProps} record={record} />
      </TCopyProvider>,
    );
    expect(
      screen.getByRole('menuitem', { name: mockT.browserDownloadRedownload }),
    ).toBeInTheDocument();
  });

  it('hides redownload for active record', () => {
    const record = makeRecord({ status: 'in_progress' });
    render(
      <TCopyProvider t={mockT as any} locale="en-US">
        <BrowserDownloadContextMenu {...defaultProps} record={record} />
      </TCopyProvider>,
    );
    expect(
      screen.queryByRole('menuitem', { name: mockT.browserDownloadRedownload }),
    ).not.toBeInTheDocument();
  });

  it('hides redownload for paused record', () => {
    const record = makeRecord({ status: 'paused' });
    render(
      <TCopyProvider t={mockT as any} locale="en-US">
        <BrowserDownloadContextMenu {...defaultProps} record={record} />
      </TCopyProvider>,
    );
    expect(
      screen.queryByRole('menuitem', { name: mockT.browserDownloadRedownload }),
    ).not.toBeInTheDocument();
  });

  it('hides redownload and copy link for blob URLs', () => {
    const record = makeRecord({ url: 'blob://internal-id', status: 'failed', file_path: '' });
    render(
      <TCopyProvider t={mockT as any} locale="en-US">
        <BrowserDownloadContextMenu {...defaultProps} record={record} />
      </TCopyProvider>,
    );
    expect(
      screen.queryByRole('menuitem', { name: mockT.browserDownloadRedownload }),
    ).not.toBeInTheDocument();
    expect(
      screen.queryByRole('menuitem', { name: mockT.browserDownloadCopyLink }),
    ).not.toBeInTheDocument();
  });

  it('disables redownload while redownloading', () => {
    const record = makeRecord({ status: 'failed', file_path: '' });
    render(
      <TCopyProvider t={mockT as any} locale="en-US">
        <BrowserDownloadContextMenu {...defaultProps} record={record} redownloading />
      </TCopyProvider>,
    );
    const item = screen.getByRole('menuitem', { name: mockT.browserDownloadRedownload });
    expect(item).toBeDisabled();
  });

  it('calls onRedownload when redownload item clicked', () => {
    const record = makeRecord({ status: 'failed', file_path: '' });
    render(
      <TCopyProvider t={mockT as any} locale="en-US">
        <BrowserDownloadContextMenu {...defaultProps} record={record} />
      </TCopyProvider>,
    );
    fireEvent.click(screen.getByRole('menuitem', { name: mockT.browserDownloadRedownload }));
    expect(defaultProps.onRedownload).toHaveBeenCalledWith(record);
    expect(defaultProps.onClose).toHaveBeenCalled();
  });

  it('clamps inside the viewport during the layout phase before paint', () => {
    setViewport(1200, 800);
    mockMenuRectByStyle(240, 520);
    const record = makeRecord();
    const unmount = renderBeforePassiveEffects(
      <TCopyProvider t={mockT as any} locale="en-US">
        <BrowserDownloadContextMenu
          {...defaultProps}
          position={{ x: 1100, y: 720 }}
          record={record}
        />
      </TCopyProvider>,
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

  it('keeps at least an 8px margin when the menu is wider than the viewport', () => {
    setViewport(400, 300);
    mockMenuRectByStyle(500, 200);
    const record = makeRecord();
    render(
      <TCopyProvider t={mockT as any} locale="en-US">
        <BrowserDownloadContextMenu
          {...defaultProps}
          position={{ x: 100, y: 50 }}
          record={record}
        />
      </TCopyProvider>,
    );
    const menu = screen.getByRole('menu');
    expect(menu.style.left).toBe('8px');
    expect(menu.style.top).toBe('50px');
  });

  it('dismisses immediately on outside mousedown and Escape, but keeps inside clicks', () => {
    const record = makeRecord();
    render(
      <TCopyProvider t={mockT as any} locale="en-US">
        <BrowserDownloadContextMenu {...defaultProps} record={record} />
      </TCopyProvider>,
    );

    fireEvent.mouseDown(screen.getByRole('menuitem', { name: mockT.browserDownloadRemoveRecord }));
    expect(defaultProps.onClose).not.toHaveBeenCalled();

    fireEvent.mouseDown(document.body);
    expect(defaultProps.onClose).toHaveBeenCalledTimes(1);

    fireEvent.keyDown(document, { key: 'Escape' });
    expect(defaultProps.onClose).toHaveBeenCalledTimes(2);
  });

  it('reports the portal element to the parent and clears it on unmount', () => {
    const record = makeRecord();
    const onPortalRef = vi.fn();
    const { unmount } = render(
      <TCopyProvider t={mockT as any} locale="en-US">
        <BrowserDownloadContextMenu {...defaultProps} record={record} onPortalRef={onPortalRef} />
      </TCopyProvider>,
    );

    expect(onPortalRef).toHaveBeenCalledWith(expect.any(HTMLDivElement));
    expect(document.body).toContain(onPortalRef.mock.calls[0][0]);
    unmount();
    expect(onPortalRef).toHaveBeenLastCalledWith(null);
  });
});
