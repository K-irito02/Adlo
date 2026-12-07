// @vitest-environment node
import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import { exactRuleBody, ruleBody } from './testing/cssRules';

const filesPanelCss = readFileSync(
  new URL('./regions/rightpanel/files-panel-core.css', import.meta.url),
  'utf8',
);

/**
 * 插件主内容区「宿主优先」布局的 CSS 契约。
 *
 * 回归背景（2026-12-07 用户反馈）：此前沙箱 iframe 固定 320px 在上、宿主详情整屏在下，
 * 插件自己的界面被压成一条缝；同一运行状态在徽标、按钮高亮、「当前状态」文案、
 * 摘要里重复出现四次。
 */
describe('plugin primary area keeps the plugin surface in front', () => {
  it('layers the surface, the status bar and the drawer as one column', () => {
    const primary = ruleBody(filesPanelCss, '.adl-plugin-primary');
    expect(primary).toContain('flex-direction: column');
    // 主区自身不滚动：滚动交给插件界面与抽屉，避免两个滚动区互相抢高度。
    expect(primary).toContain('overflow: hidden');
  });

  it('lets the plugin surface take the remaining height instead of a fixed 320px strip', () => {
    const stage = ruleBody(filesPanelCss, '.adl-plugin-primary__stage');
    expect(stage).toContain('flex: 1 1 auto');
    // 仍保留下限，插件界面不至于被抽屉挤没。
    expect(stage).toContain('min-height: 120px');
  });

  it('keeps the status bar and the drawer from stealing the surface height', () => {
    expect(ruleBody(filesPanelCss, '.adl-plugin-bar')).toContain('flex: none');
    // 抽屉自身滚动并设上限，展开时不会把插件界面压没。
    const drawer = ruleBody(filesPanelCss, '.adl-plugin-drawer');
    expect(drawer).toContain('max-height: 46%');
    expect(ruleBody(filesPanelCss, '.adl-plugin-drawer__grid')).toContain('overflow-y: auto');
  });

  it('expresses the running state once, in the status bar', () => {
    // 状态点与文案同在状态条上；摘要里不再有「运行状态」这一项。
    expect(ruleBody(filesPanelCss, '.adl-plugin-bar__dot')).toContain('border-radius: 50%');
    expect(ruleBody(filesPanelCss, '.adl-plugin-bar__status.is-ok .adl-plugin-bar__dot')).toContain(
      'background: var(--success)',
    );
  });

  it('reuses the shared settings switch instead of native checkboxes', () => {
    // 抽屉里的布尔项统一用 `.adl-settings-toggle`（单一真源在 components/settings.css），
    // 行本身负责「左标签 / 右控件」的两端对齐。
    const row = exactRuleBody(filesPanelCss, '.adl-plugin-drawer__row');
    expect(row).toContain('justify-content: space-between');
  });
});
