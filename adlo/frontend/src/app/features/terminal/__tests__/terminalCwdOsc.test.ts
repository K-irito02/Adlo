import { describe, expect, it } from 'vitest';
import { msysPathToWindows, normalizeReportedCwd } from '../terminalCwdOsc';

describe('msysPathToWindows', () => {
  it('converts a drive path', () => {
    expect(msysPathToWindows('/e/AI-DIGITAL-LIFE/SourceWorkspace')).toBe(
      'E:\\AI-DIGITAL-LIFE\\SourceWorkspace',
    );
  });

  it('converts a bare drive root', () => {
    expect(msysPathToWindows('/c')).toBe('C:\\');
  });

  it('converts a lowercase drive and collapes duplicate slashes', () => {
    expect(msysPathToWindows('/d/a//b')).toBe('D:\\a\\b');
  });

  it('rejects WSL-style and relative paths', () => {
    expect(msysPathToWindows('/mnt/c/Users')).toBeNull();
    expect(msysPathToWindows('~/work')).toBeNull();
    expect(msysPathToWindows('relative/path')).toBeNull();
  });
});

describe('normalizeReportedCwd', () => {
  it('accepts a native Windows absolute path as-is', () => {
    expect(normalizeReportedCwd('E:\\work\\sub', { msys: false })).toBe('E:\\work\\sub');
    expect(normalizeReportedCwd('e:/work', { msys: false })).toBe('e:/work');
  });

  it('converts MSYS paths only when the shell is bash', () => {
    expect(normalizeReportedCwd('/e/work', { msys: true })).toBe('E:\\work');
    expect(normalizeReportedCwd('/e/work', { msys: false })).toBeNull();
  });

  it('trims whitespace and rejects empty or non-absolute values', () => {
    expect(normalizeReportedCwd('  E:\\a  ', { msys: false })).toBe('E:\\a');
    expect(normalizeReportedCwd('   ', { msys: true })).toBeNull();
    expect(normalizeReportedCwd('~', { msys: true })).toBeNull();
  });
});
