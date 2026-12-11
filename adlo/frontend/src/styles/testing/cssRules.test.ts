// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { allExactRuleBodies, exactRuleBody } from './cssRules';

/**
 * 同名规则可以出现在 `@media` 覆盖里；单条 `exactRuleBody` 只取文档顺序第一条，
 * 负向断言（“这条规则里没有 X”）必须用 `allExactRuleBodies` 遍历全部。
 * 2026-12-11 实测：按钮“无投影”断言读到了媒体查询里的覆盖规则，加回投影仍全绿。
 *
 * 这里的 `@media` 故意排在基线之前，复现真实层叠顺序（覆盖规则先出现）。
 */
const CSS = `
@media (hover: none) {
  .other {
    color: green;
  }

  .thing {
    pointer-events: auto;
  }
}

.thing {
  color: red;
}

.thing:hover {
  color: blue;
}
`;

describe('exactRuleBody', () => {
  it('returns the first same-name rule in document order (including @media overrides)', () => {
    // 陷阱：覆盖规则先出现时，单条 helper 读到的不是基线规则。
    expect(exactRuleBody(CSS, '.thing')).toContain('pointer-events: auto');
    expect(exactRuleBody(CSS, '.thing')).not.toContain('color: red');
  });

  it('still distinguishes pseudo variants', () => {
    expect(exactRuleBody(CSS, '.thing:hover')).toContain('color: blue');
  });
});

describe('allExactRuleBodies', () => {
  it('returns every same-name rule, including @media overrides', () => {
    const bodies = allExactRuleBodies(CSS, '.thing');
    expect(bodies).toHaveLength(2);
    expect(bodies.some((body) => body.includes('pointer-events: auto'))).toBe(true);
    expect(bodies.some((body) => body.includes('color: red'))).toBe(true);
  });

  it('makes a negative assertion cover the media override as well', () => {
    const bodies = allExactRuleBodies(CSS, '.thing');
    expect(bodies.every((body) => !body.includes('box-shadow'))).toBe(true);
  });
});
