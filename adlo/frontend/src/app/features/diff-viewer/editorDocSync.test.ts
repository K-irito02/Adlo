import { describe, expect, it } from 'vitest';
import { normalizeEditorDocText, shouldIgnoreStalePreviewEcho } from './editorDocSync';

describe('editorDocSync', () => {
  it('normalizes CRLF and lone CR to LF for CodeMirror doc comparison', () => {
    expect(normalizeEditorDocText('a\r\nb\r\n')).toBe('a\nb\n');
    expect(normalizeEditorDocText('a\rb')).toBe('a\nb');
    expect(normalizeEditorDocText('a\nb')).toBe('a\nb');
  });

  it('ignores a lagging preview echo while a newer draft is pending', () => {
    expect(
      shouldIgnoreStalePreviewEcho({
        pendingDraft: 'line A\nnewer',
        previewContent: 'line A\n',
      }),
    ).toBe(true);
    expect(
      shouldIgnoreStalePreviewEcho({
        pendingDraft: 'line A\n',
        previewContent: 'line A\n',
      }),
    ).toBe(false);
    expect(
      shouldIgnoreStalePreviewEcho({
        pendingDraft: undefined,
        previewContent: 'line A\n',
      }),
    ).toBe(false);
  });
});
