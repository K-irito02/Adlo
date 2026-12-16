// @vitest-environment node
import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import { findRuleGroups, listRuleGroups, ruleBody } from './testing/cssRules';

const toolbarCss = readFileSync(
  new URL('./regions/rightpanel/browser-toolbar.css', import.meta.url),
  'utf-8',
);
const titlebarCss = readFileSync(new URL('./regions/titlebar.css', import.meta.url), 'utf-8');
const terminalPanelCss = readFileSync(
  new URL('./regions/rightpanel/terminal-panel.css', import.meta.url),
  'utf-8',
);
const panelToolbar = readFileSync(
  new URL('../app/features/browser/BrowserToolbar.tsx', import.meta.url),
  'utf-8',
);
const centerToolbar = readFileSync(
  new URL('../app/features/center/CenterBrowserView.tsx', import.meta.url),
  'utf-8',
);

const THRESHOLDS = [190, 165, 125, 85, 48] as const;
const normalize = (value: string) => value.replace(/\s+/g, ' ').trim();

function containerRules(css: string, containerSelector: string) {
  const block = findRuleGroups(css, containerSelector)[0];
  expect(block, `missing ${containerSelector}`).toBeDefined();
  return listRuleGroups(block ?? '');
}

function drawerRules(threshold: (typeof THRESHOLDS)[number]) {
  return containerRules(
    toolbarCss,
    `@container adlo-browser-toolbar-mid (max-width: ${threshold}px)`,
  );
}

function ruleBodyMatching(rules: { selector: string; body: string }[], selectorPart: string) {
  const rule = rules.find((candidate) => candidate.selector.includes(selectorPart));
  expect(rule, `missing rule containing ${selectorPart}`).toBeDefined();
  return normalize(rule?.body ?? '');
}

function expectHiddenDrawerBody(body: string) {
  expect(body).toContain('max-width: 0');
  expect(body).toContain('opacity: 0');
  expect(body).toContain('visibility: hidden');
  expect(body).toContain('pointer-events: none');
  expect(body).toContain('visibility 0s linear var(--duration-200)');
}

function instantHideViolations(css: string): string[] {
  return THRESHOLDS.flatMap((threshold) =>
    findRuleGroups(css, `@container adlo-browser-toolbar-mid (max-width: ${threshold}px)`).flatMap(
      (block) =>
        listRuleGroups(block)
          .filter((rule) => /display\s*:\s*none/.test(rule.body))
          .map((rule) => `${threshold}:${rule.selector}`),
    ),
  );
}

