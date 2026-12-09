// @vitest-environment node
import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import { exactRuleBody, ruleBody } from './testing/cssRules';

const filesPanelCss = readFileSync(
  new URL('./regions/rightpanel/files-panel-core.css', import.meta.url),
  'utf8',
);

/**
 * 插件目录 / 列表两模式的行内细节契约（2026-12-07 用户逐条指定）。
 *
 * 这些是「改回去就会出错」的观感约束，锁住声明字符串；真实级联由
 * `ui-probe.mjs` 的 getComputedStyle 取证。
 */
describe('plugin tree row details', () => {
  it('keeps the plugin name one step smaller than category names', () => {
    // 分类是层级骨架、插件是叶子内容：插件名用更小字号区分层级。
    const pluginLabel = exactRuleBody(
      filesPanelCss,
      '.adl-plugin-tree__node--plugin > .adl-tree-node__row > .adl-tree-node__label',
    );
    expect(pluginLabel).toContain('font-size: 11.5px');
  });

  it('aligns the status dot with the directory count via a shared 18px slot', () => {
    // 状态点与「更多操作」叠在同一个 18px 槽里，右边缘与 `.adl-filetree__count` 对齐。
    const slot = exactRuleBody(filesPanelCss, '.adl-plugin-tree__slot');
    expect(slot).toContain('width: 18px');
    expect(slot).toContain('justify-content: flex-end');
    // 悬停动作绝对定位铺满槽：出现时不推动状态点，也不改变行宽。
    const actionsInSlot = exactRuleBody(
      filesPanelCss,
      '.adl-plugin-tree__slot > .adl-plugin-tree__actions',
    );
    expect(actionsInSlot).toContain('position: absolute');
  });

  it('hides the status dot on hover so the more-actions entry takes its place', () => {
    expect(
      ruleBody(filesPanelCss, '.adl-plugin-tree__node--plugin:hover .adl-plugin-tree__status'),
    ).toContain('opacity: 0');
  });

  it('reveals hover actions on pointer hover or keyboard focus, never on stale focus', () => {
    // 不用 `:focus-within`：点击行内按钮后焦点滞留，鼠标移开动作还挂着不退。
    const rule = ruleBody(
      filesPanelCss,
      '.adl-multitree-entry__namezone:hover .adl-plugin-tree__actions',
    );
    expect(rule).toContain('opacity: 1');
    expect(
      ruleBody(filesPanelCss, '.adl-filetree__row:has(:focus-visible) .adl-plugin-tree__actions'),
    ).toContain('opacity: 1');
    expect(
      ruleBody(filesPanelCss, '.adl-filetree__row:focus-within .adl-plugin-tree__actions'),
    ).toBeNull();
  });

  it('leaves no add-plugin-only style behind on category rows', () => {
    // 「添加插件到此分类」不再是独立按钮，改为分类菜单里的一项。
    // 按钮是否存在由组件层断言（PluginTree.test.tsx「nested category row offers only the
    // category menu」）；这里只锁「移除后没有残留的 add-plugin 专属样式类」。
    expect(ruleBody(filesPanelCss, '.adl-plugin-tree__add')).toBeNull();
  });
});

