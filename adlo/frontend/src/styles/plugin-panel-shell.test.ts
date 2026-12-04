// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, it, expect } from 'vitest';
import { ruleBody } from './testing/cssRules';

const filesPanelCss = readFileSync(
  new URL('./regions/rightpanel/files-panel-core.css', import.meta.url),
  'utf8',
);

/**
 * 插件面板外壳（票 09）的 CSS 契约：
 * - 主体用两列 grid（导航列 + 常驻主区），不是把 `.adl-tool-surface` 的
 *   三列 grid（56/220/1fr）原样沿用；
 * - 折叠导航列时收成单列（`no-navigator`），主区仍在；
 * - 导航内容区可滚动，长列表不撑破 `overflow:hidden` 的侧栏；
 * - 工具栏第一行与其它面板同高（40px）。
 *
 * 这些是「删掉就出错」的约束：去掉 `display:grid` 后两列布局失效、去掉
 * `overflow-y:auto` 后长列表被裁切、去掉 40px 后工具栏高度与其它面板不一致。
 */
describe('plugin panel shell contract', () => {
  it('lays out the surface as a two-column grid with a collapsing single-column mode', () => {
    const surface = ruleBody(filesPanelCss, '.adl-tool-surface--plugins');
    expect(surface).toContain('display: grid');
    expect(surface).toContain('grid-template-columns');

    const collapsed = ruleBody(filesPanelCss, '.adl-tool-surface--plugins.no-navigator');
    expect(collapsed).toContain('grid-template-columns: minmax(0, 1fr)');
  });

  it('scrolls navigator content instead of clipping it', () => {
    const content = ruleBody(
      filesPanelCss,
      '.adl-tool-surface--plugins > .adl-tool-navigator > .adl-tool-navigator__content',
    );
    expect(content).toContain('overflow-y: auto');
  });

  it('keeps the first-row toolbar on the shared 40px baseline', () => {
    const toolbar = ruleBody(filesPanelCss, '.adl-tool-context--plugins');
    expect(toolbar).toContain('min-height: 40px');
  });

  it('pins category heads with sticky and hides counts on hover', () => {
    const head = ruleBody(filesPanelCss, '.adl-plugin-tree__head');
    expect(head).toContain('position: sticky');
    // 吸顶头必须不透明背景：半透明会让滚过的行透出来。
    expect(head).toContain('background: var(--bg-secondary)');

    const hover = ruleBody(filesPanelCss, '.adl-plugin-tree__head:hover .adl-plugin-tree__count');
    expect(hover).toContain('display: none');

    const hoverButtons = ruleBody(
      filesPanelCss,
      '.adl-plugin-tree__head:hover .adl-plugin-tree__hover',
    );
    expect(hoverButtons).toContain('display: flex');
  });

  it('hides the list status dot on hover/focus and reveals the more-actions entry', () => {
    // 票 12：状态点在行末，悬停/聚焦时隐藏让位「更多操作」。
    // 用 opacity 而非 display:none，保证「更多操作」按钮仍在 tab 序内。
    const hideStatus = ruleBody(
      filesPanelCss,
      '.adl-plugin-list__row:hover .adl-plugin-list__status',
    );
    expect(hideStatus).toContain('opacity: 0');
    const showHover = ruleBody(
      filesPanelCss,
      '.adl-plugin-list__row:hover .adl-plugin-list__hover',
    );
    expect(showHover).toContain('opacity: 1');
    expect(showHover).toContain('pointer-events: auto');
    // 默认隐藏「更多操作」，只在悬停/聚焦出现。
    const defaultHover = ruleBody(filesPanelCss, '.adl-plugin-list__hover');
    expect(defaultHover).toContain('opacity: 0');
    expect(defaultHover).toContain('pointer-events: none');
  });

  it('keeps the detail action bar visible and marks the active state without hover', () => {
    // 票 15：主内容区四项操作是常驻可见的，当前状态不能只靠 hover 表达。
    const actions = ruleBody(filesPanelCss, '.adl-plugin-detail__actions');
    expect(actions).toContain('display: flex');
    const active = ruleBody(filesPanelCss, '.adl-plugin-detail__actions .adl-btn.is-active');
    expect(active).toContain('box-shadow');
  });
});