describe('browser toolbar narrow-state collapse', () => {
  it('wraps the middle zone in both the center and right-panel toolbars', () => {
    for (const source of [panelToolbar, centerToolbar]) {
      expect(source).toContain('<div className="adl-tool-context__browser-mid">');
      expect(source).toContain('<div className="adl-tool-context__browser-mid-inner">');
      for (const suffix of ['back', 'forward', 'refresh']) {
        expect(source).toContain(`adl-tool-context__browser-mid-btn--${suffix}`);
      }
    }
  });

  it('progressively collapses the middle zone element by element as space shrinks', () => {
    const toolbarMid = ruleBody(
      toolbarCss,
      '.adl-tool-panel--browser .adl-tool-context__browser-mid',
    );
    expect(normalize(toolbarMid ?? '')).toContain(
      'container: adlo-browser-toolbar-mid / inline-size',
    );

    for (const threshold of THRESHOLDS) {
      expect(
        findRuleGroups(
          toolbarCss,
          `@container adlo-browser-toolbar-mid (max-width: ${threshold}px)`,
        ).length,
        `threshold ${threshold}px`,
      ).toBeGreaterThan(0);
    }

    expectHiddenDrawerBody(ruleBodyMatching(drawerRules(190), '> .adl-tool-search--address'));
    expect(ruleBodyMatching(drawerRules(190), '> .adl-tool-search--address')).toContain(
      'flex-grow: 0',
    );

    for (const [threshold, selectorPart] of [
      [165, ':has(.adl-browser-nav-mode-switch)'],
      [125, ':has(.adl-tool-context__browser-mid-btn--refresh)'],
      [85, ':has(.adl-tool-context__browser-mid-btn--forward)'],
      [48, ':has(.adl-tool-context__browser-mid-btn--back)'],
    ] as const) {
      const body = ruleBodyMatching(drawerRules(threshold), selectorPart);
      expectHiddenDrawerBody(body);
      expect(body).toContain('margin-right: 0');
    }
  });

  it('uses drawer-style width/opacity collapse rather than instant display:none', () => {
    expect(instantHideViolations(toolbarCss)).toEqual([]);
    // 正向对照：同一提取管道对历史 bug 写法返回违规。
    expect(
      instantHideViolations(
        '@container adlo-browser-toolbar-mid (max-width: 190px) { .x { display: none; } }',
      ),
    ).toEqual(['190:.x']);

    const allRules = listRuleGroups(toolbarCss);
    const triggerRule = allRules.find(
      (rule) =>
        rule.selector.includes('> :not(.adl-tool-search--address)') &&
        rule.selector.includes('.adl-tool-context__browser-mid-inner'),
    );
    expect(triggerRule).toBeDefined();
    const triggerBody = normalize(triggerRule?.body ?? '');
    for (const declaration of [
      'max-width: 32px',
      'margin-right: var(--space-1-5)',
      'opacity: 1',
      'visibility: visible',
      'max-width var(--duration-200)',
      'margin-right var(--duration-200)',
      'visibility 0s linear 0s',
    ]) {
      expect(triggerBody).toContain(declaration);
    }

    const searchRule = allRules.find(
      (rule) =>
        rule.selector.includes('> .adl-tool-search--address') &&
        rule.selector.includes('.adl-tool-context__browser-mid-inner'),
    );
    expect(searchRule).toBeDefined();
    const searchBody = normalize(searchRule?.body ?? '');
    for (const declaration of [
      'flex: 1 1 0',
      'max-width: 100%',
      'opacity: 1',
      'visibility: visible',
      'flex-grow var(--duration-200)',
      'visibility 0s linear 0s',
    ]) {
      expect(searchBody).toContain(declaration);
    }
  });

  it('keeps fixed toolbar controls from shrinking/overlapping', () => {
    const fixedRule = listRuleGroups(toolbarCss).find(
      (rule) =>
        rule.selector.includes('.adl-tool-context .tooltip-trigger') &&
        rule.selector.includes('.adl-tool-context__group--files-actions') &&
        rule.selector.includes('.adl-tool-context__iconbtn') &&
        rule.selector.includes('.adl-tool-context__separator'),
    );
    expect(fixedRule).toBeDefined();
    expect(normalize(fixedRule?.body ?? '')).toContain('flex-shrink: 0');

    const searchControlsRule = listRuleGroups(toolbarCss).find(
      (rule) =>
        rule.selector.includes('.adl-tool-search--address > .adl-copy-btn') &&
        rule.selector.includes('.adl-tool-search--address > .tooltip-trigger'),
    );
    expect(searchControlsRule).toBeDefined();
    expect(normalize(searchControlsRule?.body ?? '')).toContain('flex-shrink: 0');
  });

  it('lets terminal and hamburger submenus escape their first-level scroll areas while open', () => {
    const terminalBody = ruleBody(
      terminalPanelCss,
      '.adl-terminal-shell-dropdown .adl-menu-scroll-area:has(.adl-menu__item--has-sub.is-open)',
    );
    expect(normalize(terminalBody ?? '')).toContain('overflow: visible');

    const hamburgerBody = ruleBody(
      titlebarCss,
      '.adl-hamburger__dropdown .adl-menu-scroll-area:has(.adl-hamburger__submenu)',
    );
    expect(normalize(hamburgerBody ?? '')).toContain('overflow: visible');
  });
});
