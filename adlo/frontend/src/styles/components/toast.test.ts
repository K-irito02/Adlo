// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { ruleBody } from '../testing/cssRules';

const toastCss = readFileSync(new URL('./toast.css', import.meta.url), 'utf-8');

describe('toast loading shimmer styles', () => {
  it('reuses the project text-shimmer keyframes and masks the text', () => {
    const shimmer = ruleBody(toastCss, '.adl-toast__message--shimmer');
    expect(shimmer).not.toBeNull();
    expect(shimmer).toContain('background-clip: text');
    expect(shimmer).toContain('-webkit-background-clip: text');
    expect(shimmer).toContain('color: transparent');
    expect(shimmer).toContain('animation: adl-text-shimmer 2s ease-in-out infinite;');
  });

  it('disables the animation under prefers-reduced-motion', () => {
    const reduced = toastCss.slice(toastCss.indexOf('@media (prefers-reduced-motion: reduce)'));
    expect(reduced).toContain('animation: none;');
    expect(reduced).toContain('color: var(--text-secondary);');
  });
});
