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
const browserWebviewCss = readFileSync(
  new URL('./regions/rightpanel/browser-webview.css', import.meta.url),
  'utf-8',
);
const landingTsx = readFileSync(
  new URL('../app/features/browser/browser-landing/BrowserLandingPage.tsx', import.meta.url),
  'utf-8',
);

const normalize = (value: string) => value.replace(/\s+/g, ' ').trim();
const LANDING_CONTAINER_PREFIX = '@container browser-landing';

function landingContainerQueries(css: string): string[] {
  return findRuleGroups(css, LANDING_CONTAINER_PREFIX);
}

describe('browser landing minimum width', () => {
  it('gives the right-panel landing the same minimum layout width as the center', () => {
    const rightPanelLanding = normalize(
      ruleBody(landingCss, '.adl-rightpanel .adl-browser-landing') ?? '',
    );
    expect(rightPanelLanding).toContain('min-width: var(--center-width-min, 360px)');

    const rootBody = normalize(ruleBody(landingCss, '.adl-browser-landing') ?? '');
    expect(rootBody).toContain('position: absolute');
    expect(rootBody).toContain('inset: 0');
    expect(rootBody).toContain('overflow: hidden');

    const wrapperBody = normalize(ruleBody(landingCss, '.adl-browser-landing__container') ?? '');
    expect(wrapperBody).toContain('display: flex');
    expect(wrapperBody).toContain('flex-direction: column');
    expect(landingTsx).toContain('className="adl-browser-landing__container"');

    const contentBody = normalize(ruleBody(landingCss, '.adl-browser-landing__content') ?? '');
    expect(contentBody).toContain('padding: 40px');
  });

  it('clips overflowing landing content at the app right edge through the browser host', () => {
    const primaryBodies = listRuleGroups(browserWebviewCss)
      .filter((rule) => normalize(rule.selector) === '.adl-tool-primary--browser')
      .map((rule) => normalize(rule.body));
    expect(primaryBodies.some((body) => body.includes('overflow: hidden'))).toBe(true);
  });

  it('removes the right-panel-only narrow responsive reflow', () => {
    for (const css of [landingCss, shortcutCss, portCss]) {
      expect(landingContainerQueries(css)).toEqual([]);
    }

    // 正向对照：历史窄态容器查询由同一条枚举管道检出。
    const historicalBugCss = `
      @container browser-landing (max-width: 320px) {
        .adl-browser-landing__content { padding: 24px 20px 56px; }
      }
    `;
    expect(landingContainerQueries(historicalBugCss)).toHaveLength(1);
  });
});
