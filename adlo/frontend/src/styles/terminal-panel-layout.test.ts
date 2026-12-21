// @vitest-environment jsdom
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, it, expect } from 'vitest';
import { exactRuleBody, findRuleGroups } from './testing/cssRules';

const terminalCss = readFileSync(
  path.resolve(process.cwd(), 'src/styles/regions/rightpanel/terminal-panel.css'),
  'utf-8',
);

describe('.adl-tool-primary__scroll--terminal layout', () => {
  it('stacks the live terminal and the terminated error banner in a single column', () => {
    const groups = findRuleGroups(terminalCss, '.adl-tool-primary__scroll--terminal');
    expect(groups.length).toBeGreaterThan(0);
    expect(
      groups.some((body) => /display:\s*flex/.test(body) && /flex-direction:\s*column/.test(body)),
    ).toBe(true);
  });
});

describe('.adl-terminal-surface renderer canvas', () => {
  it('paints the terminal background on the renderer canvas and keeps legacy xterm selectors removed', () => {
    const body = exactRuleBody(terminalCss, '.adl-terminal-surface');
    expect(body).not.toBeNull();
    expect(body).toMatch(/(?<![\w-])background\s*:\s*var\(--bg-terminal\)/);
    expect(terminalCss).not.toContain('.xterm');
  });
});

describe('.adl-terminal-view__scrollbar custom scrollbar', () => {
  it('keeps a 14px hit strip flush to the right edge with a thin 3px thumb that widens on hover/drag', () => {
    const track = exactRuleBody(terminalCss, '.adl-terminal-view__scrollbar');
    expect(track).not.toBeNull();
    expect(track).toMatch(/position:\s*absolute/);
    expect(track).toMatch(/right:\s*0/);
    expect(track).toMatch(/width:\s*14px/);
    expect(track).toMatch(/z-index:\s*2/);

    const thumb = exactRuleBody(terminalCss, '.adl-terminal-view__scrollbar-thumb');
    expect(thumb).not.toBeNull();
    expect(thumb).toMatch(/right:\s*2px/);
    expect(thumb).toMatch(/width:\s*3px/);
    expect(thumb).toMatch(/border-radius:\s*var\(--radius-full\)/);

    const hoverGroups = findRuleGroups(terminalCss, '.adl-terminal-view__scrollbar:hover');
    expect(
      hoverGroups.some(
        (body) =>
          /right:\s*0/.test(body) &&
          /width:\s*14px/.test(body) &&
          /border-radius:\s*var\(--radius-none\)/.test(body),
      ),
    ).toBe(true);
    const dragGroups = findRuleGroups(terminalCss, '.adl-terminal-view__scrollbar.is-dragging');
    expect(
      dragGroups.some(
        (body) =>
          /right:\s*0/.test(body) &&
          /width:\s*14px/.test(body) &&
          /border-radius:\s*var\(--radius-none\)/.test(body),
      ),
    ).toBe(true);
  });
});