describe('plugin flat list row details', () => {
  it('matches the bookmark row left padding so the logo is not clipped', () => {
    // 书签行是 `0 var(--space-3) 0 var(--space-0-5)`；插件行必须一致，
    // 否则 Logo 贴边、被行内 label 覆盖。
    // 选择器必须带 `.adl-plugin-flat` 前缀压过共享 `.adl-filetree__row`，
    // 否则 28px 行高与内距被后加载的 24px / 2px 8px 覆盖（用户反馈「文字偏上」）。
    const row = exactRuleBody(filesPanelCss, '.adl-plugin-flat .adl-plugin-flat__row');
    expect(row).toContain('padding: 0 var(--space-3) 0 var(--space-0-5)');
    expect(row).toContain('min-height: 28px');
  });

  it('puts the logo in a 20px icon slot like the bookmark favicon', () => {
    const logo = exactRuleBody(filesPanelCss, '.adl-plugin-flat .adl-plugin-list__logo');
    expect(logo).toContain('width: 20px');
    expect(logo).toContain('overflow: visible');
    // 图片本体 14px；比书签 favicon 的 16px 略小（满版图形视觉重量相当）。
    expect(exactRuleBody(filesPanelCss, '.adl-plugin-logo__img')).toContain('width: 14px');
  });

  it('pins the status dot and the more-actions button to the same 18px slot', () => {
    const slot = exactRuleBody(filesPanelCss, '.adl-plugin-list__slot');
    expect(slot).toContain('width: 18px');
    expect(slot).toContain('justify-content: flex-end');
    const hover = exactRuleBody(filesPanelCss, '.adl-plugin-list__hover');
    expect(hover).toContain('position: absolute');
    expect(hover).toContain('right: calc(var(--space-2) - var(--space-3))');
  });

  it('right-aligns every row-end slot to the same edge as the section count', () => {
    // 顶层计数、嵌套目录计数、插件状态点三者必须落在同一条竖线上（用户反馈）。
    // 段头计数的右缘由 namezone 的 `padding-right: --space-3` 决定，树行与槽必须同值。
    expect(ruleBody(filesPanelCss, '.adl-plugin-tree .adl-tree-node__row')).toContain(
      'padding-right: var(--space-3)',
    );
    // 目录模式（树）与列表模式的状态点都要右对齐在槽内：留 5px 会让点比计数短 5px。
    const treeStatus = exactRuleBody(filesPanelCss, '.adl-plugin-tree__status');
    expect(treeStatus).toContain('margin-right: 0');
    const listStatus = exactRuleBody(filesPanelCss, '.adl-plugin-list__status');
    expect(listStatus).toContain('margin-right: 0');
  });

  it('swaps the nested-category count for the category-actions button on hover', () => {
    // 与段头同一套交互：静止显数字，悬停数字淡出、动作按钮出现在同一槽位。
    // 右内距必须与段头动作同值（--space-2）：段头 `.adl-multitree-entry__actions`
    // 用的就是它，用 --space-3 会让两者相差 4px（用户反馈位置不一致）。
    const meta = exactRuleBody(
      filesPanelCss,
      '.adl-plugin-tree__node--category > .adl-tree-node__row > .adl-filetree__meta',
    );
    expect(meta).toContain('position: absolute');
    expect(meta).toContain('right: var(--space-2)');
    expect(
      ruleBody(
        filesPanelCss,
        '.adl-plugin-tree__node--category:hover > .adl-tree-node__row > .adl-tree-node__count',
      ),
    ).toContain('opacity: 0');
  });

  it('puts the plugin more-actions button on the same right edge as the category actions', () => {
    // 2026-12-09 用户反馈：插件行「更多操作」比分类行「分类操作」左 4px。
    // 分类动作锚在 `right: --space-2`；插件动作在 18px 槽内，槽右缘由行
    // `padding-right: --space-3` 决定，因此槽内必须抵回这两个 token 的差值。
    expect(
      exactRuleBody(filesPanelCss, '.adl-plugin-tree__slot > .adl-plugin-tree__actions'),
    ).toContain('right: calc(var(--space-2) - var(--space-3))');
    expect(exactRuleBody(filesPanelCss, '.adl-plugin-list__hover')).toContain(
      'right: calc(var(--space-2) - var(--space-3))',
    );
  });

  it('clears the shared label negative margin so the plugin name never covers the logo', () => {
    // 共享 `.adl-filetree__label` 的 `margin: 0 -8px` 是为树干线准备的；
    // 扁平行没有树干线，负边距会把文字拉到 Logo 上（用户反馈「logo 和名称重叠」）。
    const label = exactRuleBody(filesPanelCss, '.adl-plugin-flat .adl-filetree__label');
    expect(label).toContain('margin: 0;');
  });

  it('centres the plugin name vertically inside the flat row', () => {
    // 共享规则是 block + flex-start，单行名称会贴行顶（用户反馈「翻译偏上」）。
    const label = exactRuleBody(filesPanelCss, '.adl-plugin-flat .adl-filetree__label');
    expect(label).toContain('display: flex');
    expect(label).toContain('align-items: center');
  });
});

describe('top-level folder selection indicator', () => {
  const browserEntryCss = readFileSync(
    new URL('./regions/rightpanel/browser-tree-entry.css', import.meta.url),
    'utf8',
  );

  it('gives the selected browser bookmark folder a left indicator bar', () => {
    // 与文件面板「当前工作区」、插件面板「选中分类」同一套视觉：
    // 3px 竖线 + 灰底，三者语义一致（当前所在的顶层分组）。
    const bar = exactRuleBody(browserEntryCss, '.adl-browser-entry__header.is-selected::before');
    expect(bar).toContain('width: 3px');
    expect(bar).toContain('background: var(--text-primary)');
  });
});
