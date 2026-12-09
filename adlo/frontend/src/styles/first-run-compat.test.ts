// @vitest-environment node
// 首启向导「兼容模式」提示的样式守卫：与设置面板「当前版本」徽章同款的淡蓝底 +
// 压暗蓝字，但用户要求四角完全直角。本用例分别锁住前景色、底色、直角与深色主题
// 覆盖四处契约。
import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import { ruleBody } from './testing/cssRules';

const css = readFileSync(
  new URL('../app/features/environment/firstRunProvisioning.css', import.meta.url),
  'utf-8',
);

describe('first-run compat hint', () => {
  it('uses the dimmed-blue foreground and accent-tinted background', () => {
    const body = ruleBody(css, '.adl-fr-optional__compat');
    expect(body).not.toBeNull();
    expect(body).toContain(
      '--adl-fr-compat-fg: color-mix(in srgb, var(--accent) 72%, var(--text-secondary))',
    );
    expect(body).toContain('background: color-mix(in srgb, var(--accent) 8%, transparent)');
    expect(body).toContain('color: var(--adl-fr-compat-fg)');
  });

  it('keeps the background square-cornered', () => {
    expect(ruleBody(css, '.adl-fr-optional__compat')).toContain('border-radius: 0');
  });

  it('darkens the foreground in dark theme', () => {
    const dark = ruleBody(css, "[data-theme='dark'] .adl-fr-optional__compat");
    expect(dark).toContain(
      '--adl-fr-compat-fg: color-mix(in srgb, var(--accent) 62%, var(--text-muted))',
    );
  });
});
