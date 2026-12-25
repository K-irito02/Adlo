import { cleanup, render } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { IconTerminal, IconProfileBash } from '@icons';
import { TerminalProfileIcon } from '../TerminalProfileIcon';

afterEach(cleanup);

describe('TerminalProfileIcon', () => {
  it('maps built-in profiles to their dedicated icons', () => {
    const { container } = render(<TerminalProfileIcon profile="bash" size={14} />);
    const expected = render(<IconProfileBash size={14} decorative />).container;
    expect(container.innerHTML).toBe(expected.innerHTML);
  });

  it('falls back to IconTerminal for prototype-like keys', () => {
    for (const profile of ['constructor', '__proto__', 'toString']) {
      const { container } = render(<TerminalProfileIcon profile={profile as never} size={14} />);
      const expected = render(<IconTerminal size={14} decorative />).container;
      expect(container.innerHTML).toBe(expected.innerHTML);
      cleanup();
    }
  });
});
