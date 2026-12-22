// @vitest-environment jsdom
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, it, expect } from 'vitest';
import { listRuleGroups, listRulesUsingClass } from './testing/cssRules';

const terminalCss = readFileSync(
  path.resolve(process.cwd(), 'src/styles/regions/rightpanel/terminal-panel.css'),
  'utf-8',
);

/** 真实选择器语义（Element.matches）下某元素生效的声明（`:hover` 用 `.__force-hover` 模拟）。 */
function declarationsFor(css: string, element: Element): Map<string, string> {
  const result = new Map<string, string>();
  for (const { selector, body } of listRuleGroups(css)) {
    const normalized = selector.replace(/:hover\b/g, '.__force-hover');
    let matches = false;
    try {
      matches = element.matches(normalized);
    } catch {
      matches = false;
    }
    if (!matches) {
      continue;
    }
    for (const decl of body.replace(/\/\*[\s\S]*?\*\//g, '').split(';')) {
      const colon = decl.indexOf(':');
      if (colon < 0) {
        continue;
      }
      const prop = decl.slice(0, colon).trim().toLowerCase();
      const value = decl.slice(colon + 1).trim();
      if (prop) {
        result.set(prop, value);
      }
    }
  }
  return result;
}

describe('.adl-tool-primary__scroll--terminal layout', () => {
  it('stacks the live terminal and the terminated error banner in a single column', () => {
    const groups = listRuleGroups(terminalCss).filter((rule) =>
      rule.selector.includes('.adl-tool-primary__scroll--terminal'),
    );
    expect(groups.length).toBeGreaterThan(0);
    expect(
      groups.some(
        (rule) => /display:\s*flex/.test(rule.body) && /flex-direction:\s*column/.test(rule.body),
      ),
    ).toBe(true);
  });
});

describe('.adl-terminal-surface renderer canvas', () => {
  it('paints the terminal background on the renderer canvas and keeps legacy xterm selectors removed', () => {
    const surface = document.createElement('div');
    surface.className = 'adl-terminal-surface';
    expect(declarationsFor(terminalCss, surface).get('background')).toBe('var(--bg-terminal)');

    // 注释感知的类名 token 守卫 + 历史写法自检（`.xterm` 整块底色曾覆盖叠加画布）。
    expect(listRulesUsingClass(terminalCss, 'xterm')).toEqual([]);
    expect(
      listRulesUsingClass('.adl-terminal-canvas .xterm canvas { background: #000; }', 'xterm'),
    ).toHaveLength(1);
    expect(
      listRulesUsingClass('[class~="xterm"] canvas { background: #000; }', 'xterm'),
    ).toHaveLength(1);
    expect(
      listRulesUsingClass('/* .xterm */ .adl-terminal-surface { color: red; }', 'xterm'),
    ).toEqual([]);
  });
});

describe('.adl-terminal-view__scrollbar custom scrollbar', () => {
  it('keeps a 14px hit strip flush to the right edge with a thin 3px thumb that widens on hover/drag', () => {
    const track = document.createElement('div');
    track.className = 'adl-terminal-view__scrollbar';
    const thumb = document.createElement('span');
    thumb.className = 'adl-terminal-view__scrollbar-thumb';
    track.appendChild(thumb);

    const trackStyle = declarationsFor(terminalCss, track);
    expect(trackStyle.get('position')).toBe('absolute');
    expect(trackStyle.get('right')).toBe('0');
    expect(trackStyle.get('width')).toBe('14px');
    expect(trackStyle.get('z-index')).toBe('2');

    const thumbBase = declarationsFor(terminalCss, thumb);
    expect(thumbBase.get('right')).toBe('2px');
    expect(thumbBase.get('width')).toBe('3px');
    expect(thumbBase.get('border-radius')).toBe('var(--radius-full)');

    track.classList.add('__force-hover');
    const hoverStyle = declarationsFor(terminalCss, thumb);
    expect(hoverStyle.get('right')).toBe('0');
    expect(hoverStyle.get('width')).toBe('14px');
    expect(hoverStyle.get('border-radius')).toBe('var(--radius-none)');
    expect(hoverStyle.get('background')).toContain('55%');

    track.classList.remove('__force-hover');
    track.classList.add('is-dragging');
    const dragStyle = declarationsFor(terminalCss, thumb);
    expect(dragStyle.get('right')).toBe('0');
    expect(dragStyle.get('width')).toBe('14px');
    expect(dragStyle.get('border-radius')).toBe('var(--radius-none)');
    expect(dragStyle.get('background')).toContain('55%');
  });
});
