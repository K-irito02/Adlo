// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { exactRuleBody, listRuleGroups, ruleBody } from './testing/cssRules';

/**
 * 图片放大清晰度的守卫：
 *
 * 图片面按「实际像素 × 缩放」排版，靠布局尺寸让浏览器按目标尺寸重采样。
 * 若把 `will-change: transform` 常驻在 stage 上，Chromium 会按当前布局尺寸栅格化
 * 图层，缩放时只能拉伸那张低分辨率位图（GPU 合成路径实测锐度约掉 1/3）。
 * 这里锁住「只在拖拽期间提升合成层」的写法，防止有人为了平移性能把它挪回常驻。
 *
 * 真实锐度由 P3 的桌面截图验证，本用例只防回归。
 */
const viewerCss = readFileSync(
  new URL('./regions/leftbar-clipboard.css', import.meta.url),
  'utf-8',
);
const rightPanelCss = readFileSync(
  new URL('./regions/rightpanel/markdown-preview.css', import.meta.url),
  'utf-8',
);

describe('clipboard viewer image sharpness rules', () => {
  it('never holds will-change on the image stage at rest', () => {
    const body = exactRuleBody(viewerCss, '.adl-clipboard-viewer__image-stage-inner');
    expect(body).not.toBeNull();
    expect(body).not.toContain('will-change');
  });

  it('promotes the stage only while dragging (translation does not need a re-raster)', () => {
    const body = exactRuleBody(
      viewerCss,
      '.adl-clipboard-viewer__image-stage.is-dragging .adl-clipboard-viewer__image-stage-inner',
    );
    expect(body).toContain('will-change: transform');
  });

  it('keeps the compact dialog size for every kind (images open at their own pixels)', () => {
    expect(viewerCss).not.toContain('.adl-clipboard-viewer__panel--image');
    const panel = exactRuleBody(viewerCss, '.adl-clipboard-viewer__panel');
    expect(panel).toContain('width: min(90vw, 720px)');
    expect(panel).toContain('height: min(80vh, 620px)');
  });

  it('keeps the overlay buttons flat and moves the hover fill to the inner glyph', () => {
    // 同名选择器不止一条（媒体查询覆盖 + 基线规则），逐条断言，避免取到覆盖规则让负向断言空转。
    const buttonRules = listRuleGroups(viewerCss).filter(
      (rule) => rule.selector === '.adl-clipboard-viewer__image-nav-btn',
    );
    expect(buttonRules.length).toBeGreaterThan(1);
    for (const rule of buttonRules) {
      expect(rule.body).not.toContain('box-shadow');
    }
    const base = buttonRules.find((rule) => rule.body.includes('width: 32px'));
    expect(base).toBeDefined();
    expect(base?.body).toContain('height: 32px');

    const glyph = exactRuleBody(viewerCss, '.adl-clipboard-viewer__image-nav-glyph');
    expect(glyph).toContain('width: 24px');
    const hover = ruleBody(
      viewerCss,
      '.adl-clipboard-viewer__image-nav-btn:hover:not(:disabled) .adl-clipboard-viewer__image-nav-glyph',
    );
    expect(hover).toContain('background: var(--bg-hover)');
  });

  it('keeps disabled overlay buttons from intercepting the pointer', () => {
    // 启用规则必须排除 :disabled，否则 (0,3,0) 会盖掉 (:disabled) 的 (0,2,0)，
    // 端点按钮虽然灰显却仍挡住图片面的滚轮/拖拽。
    const enableRules = listRuleGroups(viewerCss).filter((rule) =>
      rule.selector.includes(
        '.adl-clipboard-viewer__image-stage:hover .adl-clipboard-viewer__image-nav-btn',
      ),
    );
    expect(enableRules.length).toBeGreaterThan(0);
    for (const rule of enableRules) {
      expect(rule.selector).toContain(':not(:disabled)');
    }
    const disabled = exactRuleBody(viewerCss, '.adl-clipboard-viewer__image-nav-btn:disabled');
    expect(disabled).toContain('pointer-events: none');
  });

  it('keeps the touch fallback after the button baseline so it can win the cascade', () => {
    // 同特异度靠源顺序取胜：触屏常驻规则若排在基线 `pointer-events: none` 之前，
    // 按钮在触屏上可见却点不动。这里直接锁住相对顺序。
    const media = viewerCss.indexOf('@media (hover: none), (pointer: coarse)');
    const baseline = viewerCss.indexOf('.adl-clipboard-viewer__image-nav-btn:disabled');
    expect(media).toBeGreaterThan(baseline);
    expect(viewerCss.slice(media)).toContain('pointer-events: auto');
  });

  it('reveals the overlay arrows while hovering the image content area', () => {
    const nav = exactRuleBody(viewerCss, '.adl-clipboard-viewer__image-nav');
    expect(nav).toContain('opacity: 0');
    expect(nav).toContain('pointer-events: none');
    const reveal = ruleBody(
      viewerCss,
      '.adl-clipboard-viewer__image-stage:hover .adl-clipboard-viewer__image-nav',
    );
    expect(reveal).toContain('opacity: 1');
    // 容器隐藏期间不接指针，按钮的恢复规则必须一起存在，否则「看得见但点不动」。
    const enableRules = listRuleGroups(viewerCss).filter(
      (rule) =>
        rule.selector.includes(
          '.adl-clipboard-viewer__image-stage:hover .adl-clipboard-viewer__image-nav-btn',
        ) ||
        rule.selector.includes(
          '.adl-clipboard-viewer__image-nav:focus-within .adl-clipboard-viewer__image-nav-btn',
        ),
    );
    expect(enableRules.length).toBeGreaterThan(0);
    for (const rule of enableRules) {
      expect(rule.body).toContain('pointer-events: auto');
    }
  });
});

describe('centre media preview image sharpness rules', () => {
  it('never holds will-change on the media stage at rest', () => {
    const body = exactRuleBody(rightPanelCss, '.adl-media-zoom__stage');
    expect(body).not.toBeNull();
    expect(body).not.toContain('will-change');
  });

  it('promotes the media stage only while dragging', () => {
    const body = exactRuleBody(rightPanelCss, '.adl-media-zoom.is-dragging .adl-media-zoom__stage');
    expect(body).toContain('will-change: transform');
  });
});
