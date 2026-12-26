// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { ruleBody } from './testing/cssRules';

const filesNavigatorCss = readFileSync(
  new URL('./regions/rightpanel/files-navigator.css', import.meta.url),
  'utf-8',
);
const searchSettingsCss = readFileSync(
  new URL('./regions/rightpanel/search-settings.css', import.meta.url),
  'utf-8',
);

const lines = (body: string) => body.split('\n').map((line) => line.trim());

describe('lazy tree loading/error feedback styles', () => {
  it('keeps the file-tree directory error marker inline and non-shrinking', () => {
    const body = ruleBody(filesNavigatorCss, '.adl-filetree__dir-error');
    expect(body).not.toBeNull();
    const normalized = lines(body!);
    expect(normalized).toContain('display: inline-flex;');
    expect(normalized).toContain('align-items: center;');
    expect(normalized).toContain('flex: none;');
    expect(normalized).toContain('color: var(--text-secondary);');
  });

  it('keeps the ignore-tree retry control centered at 18px with the danger token', () => {
    const body = ruleBody(searchSettingsCss, '.adl-search-ignore__retry');
    expect(body).not.toBeNull();
    const normalized = lines(body!);
    expect(normalized).toContain('display: inline-flex;');
    expect(normalized).toContain('align-items: center;');
    expect(normalized).toContain('justify-content: center;');
    expect(normalized).toContain('width: 18px;');
    expect(normalized).toContain('height: 18px;');
    expect(normalized).toContain('flex-shrink: 0;');
    expect(normalized).toContain('color: var(--danger);');
  });

  it('keeps the ignore-tree root state centered with the spinner/text gap', () => {
    const body = ruleBody(searchSettingsCss, '.adl-search-ignore__state');
    expect(body).not.toBeNull();
    const normalized = lines(body!);
    expect(normalized).toContain('display: flex;');
    expect(normalized).toContain('align-items: center;');
    expect(normalized).toContain('justify-content: center;');
    expect(normalized).toContain('gap: 6px;');
    expect(normalized).toContain('min-height: 72px;');
    expect(normalized).toContain('color: var(--text-muted);');
    const errorBody = ruleBody(searchSettingsCss, '.adl-search-ignore__state--error');
    expect(errorBody).not.toBeNull();
    expect(lines(errorBody!)).toContain('color: var(--danger);');
    const textBody = ruleBody(searchSettingsCss, '.adl-search-ignore__state-text');
    expect(textBody).not.toBeNull();
    expect(lines(textBody!)).toContain('text-overflow: ellipsis;');
    expect(lines(textBody!)).toContain('white-space: nowrap;');
  });
});
