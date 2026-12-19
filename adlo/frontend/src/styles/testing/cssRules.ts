/**
 * CSS 守卫测试共用的规则提取器 —— **单一真源**，测试文件禁止再复制本实现
 * （曾有两份逐字副本，口径单边演化会让「同口径」前提静默失效）。
 *
 * 注释感知：跳过出现在 CSS 注释里的选择器字样；规则体由调用方按需剥注释
 * （见 `settings-overlay-stacking.test.ts` 的 `ruleBodies`）。
 */
export function findRuleGroups(css: string, selector: string): string[] {
  const blocks: string[] = [];
  let from = 0;
  while (from < css.length) {
    const open = css.indexOf(selector, from);
    if (open === -1) {
      break;
    }
    from = open + selector.length;
    const lastCommentEnd = css.lastIndexOf('*/', open);
    const lastCommentStart = css.lastIndexOf('/*', open);
    if (lastCommentStart > lastCommentEnd) {
      continue;
    }
    const prev = open === 0 ? '' : css[open - 1];
    if (prev && !/[\s,{>+~]/.test(prev)) {
      continue;
    }
    const groupStart = Math.max(css.lastIndexOf('}', open), css.lastIndexOf(';', open)) + 1;
    const bodyStart = css.indexOf('{', open);
    if (bodyStart === -1) {
      break;
    }
    let depth = 1;
    let i = bodyStart + 1;
    while (i < css.length && depth > 0) {
      if (css[i] === '{') {
        depth += 1;
      } else if (css[i] === '}') {
        depth -= 1;
      }
      i += 1;
    }
    blocks.push(css.slice(groupStart, i));
  }
  return blocks;
}

/**
 * 只取第一处命中规则的**规则体**（不含选择器与花括号）；不存在返回 null。
 *
 * 与 [`findRuleGroups`] 同源（同一套注释/边界判定），供只关心声明的用例使用。
 */
export function ruleBody(css: string, selector: string): string | null {
  const block = findRuleGroups(css, selector)[0];
  if (!block) {
    return null;
  }
  const open = block.indexOf('{');
  const close = block.lastIndexOf('}');
  return open === -1 || close === -1 ? null : block.slice(open + 1, close);
}

/**
 * 枚举样式表里的全部规则（选择器 + 规则体），供**全表**断言使用（负向断言需要，
 * 按选择器前缀取规则的 `findRuleGroups` 只能证明某一处写法）。
 *
 * 口径：先剥注释再按 `选择器{规则体}` 切分；at-rule 自身的块内部还有花括号，
 * 不会被本切片返回，其内部规则照常返回。选择器边界与 `findRuleGroups` 一致：
 * 取同一段里最后一个 `;` 之后的部分（`@import …;` / `@charset …;` 因此不会并入
 * 下一条选择器）。选择器内连续空白折叠为单个空格，便于与固定写法逐字比较。
 */
export function listRuleGroups(css: string): { selector: string; body: string }[] {
  const stripped = css.replace(/\/\*[\s\S]*?\*\//g, '');
  const rules: { selector: string; body: string }[] = [];
  const rulePattern = /([^{}]+)\{([^{}]*)\}/g;
  let match = rulePattern.exec(stripped);
  while (match !== null) {
    const head = match[1];
    const selector = head
      .slice(head.lastIndexOf(';') + 1)
      .replace(/\s+/g, ' ')
      .trim();
    if (selector !== '') {
      rules.push({ selector, body: match[2] });
    }
    match = rulePattern.exec(stripped);
  }
  return rules;
}

/**
 * 选择器与传入值**完全一致**的规则体（排除 `:hover:not(:disabled)` 等复合变体）。
 * 与 `ruleBody` 同源（同一套注释/边界判定），供需要区分前缀选择器的负向断言使用。
 *
 * **注意：只返回按文档顺序的第一条。** CSS 允许在 `@media` 里覆盖同名选择器；
 * 若同名规则有多条（例如基线 + 媒体查询），负向断言（“这条规则里没有 X”）
 * 必须用 [`allExactRuleBodies`] 遍历全部，否则可能读到覆盖规则而空转
 * （2026-12-11 实测：按钮“无投影”断言读到了 `@media (hover: none)` 的覆盖规则）。
 */
export function exactRuleBody(css: string, selector: string): string | null {
  return allExactRuleBodies(css, selector)[0] ?? null;
}

/** 选择器文本相同的**全部**规则体（按文档顺序）。 */
export function allExactRuleBodies(css: string, selector: string): string[] {
  return findRuleGroups(css, selector)
    .filter((candidate) => {
      // 组起点可能带上前一条规则后的注释（如 `/* 摘要卡片 */\n.selector`）；
      // 剥离注释后再比较，使带前置注释的选择器也能命中。
      const text = candidate
        .slice(0, candidate.indexOf('{'))
        .replace(/\/\*[\s\S]*?\*\//g, '')
        .trim();
      return text === selector;
    })
    .map((block) => {
      const open = block.indexOf('{');
      const close = block.lastIndexOf('}');
      return open === -1 || close === -1
        ? ''
        : block.slice(open + 1, close).replace(/\/\*[\s\S]*?\*\//g, '');
    });
}

/** 类名 token 的边界匹配：覆盖裸类、复合类、后代、伪类/伪元素、:is() 与选择器组。 */
function selectorReferencesClass(selector: string, className: string): boolean {
  const escaped = className.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const classToken = new RegExp(`\\.${escaped}(?![A-Za-z0-9_-])`);
  // 等价写法：[class~="name"] / [class="name"]。
  const classAttribute = new RegExp(`\\[\\s*class\\s*~?=\\s*(["'])${escaped}\\1\\s*\\]`);
  return classToken.test(selector) || classAttribute.test(selector);
}

/** 返回引用指定类名 token 的全部规则（复用 listRuleGroups 单一真源）。 */
export function listRulesUsingClass(
  css: string,
  className: string,
): { selector: string; body: string }[] {
  return listRuleGroups(css).filter((rule) => selectorReferencesClass(rule.selector, className));
}
