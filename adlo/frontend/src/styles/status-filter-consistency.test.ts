// @vitest-environment node
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, it, expect } from 'vitest';
import { exactRuleBody, findRuleGroups, listRuleGroups } from './testing/cssRules';

const rightPanelDir = fileURLToPath(new URL('./regions/rightpanel/', import.meta.url));

/** 全部 rightpanel 样式表的绝对路径（下沉后的无作用域规则可能与任意一份互相覆盖）。 */
const allRightPanelSheets = readdirSync(rightPanelDir)
  .filter((name) => name.endsWith('.css'))
  .map((name) => path.join(rightPanelDir, name))
  .sort();

/** 按绝对路径读样式表（与上面的 `readFileSync(new URL(...))` 等价，供全量扫描用）。 */
const readSheet = (file: string) => readFileSync(file, 'utf8');

const filesNavigatorCss = readFileSync(
  new URL('./regions/rightpanel/files-navigator.css', import.meta.url),
  'utf8',
);
const filesPanelCoreCss = readFileSync(
  new URL('./regions/rightpanel/files-panel-core.css', import.meta.url),
  'utf8',
);
const browserWebviewCss = readFileSync(
  new URL('./regions/rightpanel/browser-webview.css', import.meta.url),
  'utf8',
);
const changesPanelCss = readFileSync(
  new URL('./regions/rightpanel/changes-panel.css', import.meta.url),
  'utf8',
);

/**
 * 右侧面板「状态筛选按钮」三面板一致性契约（插件 / 浏览器 / 变更）。
 *
 * 背景（2026-12-04）：三处各自复刻过一遍按钮本体，尺寸与配色逐渐漂移——
 * 插件面板高度被单独调到 48px、浏览器面板悬停改了底色、变更面板悬停改了边框色，
 * 用户要求「三个面板这个区域保持一致」。
 *
 * 契约：按钮本体只有一份定义（共享基类），面板级作用域只允许调栅格与标签排版，
 * 不得再各自声明 min-height / background / hover 底色。
 */
