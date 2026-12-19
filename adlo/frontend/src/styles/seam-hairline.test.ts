// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, it, expect } from 'vitest';
import { findRuleGroups, ruleBody } from './testing/cssRules';

/**
 * 中区 ↔ 右侧面板「发丝线」接缝回归锁。
 *
 * 根因：面板浏览器原生 WebView2 的 bounds 与宿主容器矩形同源，导航器收起时
 * 其左缘落在面板内容左缘；中区浏览器 WebView2 右缘又贴到面板边界。两个 OS 级
 * 子窗口贴合后会覆盖接缝细线与 DOM 命中区。
 *
 * 契约（用户 2026-12-19 在 B 发丝线留白基础上修订，最终版）：
 * - 接缝本身就是一条 3px 分隔线，左右两侧不再有额外留白/内边距；3px 同时是
 *   高亮线宽度与拖拽命中带（避免 1px 太细难以触发拖拽）；
 * - 面板 `border-left: 3px solid var(--border-subtle)` 绘制静态发丝（整高），
 *   正常态颜色与其它边缘线一致（`--border-subtle`）；面板内容/原生 WebView
 *   从发丝右侧开始、中区内容在发丝左侧结束；
 * - 悬停/按下/拖拽高亮沿用同一根 3px 线（只换为 `--text-secondary`，不改宽高/位置）；
 * - 折叠时发丝隐藏（transparent）。
 */
const centerCss = readFileSync(new URL('./regions/center.css', import.meta.url), 'utf-8');
const coreCss = readFileSync(
  new URL('./regions/rightpanel/files-panel-core.css', import.meta.url),
  'utf-8',
);
const browserWebviewCss = readFileSync(
  new URL('./regions/rightpanel/browser-webview.css', import.meta.url),
  'utf-8',
);
const centerBrowserCss = readFileSync(
  new URL('../app/features/center/CenterBrowserView.css', import.meta.url),
  'utf-8',
);
const themesCss = readFileSync(new URL('./themes.css', import.meta.url), 'utf-8');

const normalize = (value: string | null) => (value ?? '').replace(/\s+/g, ' ').trim();

function declaredPx(body: string, property: string): number | null {
  const match = new RegExp(`(?:^|[;\\s])${property}\\s*:\\s*([0-9.]+)px\\s*(?:;|$)`).exec(body);
  return match ? Number(match[1]) : null;
}

describe('center/right-panel seam hairline', () => {
  it('uses one 3px line as the full-height seam separator (same width as the highlight/hit band)', () => {
    const panel = normalize(ruleBody(coreCss, '.adl-rightpanel'));
    expect(panel).toContain('border-left: 3px solid var(--border-subtle)');
    expect(panel).not.toContain('padding-left');
    expect(panel).not.toContain('--seam-gap-bg');
    expect(centerCss).not.toContain('--seam-gap');
    expect(themesCss).not.toContain('--seam-gap-bg');
    expect(centerBrowserCss).not.toContain('margin-right');
    const primaryBodies = findRuleGroups(browserWebviewCss, '.adl-tool-primary--browser').map(
      (block) => normalize(block),
    );
    for (const body of primaryBodies) {
      expect(body).not.toContain('margin-left');
    }
  });

  it('keeps the drag hit target on the exact 3px seam line (no side gutter)', () => {
    const handle = normalize(ruleBody(coreCss, '.adl-rightpanel__resize-handle'));
    expect(handle).toContain('left: -3px');
    expect(handle).toContain('width: 3px');

    const before = normalize(ruleBody(coreCss, '.adl-rightpanel__resize-handle::before'));
    expect(before).toContain('left: 0');
    expect(before).toContain('width: 3px');
    expect(declaredPx(before, 'width')).toBe(3);
  });

  it('highlights the same 3px line on hover/active/drag without changing its size', () => {
    const before = normalize(ruleBody(coreCss, '.adl-rightpanel__resize-handle::before'));
    expect(before).toContain('background: var(--text-secondary)');
    expect(before).toContain('opacity: 0');

    const hover = normalize(ruleBody(coreCss, '.adl-rightpanel__resize-handle:hover::before'));
    expect(hover).toContain('opacity: 1');
    expect(hover).not.toContain('width');
    expect(hover).not.toContain('left');

    const active = normalize(ruleBody(coreCss, '.adl-rightpanel__resize-handle:active::before'));
    expect(active).toContain('opacity: 1');
    expect(active).not.toContain('width');

    const drag = normalize(
      ruleBody(
        coreCss,
        '.adl-is-resizing .adl-shell__body.is-resizing .adl-rightpanel__resize-handle::before',
      ),
    );
    expect(drag).toContain('opacity: 1');
    expect(drag).not.toContain('width');

    // Right-panel-edge drag is the only resize that sets both body.adl-is-resizing
    // and .adl-shell__body.is-resizing; navigator/leftbar resizes must not light the seam.
    expect(
      findRuleGroups(coreCss, '.adl-is-resizing .adl-rightpanel__resize-handle::before'),
    ).toEqual([]);
  });

  it('hides the hairline when the right panel is collapsed', () => {
    const collapsed = normalize(ruleBody(coreCss, '.adl-rightpanel--collapsed'));
    expect(collapsed).toContain('border-left-color: transparent');
  });
});
