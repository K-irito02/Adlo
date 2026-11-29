import { describe, expect, it } from 'vitest';
import type { CopyDict } from '@i18n';
import { describeHarnessVersionError } from '../harnessVersionError';

const t = new Proxy({} as Record<string, string>, {
  get: (_, key) => (typeof key === 'string' ? key : ''),
}) as unknown as CopyDict;

describe('describeHarnessVersionError', () => {
  it('recognises npm/mirror failure text before relying on the code', () => {
    expect(
      describeHarnessVersionError(
        t,
        'IO_ERROR',
        'npm install failed: npm error code E404 404 Not Found',
      ),
    ).toBe('harnessVersionErrorNotFound');
    expect(
      describeHarnessVersionError(t, 'IO_ERROR', 'npm error code ECONNRESET socket hang up'),
    ).toBe('harnessVersionErrorNetwork');
  });

  it('recognises the concurrent-task rejection', () => {
    expect(describeHarnessVersionError(t, 'INVALID_INPUT', 'another version task is running')).toBe(
      'harnessVersionErrorBusy',
    );
  });

  it('recognises file locks and maps known IPC codes', () => {
    expect(describeHarnessVersionError(t, 'IO_ERROR', 'EPERM: operation not permitted')).toBe(
      'harnessVersionErrorIo',
    );
    expect(describeHarnessVersionError(t, 'NETWORK_ERROR', undefined)).toBe(
      'harnessVersionErrorNetwork',
    );
    expect(describeHarnessVersionError(t, 'NOT_FOUND', undefined)).toBe(
      'harnessVersionErrorNotFound',
    );
    // OpenCode 的取消会原样透传 CANCELLED（不设 cancelled），行内提示需保持本地化。
    expect(describeHarnessVersionError(t, 'CANCELLED', undefined)).toBe('harnessVersionCancelled');
  });

  it('falls back to the raw detail (truncated) for unknown codes', () => {
    const long = 'x'.repeat(600);
    const message = describeHarnessVersionError(t, 'SOMETHING_ELSE', long);
    expect(message.startsWith('xxxx')).toBe(true);
    expect(message.endsWith('…')).toBe(true);
    expect(message.length).toBeLessThan(long.length);
  });
});
