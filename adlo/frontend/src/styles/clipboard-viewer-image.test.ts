// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { exactRuleBody, ruleBody } from './testing/cssRules';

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
    const button = exactRuleBody(viewerCss, '.adl-clipboard-viewer__image-nav-btn');
    expect(button).not.toContain('box-shadow');
    const glyph = exactRuleBody(viewerCss, '.adl-clipboard-viewer__image-nav-glyph');
    expect(glyph).toContain('width: 24px');
    const hover = ruleBody(
      viewerCss,
      '.adl-clipboard-viewer__image-nav-btn:hover:not(:disabled) .adl-clipboard-viewer__image-nav-glyph',
    );
    expect(hover).toContain('background: var(--bg-hover)');
  });

  it('reveals the overlay arrows only while hovering the image content area', () => {
    const nav = exactRuleBody(viewerCss, '.adl-clipboard-viewer__image-nav');
    expect(nav).toContain('opacity: 0');
    expect(nav).toContain('pointer-events: none');
    const reveal = ruleBody(
      viewerCss,
      '.adl-clipboard-viewer__image-stage:hover .adl-clipboard-viewer__image-nav',
    );
    expect(reveal).toContain('opacity: 1');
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
