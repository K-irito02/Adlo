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
 * - 导航内容区**自己不滚动**（`overflow: hidden`）：滚动交给内层
 *   `CustomScrollArea`，外层只负责撑满高度并给出 flex 列上下文；
 * - 工具栏第一行与其它面板同高（40px）。
 *
 * 这些是「删掉就出错」的约束：去掉 `display:flex` 后两区不再并排、
 * 内容区去掉 `display:flex; flex-direction:column` 后内层滚动容器高度退化为 auto
 * （列表模式滚不动、只被裁切）、去掉 40px 后工具栏高度与其它面板不一致。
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

  it('gives the navigator content a flex column so the inner scroll area can size itself', () => {
    // 滚动交给内层 CustomScrollArea（外层**不得**自己 `overflow-y: auto`）：
    // 外层必须是 flex 列容器，`.adl-multitree` 的 `flex: 1; min-height: 0`
    // 才有确定高度；否则列表模式的高度退化为 auto、内层滚不动，只被裁掉。
    const content = ruleBody(
      filesPanelCss,
      '.adl-tool-surface--plugins > .adl-tool-navigator > .adl-tool-navigator__content',
    );
    expect(content).toContain('display: flex');
    expect(content).toContain('flex-direction: column');
    // 外层自己不再滚动，避免出现第二条滚动条。
    expect(content).toContain('overflow: hidden');
    expect(content).not.toContain('overflow-y: auto');
  });

  it('overrides the shared empty-hint spacing with a more specific selector', () => {
    // 空态提示复用了共享的 `.adl-empty-hint`，而共享规则在本文件之后加载；
    // 单类选择器会被「同特异性 + 更晚加载」覆盖（实测 padding 变成 16px）。
    // 因此本面板的规则必须是两段选择器，与加载顺序无关。
    const hint = ruleBody(filesPanelCss, '.adl-empty-hint.adl-plugin-tree__empty-hint');
    expect(hint).toContain('margin: 0 0 var(--space-2)');
    expect(hint).toContain('padding: 0 var(--space-3)');
    // 空态必须水平居中（2026-12-09 用户反馈：展开的空分类里「暂无插件」贴在左边）。
    // 覆盖共享基线时只能改布局，不能把 `text-align` 一起带偏。
    expect(hint).toContain('text-align: center');
  });

  it('centres the plugin list empty hint in both axes when the list has no rows', () => {
    // 列表模式空表时提示独占滚动区；目录模式同一提示仍只水平居中（分类高度由内容决定）。
    const fill = exactRuleBody(
      filesPanelCss,
      '.adl-empty-hint.adl-plugin-tree__empty-hint.adl-plugin-tree__empty-hint--fill',
    );
    expect(fill).toContain('min-height: 100%');
    expect(fill).toContain('align-items: center');
    expect(fill).toContain('justify-content: center');
  });

  it('drops the empty file-tree bottom padding so the empty list does not scroll', () => {
    // 空表时 FlatEntryList 仍渲染空 `<ul class="adl-filetree">`；它的 4px 下内距
    // 会叠加在 100% 空态与滚动层内距上，产生 4px 可滚动溢出与假滚动条。
    expect(exactRuleBody(filesPanelCss, '.adl-plugin-flat .adl-filetree:empty')).toContain(
      'padding-bottom: 0',
    );
  });

  it('keeps the first-row toolbar on the shared 40px baseline', () => {
    const toolbar = ruleBody(filesPanelCss, '.adl-tool-context--plugins');
    expect(toolbar).toContain('min-height: 40px');
  });

  it('keeps the section header on the shared workspace-header contract', () => {
    // 顶层分类改由 SectionHeader + `.adl-multitree-entry__header` 渲染：
    // 段头结构、内距与「悬停让位计数」复用文件面板那份规则，插件面板不得自建。
    // （吸顶与不透明底只在文件 / 变更树的 `--sticky-headers` 变体下生效，
    // 插件目录树用 `CustomScrollArea`、不启用吸顶。）
    expect(ruleBody(filesPanelCss, '.adl-plugin-tree__head')).toBeNull();
    // 悬停让位：插件分类的行内动作与文件面板「悬停工作区名隐藏计数」同一条链。
    const hover = ruleBody(
      filesPanelCss,
      '.adl-multitree-entry__namezone:hover .adl-plugin-tree__actions',
    );
    expect(hover).toContain('opacity: 1');
  });

  it('hides the list status dot on hover/focus and reveals the more-actions entry', () => {
    // 插件列表行由通用扁平列表渲染：状态点与悬停动作用同一套可见性规则。
    const hideStatus = ruleBody(
      filesPanelCss,
      '.adl-plugin-flat__row:hover .adl-plugin-list__status',
    );
    expect(hideStatus).toContain('opacity: 0');
    const showHover = ruleBody(
      filesPanelCss,
      '.adl-plugin-flat__row:hover .adl-plugin-list__hover',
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

  it('centres the plugin search empty hint, including wrapped lines', () => {
    // 用户 2026-12-09 反馈：英文长句在 180px 侧栏里换行后，第二行没有居中。
    // flex 的 `justify-content: center` 只居中收缩宽度的盒子；换行后盒子占满宽度，
    // 必须显式 `text-align: center` 才能逐行居中。
    const empty = exactRuleBody(filesPanelCss, '.adl-plugin-search__empty');
    expect(empty).toContain('text-align: center');
    expect(empty).toContain('align-items: center');
    expect(empty).toContain('justify-content: center');
  });

  it('keeps the lifecycle controls visible and marks the active state without hover', () => {
    // 档案页顶部的三态切换常驻，当前状态不靠 hover 表达：
    // 分段容器给底，当前按钮用 `is-active` + 描边强调。
    const segmented = exactRuleBody(filesPanelCss, '.adl-plugin-archive__segmented');
    expect(segmented).toContain('display: inline-flex');
    const active = exactRuleBody(
      filesPanelCss,
      '.adl-plugin-archive__segmented .adl-btn.is-active',
    );
    expect(active).toContain('border-color: var(--btn-primary-soft-border)');
  });
});
