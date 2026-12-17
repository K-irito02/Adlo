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

const CONTAINER_PREFIX = '@container adlo-browser-toolbar-mid';
const COMPACT_HEADER = '@container adlo-browser-toolbar-mid (max-width: 200px)';
const COMPACT_ADDRESS_SELECTOR =
  '.adl-center-browser .adl-tool-context__browser-mid-inner > .adl-tool-search--address';
const COMPACT_PREVIEW_SELECTOR =
  '.adl-center-browser .adl-tool-context__browser-mid-inner .adl-tool-search__preview';
const DRAWER_INNER_SELECTOR =
  '.adl-tool-panel--browser:not(.adl-center-browser) .adl-tool-context__browser-mid-inner';
const MID_SELECTOR = '.adl-tool-panel--browser .adl-tool-context__browser-mid';
const MID_INNER_SELECTOR = '.adl-tool-panel--browser .adl-tool-context__browser-mid-inner';
const MID_CHILD_SELECTOR =
  '.adl-tool-panel--browser .adl-tool-context__browser-mid-inner > :not(.adl-tool-search--address)';
const ADDRESS_SELECTOR =
  '.adl-tool-panel--browser .adl-tool-context__browser-mid-inner > .adl-tool-search--address';
const FIXED_CONTROLS_SELECTOR =
  '.adl-tool-panel--browser .adl-tool-context .tooltip-trigger, .adl-tool-panel--browser .adl-tool-context__group--files-actions, .adl-tool-panel--browser .adl-tool-context__iconbtn, .adl-tool-panel--browser .adl-tool-context__separator';
const SEARCH_CONTROLS_SELECTOR =
  '.adl-tool-context__browser-mid-inner .adl-tool-search__icon, .adl-tool-context__browser-mid-inner .adl-tool-search--address > .adl-copy-btn, .adl-tool-context__browser-mid-inner .adl-tool-search--address > .tooltip-trigger';

const normalize = (value: string) => value.replace(/\s+/g, ' ').trim();

function exactNormalizedRule(css: string, selector: string): string | null {
  const normalized = normalize(selector);
  return listRuleGroups(css).find((rule) => normalize(rule.selector) === normalized)?.body ?? null;
}

function declarationValue(body: string | null, property: string): string | null {
  if (!body) {
    return null;
  }
  for (const declaration of normalize(body).split(';')) {
    const separator = declaration.indexOf(':');
    if (separator === -1) {
      continue;
    }
    if (declaration.slice(0, separator).trim().toLowerCase() === property) {
      return declaration.slice(separator + 1).trim();
    }
  }
  return null;
}

function isHideDeclaration(declaration: string): boolean {
  const separator = declaration.indexOf(':');
  if (separator === -1) {
    return false;
  }
  const property = declaration.slice(0, separator).trim().toLowerCase();
  const value = declaration
    .slice(separator + 1)
    .trim()
    .toLowerCase();
  if (
    (['max-width', 'width', 'opacity'].includes(property) && value === '0') ||
    (property === 'visibility' && value === 'hidden') ||
    (property === 'pointer-events' && value === 'none')
  ) {
    return true;
  }
  return property === 'display' && value === 'none';
}

interface ToolbarContainerQuery {
  header: string;
  rules: { selector: string; body: string }[];
}

