// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, it, expect } from 'vitest';
import { ruleBody, exactRuleBody } from './testing/cssRules';

const filesPanelCss = readFileSync(
  new URL('./regions/rightpanel/files-panel-core.css', import.meta.url),
  'utf8',
);
const filesNavigatorCss = readFileSync(
  new URL('./regions/rightpanel/files-navigator.css', import.meta.url),
  'utf8',
);

/**
 * 插件面板外壳（票 09）的 CSS 契约：
 * - 主体是 flex 行（导航列宽度由 `--adl-files-nav-width` inline 变量驱动），不是三列
 *   grid（56/220/1fr）——拖拽线写的是导航列 inline width，grid 轨道会吃掉它；
 * - 折叠导航列时 `PluginsPanel` 整段不渲染 `.adl-tool-navigator`，故不存在对应的
 *   折叠态 CSS（该断言在 `PluginsPanel.test.tsx` 的 DOM 用例里）；
 * - 导航内容区可滚动，长列表不撑破 `overflow:hidden` 的侧栏；
 * - 工具栏第一行与其它面板同高（40px）。
 *
 * 这些是「删掉就出错」的约束：去掉 `display:flex` 后两区不再并排、去掉
 * `overflow-y:auto` 后长列表被裁切、去掉 40px 后工具栏高度与其它面板不一致。
 */
describe('plugin panel shell contract', () => {
  it('lays out the surface as a flex row whose navigator width is driven by the shared width variable', () => {
    // 与文件/变更/浏览器/终端同构：拖拽线写的是导航列 inline width，
    // grid 轨道会吃掉 inline width，因此这里必须是 flex 而不是两列 grid。
    const surface = ruleBody(filesPanelCss, '.adl-tool-surface--plugins');
    expect(surface).toContain('display: flex');
    expect(surface).not.toContain('grid-template-columns');

    const navigator = ruleBody(filesPanelCss, '.adl-tool-surface--plugins > .adl-tool-navigator');
    expect(navigator).toContain('width: var(--adl-files-nav-width');
    expect(navigator).toContain('flex: 0 0 auto');

    // 折叠态没有对应 CSS：PluginsPanel 在 navigatorCollapsed 时整段不渲染导航列，
    // 该行为的断言在 PluginsPanel.test.tsx（DOM 用例），不在这里锁一条死规则。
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

  it('spans the search area edge to edge with an equal-width filter row', () => {
    // 回归（2026-12-04）：`.adl-plugin-search` 曾自带 padding，把搜索区（渐变底 +
    // border-bottom 分隔线）四周内缩——用户看到「渐变没铺满」「分隔线是中断的」。
    // 同时筛选按钮规则用了 `>` 直接子级选择器，放进搜索容器后全部失效、按钮退回窄条。
    const shell = ruleBody(filesPanelCss, '.adl-plugin-search');
    expect(shell).toContain('padding: 0');
    expect(shell).not.toContain('grid-template-columns');

    // 搜索区容器与搜索框本体已下沉到 files-navigator.css 由两面板共享
    // （2026-12-05 R2 收敛）；插件侧只保留栅格，断言随之改读共享真源。
    const searchArea = exactRuleBody(filesNavigatorCss, '.adl-tool-navigator__context--search');
    expect(searchArea).toContain('border-bottom: 1px solid var(--border-subtle)');
    expect(searchArea).toContain('background: linear-gradient');

    const searchBox = exactRuleBody(filesNavigatorCss, '.adl-tool-search--navigator');
    expect(searchBox).toContain('height: 28px');
    expect(searchBox).toContain('border: none');

    // 三档严格等分，按钮撑满所在列。
    const stats = ruleBody(filesPanelCss, '.adl-plugin-search .adl-tool-navigator__summary-stats');
    expect(stats).toContain('grid-template-columns: repeat(3, minmax(0, 1fr))');
    expect(stats).toContain('width: 100%');

    const stat = exactRuleBody(
      filesPanelCss,
      '.adl-plugin-search .adl-tool-navigator__summary-stat',
    );
    // 插件面板不再自己定义按钮本体：观感与尺寸来自共享基类，避免三面板漂移。
    expect(stat).toBeNull();
  });

  it('keeps the detail action bar visible and marks the active state without hover', () => {
    // 票 15：主内容区四项操作是常驻可见的，当前状态不能只靠 hover 表达。
    const actions = ruleBody(filesPanelCss, '.adl-plugin-detail__actions');
    expect(actions).toContain('display: flex');
    const active = ruleBody(filesPanelCss, '.adl-plugin-detail__actions .adl-btn.is-active');
    expect(active).toContain('box-shadow');
  });
});