describe('right-panel status filter buttons: single source of truth', () => {
  it('defines the button body once, in the shared base class', () => {
    const base = exactRuleBody(filesNavigatorCss, '.adl-tool-navigator__summary-stat');
    expect(base).not.toBeNull();
    // 尺寸：三面板统一 40px。
    expect(base).toContain('min-height: 40px');
    // 平底、无边框（曾在变更/浏览器面板用 border 与 border-color 过渡）。
    expect(base).toContain('background: var(--bg-elevated)');
    expect(base).toContain('border: none');
    expect(base).not.toContain('border-color');
    // 撑满所在栅格列，保证三档等宽。
    expect(base).toContain('width: 100%');
  });

  it('makes hover change only the background, never a border', () => {
    const hover = exactRuleBody(filesNavigatorCss, '.adl-tool-navigator__summary-stat:hover');
    expect(hover).toContain('background: var(--bg-hover)');
    expect(hover).not.toContain('border');
  });

  it('marks the active state by bolding the label instead of drawing a box', () => {
    // 激活态与「激活+悬停」写在同一个分组选择器里；组起点会并入前一条选择器，
    // 故这里按「存在包含该声明的分组规则」判定，而不是逐字比对选择器。
    const activeRule = findRuleGroups(
      filesNavigatorCss,
      '.adl-tool-navigator__summary-stat.is-active',
    ).find((block) => block.includes('background: transparent'));
    expect(activeRule, 'active state must drop the background').toBeDefined();

    const activeLabel = exactRuleBody(
      filesNavigatorCss,
      '.adl-tool-navigator__summary-stat.is-active .adl-tool-navigator__summary-label',
    );
    expect(activeLabel).toContain('font-weight: var(--font-semibold)');
    expect(activeLabel).toContain('color: var(--text-primary)');
  });

  it('no panel re-declares the button body inside its own scope', () => {
    // 面板作用域只允许调栅格（summary-stats）与标签（summary-label）。
    // 回归：曾用 `exactRuleBody` 逐字匹配裸基类选择器，`:hover` / `:focus-visible` /
    // `.is-active` 等变体全部漏网——而本轮修掉的浏览器面板漂移恰恰是 hover 底色。
    // 改为枚举面板作用域内所有含 `summary-stat` 的规则，逐条断言不是「本体声明」。
    const BODY_PROPERTIES =
      /(?:^|[;{])\s*(min-height|height|background|background-color|box-shadow|border|border-color|padding)\s*:/;
    for (const [panel, css] of [
      ['plugin', filesPanelCoreCss],
      ['browser', browserWebviewCss],
      ['changes', changesPanelCss],
    ] as const) {
      const offending = listRuleGroups(css).filter((rule) => {
        // 只看面板作用域内的 summary-stat 规则（共享基类在 files-navigator.css，不在此列）。
        if (!rule.selector.includes('summary-stat')) {
          return false;
        }
        // 标签排版（颜色/字号/字重）不是「本体」。
        return BODY_PROPERTIES.test(rule.body.replace(/\/\*[\s\S]*?\*\//g, ''));
      });
      expect(
        offending.map((rule) => `${panel}: ${rule.selector}`),
        `${panel} panel must not redeclare the filter button body`,
      ).toEqual([]);
    }
  });

  it('keeps the 3-column equal-width grid in every panel', () => {
    const pluginGrid = exactRuleBody(
      filesPanelCoreCss,
      '.adl-plugin-search .adl-tool-navigator__summary-stats',
    );
    expect(pluginGrid).toContain('grid-template-columns: repeat(3, minmax(0, 1fr))');
    expect(pluginGrid).toContain('width: 100%');

    const browserGrid = exactRuleBody(
      browserWebviewCss,
      '.adl-tool-panel--browser .adl-tool-navigator__summary-stats',
    );
    expect(browserGrid).toContain('grid-template-columns: repeat(3, 1fr)');
    expect(browserGrid).toContain('width: 100%');

    // 变更面板直接用共享基类栅格（无面板级覆盖）。
    const baseGrid = exactRuleBody(filesNavigatorCss, '.adl-tool-navigator__summary-stats');
    expect(baseGrid).toContain('grid-template-columns: repeat(3, minmax(0, 1fr))');
  });

  it('defines the navigator search area and search box only in the shared stylesheet', () => {
    // 2026-12-05 R2：浏览器与插件面板曾各自逐字复刻同一组声明（搜索容器 5 条、
    // 搜索框 7 条、focus 环），已下沉到 files-navigator.css。这里锁住「只有一份」。
    //
    // 必须扫**全部** rightpanel 样式表，而不是只扫那两个面板的文件：下沉成无作用域
    // 选择器后，其它样式表里的同名规则会按 import 顺序覆盖共享声明。
    // 本契约即由 terminal-panel.css 的一处孤儿 `padding-top: 0` 实测触发而写
    // （它把插件/浏览器搜索区的上内边距从 8px 压成 0，下沉前被面板侧 0-2-0 压制）。
    //
    // 注：`summary-label` 只对比「裸选择器」——面板可以合法保留激活态排版
    // （`.is-active .summary-label` 加粗着色），那不是重复定义。
    const allRightPanelCss = allRightPanelSheets.map((file) => ({ file, css: readSheet(file) }));
    // 面板/其它样式表可以补**布局修饰**（如 search-panel.css 只给
    // `.adl-tool-search--navigator` 设 width/min-width，是合法的分层）；
    // 禁止的是重复声明共享规则已经定义的那批属性（外观本体）。
    const OWNED_PROPERTIES =
      /(?:^|[;{])\s*(height|padding|padding-top|padding-bottom|padding-left|padding-right|border|border-top|border-bottom|border-radius|background|background-color|box-shadow|outline|gap|display|flex-direction)\s*:/;
    for (const [selector, allowPanelSuffix] of [
      ['.adl-tool-navigator__context--search', false],
      ['.adl-tool-search--navigator', false],
      ['.adl-tool-navigator__summary-label', true],
    ] as const) {
      expect(
        exactRuleBody(filesNavigatorCss, selector),
        `${selector} must live in shared CSS`,
      ).not.toBeNull();
      for (const { file, css } of allRightPanelCss) {
        if (file.endsWith('files-navigator.css')) {
          continue;
        }
        const redeclared = listRuleGroups(css).some((rule) => {
          if (!rule.selector.endsWith(selector)) {
            return false;
          }
          // `summary-label` 允许面板保留激活态排版（`.is-active …-label`）——
          // 那不是重复定义本体，只是给「选中态」补色/加粗。
          if (
            allowPanelSuffix &&
            /\.is-active\s+$/.test(rule.selector.slice(0, -selector.length))
          ) {
            return false;
          }
          // 只报「重复声明了共享规则已定义的外观属性」。
          return OWNED_PROPERTIES.test(rule.body.replace(/\/\*[\s\S]*?\*\//g, ''));
        });
        expect(redeclared, `${path.basename(file)} must not redeclare ${selector} appearance`).toBe(
          false,
        );
      }
    }
  });

  it('keeps the changes status-filter area free of a search box', () => {
    // 回归：曾只断言 browser-webview.css（浏览器面板样式表）里不存在该选择器，
    // 而变更面板的样式在 changes-panel.css、结构在 ChangesNavigatorToolbar.tsx ——
    // 往变更筛选区加搜索框根本不会触碰前者，该断言恒真。
    // 注意：`.adl-changes-branch-search` 是变更面板既有的「分支搜索框」，与筛选区无关，
    // 因此断言收窄到状态筛选区作用域（`.adl-tool-navigator__summary`）内。
    const summaryScopedSearchRules = listRuleGroups(changesPanelCss)
      .filter((rule) => rule.selector.includes('adl-tool-navigator__summary'))
      .filter((rule) => rule.selector.includes('adl-tool-search'));
    expect(
      summaryScopedSearchRules.map((rule) => rule.selector),
      'changes status-filter area must not gain a search box',
    ).toEqual([]);

    // 工具栏是否渲染搜索框由真正的 DOM 用例锁定：
    // `panels/__tests__/ChangesNavigatorToolbar.searchBox.test.tsx`（渲染后断言无
    // searchbox / 无 input）。这里只补一条 CSS 侧的最小守卫，防止在筛选区作用域
    // 内新增搜索框样式（`.adl-changes-branch-search` 是既有的分支搜索，不算违规）。
    // 备注：字符串扫描挡不住共享组件（如封装好的 SearchInput 不含该类名），
    // 因此不作为这条约束的主要证据。

    // 筛选区本身仍保留渐变底与底部分隔线（与插件/浏览器面板同一观感）。
    const changesFilterArea = exactRuleBody(filesNavigatorCss, '.adl-tool-navigator__summary');
    expect(changesFilterArea).toContain('border-bottom: 1px solid var(--border-subtle)');
    expect(changesFilterArea).toContain('background: linear-gradient');
  });
});
