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

  it('gives the plugin surface a real minimum height instead of a fixed 320px strip', () => {
    const surface = exactRuleBody(filesPanelCss, '.adl-plugin-archive__surface');
    expect(surface).toContain('min-height: 260px');
    expect(surface).toContain('display: flex');
  });

  it('expresses the running state once, in the status line', () => {
    // 状态点与文案同在状态行；摘要里不再有「运行状态」这一项。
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
});
