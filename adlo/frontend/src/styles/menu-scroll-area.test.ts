// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { exactRuleBody, listRulesUsingClass } from './testing/cssRules';

const menuScrollCss = readFileSync(
  new URL('./components/menu-scroll-area.css', import.meta.url),
  'utf-8',
);
const settingsCss = readFileSync(new URL('./components/settings.css', import.meta.url), 'utf-8');
const revealCss = readFileSync(
  new URL('./components/reveal-scrollbar.css', import.meta.url),
  'utf-8',
);
const fileTreeBrowserCss = readFileSync(
  new URL('./regions/rightpanel/file-tree-browser.css', import.meta.url),
  'utf-8',
);

const HORIZONTAL_REVEAL_CLASS = 'adl-reveal-scrollbar--horizontal';
const WORKSPACE_MENU_BRIDGE_CLASS = 'adl-multitree-entry__menu-item--with-sub';
const PSEUDO_AFTER_RE = /::?after\b/i;

/** 历史横向 Reveal 规则原样写法：裸类、后代 thumb、hover/active 组合与等价写法。 */
const HISTORICAL_HORIZONTAL_REVEAL_RULES = [
  `.${HORIZONTAL_REVEAL_CLASS} {
  top: auto;
  right: 0;
  bottom: 0;
  left: 0;
  width: auto;
  height: 8px;
}`,
  `.${HORIZONTAL_REVEAL_CLASS} .adl-reveal-scrollbar__thumb {
  top: 2px;
  bottom: auto;
  height: 3px;
}`,
  `.${HORIZONTAL_REVEAL_CLASS}:hover .adl-reveal-scrollbar__thumb,
.${HORIZONTAL_REVEAL_CLASS}:active .adl-reveal-scrollbar__thumb {
  top: 1px;
  height: 5px;
}`,
  `.probe:is(.${HORIZONTAL_REVEAL_CLASS}) {
  opacity: 0;
}`,
  `[class~="${HORIZONTAL_REVEAL_CLASS}"] {
  opacity: 0;
}`,
];

/** 历史工作区菜单桥接伪元素原样写法：::after / :after / hover 组合 / 后代组合。 */
const HISTORICAL_WORKSPACE_MENU_BRIDGE_RULES = [
  `.${WORKSPACE_MENU_BRIDGE_CLASS}::after {
  content: '';
  position: absolute;
  top: 0;
  left: 100%;
  width: 6px;
  height: 100%;
  background: transparent;
}`,
  `.${WORKSPACE_MENU_BRIDGE_CLASS}:after {
  content: '';
  left: 100%;
  width: 6px;
}`,
  `.${WORKSPACE_MENU_BRIDGE_CLASS}:hover::after {
  content: '';
  left: 100%;
  width: 6px;
}`,
  `.probe .${WORKSPACE_MENU_BRIDGE_CLASS}::after {
  content: '';
  left: 100%;
  width: 6px;
}`,
];

describe('menu-card scroll surfaces (vertical-only)', () => {
  it('locks MenuScrollArea to vertical scrolling', () => {
    const body = exactRuleBody(menuScrollCss, '.adl-menu-scroll-area');
    expect(body).not.toBeNull();
    expect(body).toContain('overflow-y: auto');
    expect(body).toContain('overflow-x: hidden');
  });

  it('locks SettingsSelect option list to vertical scrolling', () => {
    const body = exactRuleBody(settingsCss, '.adl-settings-dropdown__list');
    expect(body).not.toBeNull();
    expect(body).toContain('overflow-y: auto');
    expect(body).toContain('overflow-x: hidden');
  });

  it('self-check: the historical horizontal reveal rule is detected', () => {
    for (const rule of HISTORICAL_HORIZONTAL_REVEAL_RULES) {
      expect(listRulesUsingClass(rule, HORIZONTAL_REVEAL_CLASS).length).toBeGreaterThan(0);
    }
    // 前缀相同的更长类名不应误判。
    expect(
      listRulesUsingClass(
        `.${HORIZONTAL_REVEAL_CLASS}-extra { opacity: 0; }`,
        HORIZONTAL_REVEAL_CLASS,
      ),
    ).toHaveLength(0);
  });

  it('ships no horizontal reveal scrollbar styles (menu cards are vertical-only)', () => {
    expect(listRulesUsingClass(revealCss, HORIZONTAL_REVEAL_CLASS)).toHaveLength(0);
  });

  it('self-check: the historical workspace menu hover-bridge rule is detected', () => {
    for (const rule of HISTORICAL_WORKSPACE_MENU_BRIDGE_RULES) {
      const matches = listRulesUsingClass(rule, WORKSPACE_MENU_BRIDGE_CLASS);
      expect(matches.some((candidate) => PSEUDO_AFTER_RE.test(candidate.selector))).toBe(true);
    }
  });

  it('ships no hover-bridge pseudo extending workspace menu rows by 6px', () => {
    const afterRules = listRulesUsingClass(fileTreeBrowserCss, WORKSPACE_MENU_BRIDGE_CLASS).filter(
      (rule) => PSEUDO_AFTER_RE.test(rule.selector),
    );
    expect(afterRules).toEqual([]);
  });
});
