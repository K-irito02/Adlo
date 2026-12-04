// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, it, expect } from 'vitest';
import { exactRuleBody, findRuleGroups, ruleBody } from './testing/cssRules';

const filesNavigatorCss = readFileSync(
  new URL('./regions/rightpanel/files-navigator.css', import.meta.url),
  'utf8',
);
const filesPanelCoreCss = readFileSync(
  new URL('./regions/rightpanel/files-panel-core.css', import.meta.url),
  'utf8',
);
const browserWebviewCss = readFileSync(
  new URL('./regions/rightpanel/browser-webview.css', import.meta.url),
  'utf8',
);

/**
 * 右侧面板「状态筛选按钮」三面板一致性契约（插件 / 浏览器 / 变更）。
 *
 * 背景（2026-12-04）：三处各自复刻过一遍按钮本体，尺寸与配色逐渐漂移——
 * 插件面板高度被单独调到 48px、浏览器面板悬停改了底色、变更面板悬停改了边框色，
 * 用户要求「三个面板这个区域保持一致」。
 *
 * 契约：按钮本体只有一份定义（共享基类），面板级作用域只允许调栅格与标签排版，
 * 不得再各自声明 min-height / background / hover 底色。
 */
describe('right-panel status filter buttons: single source of truth', () => {
  it('defines the button body once, in the shared base class', () => {
    const base = exactRuleBody(filesNavigatorCss, '.adl-tool-navigator__summary-stat');
    expect(base).not.toBeNull();
    // 尺寸：三面板统一 40px。
    expect(base).toContain('min-height: 40px');
    // 平底、无边框（曾在变更/浏览器面板用 border 与 border-color 过渡）。
    expect(base).toContain('background: var(--bg-elevated)');
    expect(base).toContain('border: none');
    expect(base).not.toContain('border-color');
    // 撑满所在栅格列，保证三档等宽。
    expect(base).toContain('width: 100%');
  });

  it('makes hover change only the background, never a border', () => {
    const hover = exactRuleBody(filesNavigatorCss, '.adl-tool-navigator__summary-stat:hover');
    expect(hover).toContain('background: var(--bg-hover)');
    expect(hover).not.toContain('border');
  });

  it('marks the active state by bolding the label instead of drawing a box', () => {
    // 激活态与「激活+悬停」写在同一个分组选择器里；组起点会并入前一条选择器，
    // 故这里按「存在包含该声明的分组规则」判定，而不是逐字比对选择器。
    const activeRule = findRuleGroups(
      filesNavigatorCss,
      '.adl-tool-navigator__summary-stat.is-active',
    ).find((block) => block.includes('background: transparent'));
    expect(activeRule, 'active state must drop the background').toBeDefined();

    const activeLabel = exactRuleBody(
      filesNavigatorCss,
      '.adl-tool-navigator__summary-stat.is-active .adl-tool-navigator__summary-label',
    );
    expect(activeLabel).toContain('font-weight: var(--font-semibold)');
    expect(activeLabel).toContain('color: var(--text-primary)');
  });

  it('no panel re-declares the button body inside its own scope', () => {
    // 面板作用域只允许调栅格（summary-stats）与标签（summary-label）。
    const scopedOverrides: { css: string; selector: string }[] = [
      {
        css: filesPanelCoreCss,
        selector: '.adl-plugin-search .adl-tool-navigator__summary-stat',
      },
      {
        css: browserWebviewCss,
        selector: '.adl-tool-panel--browser .adl-tool-navigator__summary-stat',
      },
    ];
    for (const { css, selector } of scopedOverrides) {
      expect(exactRuleBody(css, selector), `${selector} must not redeclare the body`).toBeNull();
    }
  });

  it('keeps the 3-column equal-width grid in every panel', () => {
    const pluginGrid = exactRuleBody(
      filesPanelCoreCss,
      '.adl-plugin-search .adl-tool-navigator__summary-stats',
    );
    expect(pluginGrid).toContain('grid-template-columns: repeat(3, minmax(0, 1fr))');
    expect(pluginGrid).toContain('width: 100%');

    const browserGrid = exactRuleBody(
      browserWebviewCss,
      '.adl-tool-panel--browser .adl-tool-navigator__summary-stats',
    );
    expect(browserGrid).toContain('grid-template-columns: repeat(3, 1fr)');
    expect(browserGrid).toContain('width: 100%');

    // 变更面板直接用共享基类栅格（无面板级覆盖）。
    const baseGrid = exactRuleBody(filesNavigatorCss, '.adl-tool-navigator__summary-stats');
    expect(baseGrid).toContain('grid-template-columns: repeat(3, minmax(0, 1fr))');
  });

  it('keeps the changes panel toolbar free of a search box', () => {
    // 用户明确要求：不为变更面板新增搜索框（只统一筛选区观感）。
    expect(browserWebviewCss).not.toContain('.adl-tool-panel--changes .adl-tool-search');
    const changesToolbar = ruleBody(filesNavigatorCss, '.adl-tool-navigator__summary');
    expect(changesToolbar).toContain('border-bottom: 1px solid var(--border-subtle)');
    expect(changesToolbar).toContain('background: linear-gradient');
  });
});
