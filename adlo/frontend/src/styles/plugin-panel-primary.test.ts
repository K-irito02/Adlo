// @vitest-environment node
import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import { exactRuleBody, ruleBody } from './testing/cssRules';

const filesPanelCss = readFileSync(
  new URL('./regions/rightpanel/files-panel-core.css', import.meta.url),
  'utf8',
);

/**
 * 插件主内容区「档案式」布局的 CSS 契约。
 *
 * 回归背景（2026-12-07 用户反馈）：最初是「固定 320px 沙箱在上、宿主详情整屏在下」，
 * 插件自己的界面被压成一条缝；中途改成「宿主优先 + 折叠抽屉」，用户选定
 * 「档案式」后改为：整页一张纵向档案，档案页自身承载滚动。
 */
describe('plugin primary area keeps the plugin surface in front', () => {
  it('scrolls the archive as a single column', () => {
    const primary = ruleBody(filesPanelCss, '.adl-plugin-primary');
    expect(primary).toContain('flex-direction: column');
    // 主区本身不滚动：滚动交给档案页，避免多个滚动区互相抢高度。
    expect(primary).toContain('overflow: hidden');

    const archive = exactRuleBody(filesPanelCss, '.adl-plugin-archive');
    expect(archive).toContain('overflow-y: auto');
    expect(archive).toContain('flex-direction: column');
  });

  it('lets the plugin surface size itself from the panel instead of a fixed strip', () => {
    // 2026-12-08 用户反馈：固定高度（320px / 260px 最小高度）会形成内层滚动条，
    // 且沙箱文档的滚动条与宿主不同源、不跟主题。现在高度由面板经
    // `adl-panel-resize` 上报，承载区本身不兜底撑高，也不画边框。
    const surface = exactRuleBody(filesPanelCss, '.adl-plugin-archive__surface');
    expect(surface).toContain('display: flex');
    expect(surface).not.toContain('min-height');
    expect(surface).not.toContain('overflow: hidden');
  });

  it('draws the ok status as a round dot using the success token', () => {
    // 这里只锁视觉：状态点圆 + 成功色。「只在一处表达」由 DOM 用例
    // （PluginsPanel.test.tsx 的状态行断言）覆盖，CSS 文本断言不涉及。
    expect(exactRuleBody(filesPanelCss, '.adl-plugin-archive__status-dot')).toContain(
      'border-radius: 50%',
    );
    expect(
      exactRuleBody(
        filesPanelCss,
        '.adl-plugin-archive__status.is-ok .adl-plugin-archive__status-dot',
      ),
    ).toContain('background: var(--success)');
  });

  it('reuses the shared settings switch instead of native checkboxes', () => {
    // 档案页的布尔项统一用 `.adl-settings-toggle`（单一真源在 components/settings.css），
    // 行本身负责「左标签 / 右控件」的两端对齐。
    const row = exactRuleBody(filesPanelCss, '.adl-plugin-archive__row');
    expect(row).toContain('justify-content: space-between');
  });

  it('keeps section titles between body text and the archive heading', () => {
    // 区块标题比块内正文（12px）大、比档案大标题（20px）小。
    const title = exactRuleBody(filesPanelCss, '.adl-plugin-archive__section-title');
    expect(title).toContain('font-size: var(--text-sm)');
    const heading = exactRuleBody(filesPanelCss, '.adl-plugin-archive__name');
    expect(heading).toContain('font-size: var(--text-xl)');
  });

  it('shares one column grid across capability rows via subgrid', () => {
    // 基类是三列（能力 / 可用性 / 开关），UI 再由 `--caps` 覆盖成四列
    // （能力 / 作用说明 / 可用性 / 开关）。两种形态都靠 subgrid 共享列宽：
    // 每行独立 grid 会让列起点逐行漂移。
    const table = exactRuleBody(filesPanelCss, '.adl-plugin-archive__table');
    expect(table).toContain('display: grid');
    expect(table).toContain('grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr)');
    const tableRow = exactRuleBody(filesPanelCss, '.adl-plugin-archive__table-row');
    expect(tableRow).toContain('grid-template-columns: subgrid');
  });

  it('centres the availability label inside its column', () => {
    // 纵向对齐之后再水平居中：贴左会显得「挂在能力名右边」（用户反馈）。
    const status = exactRuleBody(filesPanelCss, '.adl-plugin-archive__table-cell--status');
    expect(status).toContain('justify-content: center');
  });

  it('right-aligns the summary values and keeps every row on one line', () => {
    // 摘要值靠右成一条边；中英文长文案都只占一行，超宽用省略号收尾而不是换行。
    const value = exactRuleBody(filesPanelCss, '.adl-plugin-archive__dl dd');
    expect(value).toContain('text-align: right');
    expect(value).toContain('white-space: nowrap');
    expect(value).toContain('text-overflow: ellipsis');
    // 多个 origin 也排成一行，不再纵向堆叠把表格撑高。
    const plainList = exactRuleBody(filesPanelCss, '.adl-plugin-archive__plain-list');
    expect(plainList).toContain('inline-flex');
    expect(plainList).toContain('white-space: nowrap');
  });

  it('shows the plugin ID as one-line mono text with a copy affordance', () => {
    // 搜索模式按 ID 匹配，界面上必须能看到它（用户反馈「哪有 ID」）。
    const idText = exactRuleBody(filesPanelCss, '.adl-plugin-archive__id-text');
    expect(idText).toContain('font-family: var(--font-mono)');
    expect(idText).toContain('text-overflow: ellipsis');
    expect(idText).toContain('white-space: nowrap');
    expect(exactRuleBody(filesPanelCss, '.adl-plugin-archive__id-copy')).not.toBeNull();
  });

  it('puts the facts left and the danger actions right on the same footer row', () => {
    const footer = exactRuleBody(filesPanelCss, '.adl-plugin-archive__footer');
    expect(footer).toContain('justify-content: space-between');
    // 不加分隔线：页脚与上方内容同属一张档案页。
    expect(footer).not.toContain('border-top');
    expect(exactRuleBody(filesPanelCss, '.adl-plugin-archive__footer-actions')).toContain(
      'margin-left: auto',
    );
  });

  it('drops the decorative boxes around the status line and the plugin surface', () => {
    // 状态行与插件界面区块都不描边框：区块标题已经标出范围。
    expect(exactRuleBody(filesPanelCss, '.adl-plugin-archive__statusline')).not.toContain(
      'border: 1px solid',
    );
    expect(exactRuleBody(filesPanelCss, '.adl-plugin-archive__surface')).not.toContain(
      'border: 1px solid',
    );
  });

  it('uses the shared button radius for the lifecycle segmented control', () => {
    // 「四角偏直角」= 与 `.adl-btn` 同一个 `--btn-radius`，不再用更大的圆角。
    const segmented = exactRuleBody(filesPanelCss, '.adl-plugin-archive__segmented');
    expect(segmented).toContain('border-radius: var(--btn-radius)');
    expect(segmented).not.toContain('border-radius: var(--radius-md)');
  });
});
