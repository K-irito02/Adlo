// @vitest-environment node
import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import { exactRuleBody, ruleBody } from './testing/cssRules';

const filesPanelCss = readFileSync(
  new URL('./regions/rightpanel/files-panel-core.css', import.meta.url),
  'utf8',
);

/**
 * 插件面板的树/列表必须由「文件树 + 书签列表」的通用原语驱动，
 * 而不是自建第二套行样式。
 *
 * 这些断言是「删掉就出错」的约束：一旦插件面板重新引入自己的行高 / 吸顶头,
 * 三个面板的观感就会再次分叉。
 */
describe('plugin panel reuses the shared tree primitives', () => {
  it('no longer declares its own sticky category head', () => {
    // 顶层分类改由 SectionHeader 渲染；自建吸顶头一旦回潮，观感就会与文件面板分叉。
    expect(ruleBody(filesPanelCss, '.adl-plugin-tree__head')).toBeNull();
    expect(ruleBody(filesPanelCss, '.adl-plugin-tree__chevron')).toBeNull();
  });

  it('no longer declares its own plugin row / list row', () => {
    expect(ruleBody(filesPanelCss, '.adl-plugin-tree__plugin')).toBeNull();
    expect(ruleBody(filesPanelCss, '.adl-plugin-list__row')).toBeNull();
    expect(ruleBody(filesPanelCss, '.adl-plugin-list__main')).toBeNull();
  });

  it('keeps only the plugin-specific row extras', () => {
    // 这些是插件面板独有的行内元素（文件树/书签列表没有对应概念）。
    expect(ruleBody(filesPanelCss, '.adl-plugin-tree__logo')).not.toBeNull();
    expect(ruleBody(filesPanelCss, '.adl-plugin-tree__status')).not.toBeNull();
    expect(ruleBody(filesPanelCss, '.adl-plugin-list__status.is-ok')).toContain(
      'background: var(--success)',
    );
  });

  it('matches the bookmark flat list row metrics', () => {
    // 行高 / 内距必须与书签列表一致，否则「插件列表 ≡ 书签列表」不成立。
    // 用精确断言锁全值：子串匹配 `padding: 0 var(--space-3)` 对旧错误值
    // `0 var(--space-3) 0 var(--space-1)` 同样成立（此前就把脏值放过去了）。
    const row = exactRuleBody(filesPanelCss, '.adl-plugin-flat .adl-plugin-flat__row');
    expect(row).toContain('min-height: 28px');
    expect(row).toContain('padding: 0 var(--space-3) 0 var(--space-0-5)');
  });

  it('hides the hover actions until the row is hovered or focused', () => {
    expect(ruleBody(filesPanelCss, '.adl-plugin-list__hover')).toContain('opacity: 0');
    expect(
      ruleBody(filesPanelCss, '.adl-plugin-flat__row:hover .adl-plugin-list__hover'),
    ).toContain('opacity: 1');
  });

  it('gives the plugin search result list a sized scroll container', () => {
    // 结果列表与目录树共用 CustomScrollArea：容器只负责撑满剩余高度，
    // 真正的滚动层是内层 `.adl-multitree-scroll`（不再由 `.adl-plugin-flat` 自己滚）。
    const container = ruleBody(filesPanelCss, '.adl-plugin-search .adl-multitree');
    expect(container).toContain('flex: 1');
    expect(container).toContain('min-height: 0');
    expect(ruleBody(filesPanelCss, '.adl-plugin-flat')).not.toContain('overflow-y: auto');
  });
});