function toolbarContainerQueries(css: string): ToolbarContainerQuery[] {
  return findRuleGroups(css, CONTAINER_PREFIX).map((block) => ({
    header: normalize(block.slice(0, block.indexOf('{')).replace(/\/\*[\s\S]*?\*\//g, '')),
    rules: listRuleGroups(block),
  }));
}

function containerHideViolations(css: string): string[] {
  return toolbarContainerQueries(css).flatMap(({ header, rules }) =>
    rules.flatMap((rule) => {
      const selector = normalize(rule.selector);
      const declarations = normalize(rule.body)
        .split(';')
        .map((declaration) => declaration.trim())
        .filter(Boolean);
      const hiding = declarations.filter(isHideDeclaration);
      if (hiding.length === 0) {
        return [];
      }
      const onlyPreviewDisplayNone =
        selector === COMPACT_PREVIEW_SELECTOR &&
        hiding.length === 1 &&
        hiding[0].replace(/\s+/g, '') === 'display:none';
      return onlyPreviewDisplayNone ? [] : [`${header} :: ${selector} :: ${hiding.join(', ')}`];
    }),
  );
}

describe('browser toolbar narrow behavior', () => {
  it('wraps the middle zone in both the center and right-panel toolbars', () => {
    for (const source of [panelToolbar, centerToolbar]) {
      expect(source).toContain('<div className="adl-tool-context__browser-mid">');
      expect(source).toContain('<div className="adl-tool-context__browser-mid-inner">');
      for (const suffix of ['back', 'forward', 'refresh']) {
        expect(source).toContain(`adl-tool-context__browser-mid-btn--${suffix}`);
      }
    }
  });

  it('keeps the center address box visible as an icon-only compact state at minimum width', () => {
    const toolbarMid = exactNormalizedRule(toolbarCss, MID_SELECTOR);
    expect(declarationValue(toolbarMid, 'container')).toBe(
      'adlo-browser-toolbar-mid / inline-size',
    );

    const queries = toolbarContainerQueries(toolbarCss);
    expect(queries.map((query) => query.header)).toEqual([COMPACT_HEADER]);

    const compact = queries[0].rules;
    expect(compact.map((rule) => normalize(rule.selector))).toEqual([
      COMPACT_ADDRESS_SELECTOR,
      COMPACT_PREVIEW_SELECTOR,
    ]);

    const addressRule = compact.find(
      (rule) => normalize(rule.selector) === COMPACT_ADDRESS_SELECTOR,
    );
    expect(declarationValue(addressRule?.body ?? null, 'padding')).toBe('0 var(--space-1)');
    expect(declarationValue(addressRule?.body ?? null, 'gap')).toBe('var(--space-0-5)');

    const previewRule = compact.find(
      (rule) => normalize(rule.selector) === COMPACT_PREVIEW_SELECTOR,
    );
    expect(declarationValue(previewRule?.body ?? null, 'display')).toBe('none');
  });

  it('clips the right-panel middle zone as a drawer instead of hiding controls', () => {
    const drawerInner = exactNormalizedRule(toolbarCss, DRAWER_INNER_SELECTOR);
    expect(declarationValue(drawerInner, 'min-width')).toBe('260px');

    const toolbarMid = exactNormalizedRule(toolbarCss, MID_SELECTOR);
    expect(declarationValue(toolbarMid, 'overflow')).toBe('hidden');

    const violations = containerHideViolations(toolbarCss);
    expect(violations).toEqual([]);

    // 正向对照：历史抽屉隐藏写法由同一条检测管道报出。
    const historicalBugCss = `
      @container adlo-browser-toolbar-mid (max-width: 190px) {
        .legacy-target {
          max-width: 0;
          opacity: 0;
          visibility: hidden;
          pointer-events: none;
        }
      }
    `;
    expect(containerHideViolations(historicalBugCss)).toEqual([
      '@container adlo-browser-toolbar-mid (max-width: 190px) :: .legacy-target :: max-width: 0, opacity: 0, visibility: hidden, pointer-events: none',
    ]);

    // 预览文本的紧凑态隐藏是允许项，本用例确认该写法不被误报。
    const allowedCompactCss = `
      @container adlo-browser-toolbar-mid (max-width: 200px) {
        ${COMPACT_PREVIEW_SELECTOR} { display: none; }
      }
    `;
    expect(containerHideViolations(allowedCompactCss)).toEqual([]);
  });

  it('keeps layout constraints for the middle zone and fixed controls', () => {
    const innerBody = exactNormalizedRule(toolbarCss, MID_INNER_SELECTOR);
    expect(declarationValue(innerBody, 'display')).toBe('flex');
    expect(declarationValue(innerBody, 'width')).toBe('100%');
    expect(declarationValue(innerBody, 'min-width')).toBe('0');

    const childBody = exactNormalizedRule(toolbarCss, MID_CHILD_SELECTOR);
    expect(declarationValue(childBody, 'flex-shrink')).toBe('0');
    expect(declarationValue(childBody, 'margin-right')).toBe('var(--space-1-5)');

    const addressBody = exactNormalizedRule(toolbarCss, ADDRESS_SELECTOR);
    expect(declarationValue(addressBody, 'flex')).toBe('1 1 0');
    expect(declarationValue(addressBody, 'min-width')).toBe('0');
    expect(declarationValue(addressBody, 'max-width')).toBe('100%');

    const fixedBody = exactNormalizedRule(toolbarCss, FIXED_CONTROLS_SELECTOR);
    expect(declarationValue(fixedBody, 'flex-shrink')).toBe('0');

    const searchControlsBody = exactNormalizedRule(toolbarCss, SEARCH_CONTROLS_SELECTOR);
    expect(declarationValue(searchControlsBody, 'flex-shrink')).toBe('0');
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
