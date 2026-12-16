// @vitest-environment node
import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import { findRuleGroups, listRuleGroups, ruleBody } from './testing/cssRules';

const landingCss = readFileSync(
  new URL('../app/features/browser/browser-landing/BrowserLandingPage.css', import.meta.url),
  'utf-8',
);
const shortcutCss = readFileSync(
  new URL('../app/features/browser/browser-landing/ShortcutGrid.css', import.meta.url),
  'utf-8',
);
const portCss = readFileSync(
  new URL('../app/features/browser/browser-landing/LocalPortSection.css', import.meta.url),
  'utf-8',
);
const landingTsx = readFileSync(
  new URL('../app/features/browser/browser-landing/BrowserLandingPage.tsx', import.meta.url),
  'utf-8',
);

const normalize = (value: string) => value.replace(/\s+/g, ' ').trim();

function containerRules(css: string, threshold: number) {
  const block = findRuleGroups(css, `@container browser-landing (max-width: ${threshold}px)`)[0];
  expect(block, `missing browser-landing container at ${threshold}px`).toBeDefined();
  return listRuleGroups(block ?? '');
}

function bodyFor(rules: { selector: string; body: string }[], selector: string) {
  const rule = rules.find((candidate) => candidate.selector === selector);
  expect(rule, `missing rule ${selector}`).toBeDefined();
  return normalize(rule?.body ?? '');
}

function bodyForPart(rules: { selector: string; body: string }[], selectorPart: string) {
  const rule = rules.find((candidate) => candidate.selector.includes(selectorPart));
  expect(rule, `missing rule containing ${selectorPart}`).toBeDefined();
  return normalize(rule?.body ?? '');
}

describe('browser landing narrow layout', () => {
  it('uses a named inline-size container on the inner wrapper and wraps the footer without clipping labels', () => {
    const rootBody = normalize(ruleBody(landingCss, '.adl-browser-landing') ?? '');
    expect(rootBody).not.toContain('container:');
    const wrapperBody = normalize(ruleBody(landingCss, '.adl-browser-landing__container') ?? '');
    expect(wrapperBody).toContain('container: browser-landing / inline-size');
    expect(landingTsx).toContain('className="adl-browser-landing__container"');

    const at320 = containerRules(landingCss, 320);
    const footer320 = bodyFor(at320, '.adl-browser-landing__footer');
    expect(footer320).toContain('flex-wrap: wrap');
    expect(footer320).toContain('bottom: 14px');
    expect(bodyFor(at320, '.adl-browser-landing__content')).toContain('padding: 24px 20px 56px');

    const at240 = containerRules(landingCss, 240);
    const footer240 = bodyFor(at240, '.adl-browser-landing__footer');
    expect(footer240).toContain('flex-direction: column');
    expect(footer240).toContain('bottom: 8px');
    expect(bodyFor(at240, '.adl-browser-landing__footer-divider')).toContain('display: none');
    const footerButtonBase = normalize(
      ruleBody(landingCss, '.adl-browser-landing__footer-btn') ?? '',
    );
    expect(footerButtonBase).toContain('white-space: nowrap');
    expect(bodyFor(at240, '.adl-browser-landing__content')).toContain('padding: 14px 10px 70px');
  });

  it('switches shortcut items to a responsive grid in narrow panels', () => {
    const grid320 = bodyFor(containerRules(shortcutCss, 320), '.adl-shortcut-grid__items');
    expect(grid320).toContain('display: grid');
    expect(grid320).toContain('grid-template-columns: repeat(auto-fill, minmax(48px, 1fr))');

    const rules240 = containerRules(shortcutCss, 240);
    expect(bodyFor(rules240, '.adl-shortcut-grid__items')).toContain(
      'grid-template-columns: repeat(auto-fill, minmax(44px, 1fr))',
    );
    expect(bodyFor(rules240, '.adl-shortcut-card')).toContain('width: 40px');
    expect(bodyFor(rules240, '.adl-shortcut-card__icon')).toContain('width: 28px');
  });

  it('switches local port items to a responsive grid and single column when very narrow', () => {
    const grid320 = bodyFor(containerRules(portCss, 320), '.adl-local-port-section__items');
    expect(grid320).toContain('display: grid');
    expect(grid320).toContain('grid-template-columns: repeat(auto-fill, minmax(132px, 1fr))');
    expect(bodyForPart(containerRules(portCss, 320), '.adl-local-port-card')).toContain(
      'min-width: 0',
    );

    const grid240 = bodyFor(containerRules(portCss, 240), '.adl-local-port-section__items');
    expect(grid240).toContain('grid-template-columns: 1fr');
  });
});
