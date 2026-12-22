import { describe, expect, it, vi } from 'vitest';
import { act, render } from '@testing-library/react';
import type { EditorView } from '@codemirror/view';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import type { DiffEditorRef, EditorRef } from '@stores/types';

const cm = vi.hoisted(() => {
  class FakeDoc {
    private text: string;
    constructor(text: string) {
      this.text = text;
    }
    toString() {
      return this.text;
    }
    get length() {
      return this.text.length;
    }
  }
  class FakeEditorView {
    state: { doc: FakeDoc };
    dispatch = vi.fn();
    destroy = vi.fn();
    requestMeasure = vi.fn();
    scrollDOM = {};
    constructor(config: { state?: { doc: FakeDoc }; doc?: string }) {
      this.state = config.state ?? { doc: new FakeDoc(config.doc ?? '') };
    }
  }
  class FakeMergeView {
    a: FakeEditorView;
    b: FakeEditorView;
    dom = {};
    destroy = vi.fn();
    constructor(config: { a: { doc: string }; b: { doc: string } }) {
      this.a = new FakeEditorView({ doc: config.a.doc });
      this.b = new FakeEditorView({ doc: config.b.doc });
    }
  }
  return { FakeDoc, FakeEditorView, FakeMergeView };
});

vi.mock('@codemirror/state', () => ({
  EditorState: {
    create: ({ doc }: { doc: string }) => ({ doc: new cm.FakeDoc(doc) }),
    readOnly: { of: () => ({}) },
  },
  Compartment: class {
    of() {
      return {};
    }
    reconfigure() {
      return {};
    }
  },
}));

vi.mock('@codemirror/view', () => ({
  EditorView: Object.assign(cm.FakeEditorView, {
    updateListener: { of: () => ({}) },
    lineWrapping: {},
  }),
  lineNumbers: () => ({}),
}));

vi.mock('@codemirror/merge', () => ({
  MergeView: cm.FakeMergeView,
  unifiedMergeView: () => ({}),
  uncollapseUnchanged: { is: () => false },
}));

vi.mock('@codemirror/language', () => ({
  forceParsing: () => Promise.resolve(),
}));

vi.mock('./sharedExtensions', () => ({
  buildSharedExtensions: () => [],
  lineNumbersCompartment: { reconfigure: () => ({}) },
  wordWrapCompartment: { reconfigure: () => ({}) },
  foldGutterCompartment: { reconfigure: () => ({}) },
  COLLAPSE_UNCHANGED_CONFIG: {},
}));

vi.mock('./diffViewerUtils', () => ({
  getMergeChunks: () => [],
  buildCollapsedUnchangedRanges: () => [],
}));

vi.mock('../editor/cmLanguages', () => ({
  getLanguageExtension: async () => [],
  getLanguageExtensionSync: () => [],
  languageSupportsFolding: () => false,
}));

vi.mock('../editor/cmFoldGutter', () => ({
  createFoldGutterExtension: () => [],
}));

vi.mock('../editor/useFoldMarkerAutoHide', () => ({
  useFoldMarkerAutoHide: () => 'hidden',
}));

vi.mock('../editor/FoldTooltipOverlay', () => ({
  FoldTooltipOverlay: () => null,
}));

vi.mock('./scrollSync', () => ({
  createScrollSync: () => ({ attach: () => {}, detach: () => {} }),
}));

vi.mock('./useDiffResizer', () => ({
  setupDiffResizer: () => () => {},
}));

import { InlineDiffViewer } from './InlineDiffViewer';
import { SideBySideDiffViewer } from './SideBySideDiffViewer';

function wrap(children: React.ReactNode) {
  return (
    <TCopyProvider t={zhCN} locale="zh-CN">
      {children}
    </TCopyProvider>
  );
}

const baseProps = {
  original: 'base\nline\n',
  language: 'plaintext',
  theme: 'light' as const,
  locale: 'zh-CN',
  readOnly: false,
  lineNumbersEnabled: false,
  wordWrap: false,
  fileKey: 'note.txt',
  collapseUnchanged: false,
  extraExtensions: [],
};

describe('diff viewer external sync behavior', () => {
  it('InlineDiffViewer ignores a CRLF-only modified echo without dispatching', async () => {
    let editorRef: DiffEditorRef | EditorRef | undefined;
    const onMount = (editor: DiffEditorRef | EditorRef) => {
      editorRef = editor;
    };
    const { rerender } = render(
      wrap(
        <InlineDiffViewer
          {...baseProps}
          modified={'base\nedited\n'}
          onMount={onMount}
          onChange={() => {}}
        />,
      ),
    );
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    const view = (editorRef as { getView?: () => EditorView } | undefined)?.getView?.() as
      | (EditorView & { dispatch: ReturnType<typeof vi.fn> })
      | undefined;
    expect(view).toBeTruthy();
    view!.dispatch.mockClear();

    rerender(
      wrap(
        <InlineDiffViewer
          {...baseProps}
          modified={'base\r\nedited\r\n'}
          onMount={onMount}
          onChange={() => {}}
        />,
      ),
    );
    expect(view!.dispatch).not.toHaveBeenCalled();
    expect(view!.state.doc.toString()).toBe('base\nedited\n');
  });

  it('SideBySideDiffViewer ignores a CRLF-only modified echo without dispatching', async () => {
    let editorRef: DiffEditorRef | EditorRef | undefined;
    const onMount = (editor: DiffEditorRef | EditorRef) => {
      editorRef = editor;
    };
    const { rerender } = render(
      wrap(
        <SideBySideDiffViewer
          {...baseProps}
          modified={'base\nedited\n'}
          onMount={onMount}
          onChange={() => {}}
        />,
      ),
    );
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    const modifiedEditor = (editorRef as DiffEditorRef | undefined)?.getModifiedEditor?.();
    const view = (modifiedEditor as { getView?: () => EditorView } | undefined)?.getView?.() as
      | (EditorView & { dispatch: ReturnType<typeof vi.fn> })
      | undefined;
    expect(view).toBeTruthy();
    view!.dispatch.mockClear();

    rerender(
      wrap(
        <SideBySideDiffViewer
          {...baseProps}
          modified={'base\r\nedited\r\n'}
          onMount={onMount}
          onChange={() => {}}
        />,
      ),
    );
    expect(view!.dispatch).not.toHaveBeenCalled();
    expect(view!.state.doc.toString()).toBe('base\nedited\n');
  });
});
