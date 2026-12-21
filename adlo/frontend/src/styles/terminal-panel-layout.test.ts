// @vitest-environment jsdom
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, it, expect } from 'vitest';
import { exactRuleBody, findRuleGroups, listRuleGroups } from './testing/cssRules';

// jsdom 环境下 `import.meta.url` 不是 file 协议（`readFileSync(new URL(...))` 会抛
// “URL must be of scheme file”），`?raw` 在 vitest 的 CSS 处理下拿不到内容，
// 故按 vitest 根目录（frontend/）解析：文件缺失会抛 ENOENT，不会静默空串。
const terminalCss = readFileSync(
  path.resolve(process.cwd(), 'src/styles/regions/rightpanel/terminal-panel.css'),
  'utf-8',
);

describe('.adl-tool-primary__scroll--terminal layout', () => {
  it('stacks the live terminal and the terminated error banner in a single column', () => {
    // The read-only history feature was removed, and with it the is-single/is-dual
    // modifiers that used to always carry flex-direction on this host. Both terminal
    // hosts (TerminalPanel.tsx, CenterTerminalView.tsx) render .adl-terminal-live and
    // .adl-terminal-error-note as direct children; without an explicit column
    // direction the flex row default squeezes the error banner into a vertical strip
    // beside the terminal instead of the full-width banner below it. Guard it here so
    // the placement regression cannot silently return.
    const groups = findRuleGroups(terminalCss, '.adl-tool-primary__scroll--terminal');
    expect(groups.length).toBeGreaterThan(0);
    expect(
      groups.some((body) => /display:\s*flex/.test(body) && /flex-direction:\s*column/.test(body)),
    ).toBe(true);
  });
});

describe('.adl-terminal-canvas canvas background layering', () => {
  /**
   * WebGL 渲染器除主画布外还会挂**叠加渲染层**画布（`BaseRenderLayer` 以
   * `xterm-<id>-layer` 命名并加 `z-index: 2`，如链接层 `.xterm-link-layer`）。
   * 这些层只绘制局部内容，其余像素是全透明的；一旦被“所有 canvas 统一上底色”
   * 刷成不透明，它们就变成盖在主画布（文字所在层）之上的整屏色板，
   * 终端缓冲区有内容却整屏空白（2026-12-01 引入 WebGL 后的空白根因）。
   *
   * 底色只允许出现在下面这一个选择器上：它靠 `:not(...)` 排除了叠加渲染层。
   */
  const MAIN_CANVAS_SELECTOR = ".adl-terminal-canvas .xterm canvas:not([class*='-layer'])";

  /**
   * xterm 6 实测的画布结构与类名，用于**真实选择器匹配**：
   * 主画布无类名，叠加渲染层画布类名为 `xterm-<id>-layer`（如 `xterm-link-layer`）。
   * 用 `Element.matches` 判定「某条规则会不会刷到这层画布」，比按选择器字符串猜可靠。
   */
  function buildScreen(): { main: Element; overlay: Element } {
    const host = document.createElement('div');
    host.className = 'adl-terminal-canvas';
    host.innerHTML =
      '<div class="xterm"><div class="xterm-screen">' +
      '<canvas data-role="main"></canvas>' +
      '<canvas data-role="overlay" class="xterm-link-layer"></canvas>' +
      '</div></div>';
    const main = host.querySelector('[data-role="main"]');
    const overlay = host.querySelector('[data-role="overlay"]');
    if (!main || !overlay) {
      throw new Error('test fixture: canvas elements missing');
    }
    return { main, overlay };
  }

  /** 规则体内**最后一条**底色声明是否不透明（同规则内后声明显式生效）。 */
  function paintsOpaqueBackground(body: string): boolean {
    const declarations = [...body.matchAll(/(?<![\w-])background(?:-color)?\s*:\s*([^;]+)/g)];
    const last = declarations.at(-1);
    if (last === undefined) {
      return false;
    }
    const value = last[1].trim().toLowerCase();
    if (/^(transparent|none)\b/.test(value)) {
      return false;
    }
    return !/^(?:rgba|hsla)\([^)]*,\s*0(?:\.0+)?\s*\)$/.test(value);
  }

  /**
   * 某份 CSS 里「会刷到叠加渲染层画布上的不透明底色规则」选择器列表。
   * 真实用例与自检用例共用这一条管道，避免两者逻辑分叉。
   */
  function overlayBackgroundViolations(css: string): string[] {
    const { overlay } = buildScreen();
    return (
      listRuleGroups(css)
        .filter(({ body }) => paintsOpaqueBackground(body))
        // 伪元素（`::before` / `::-webkit-scrollbar`）不作用于元素本体的底色。
        .filter(({ selector }) => !selector.includes('::'))
        // 整组选择器交给 `matches`（按逗号手工会在 `:is(a, b)` 的括号内切错）。
        .filter(({ selector }) => overlay.matches(selector))
        .map(({ selector }) => selector)
    );
  }

  it('paints the terminal background on the main renderer canvas only', () => {
    const { main, overlay } = buildScreen();
    const body = exactRuleBody(terminalCss, MAIN_CANVAS_SELECTOR);
    expect(body).not.toBeNull();
    expect(body).toMatch(/(?<![\w-])background\s*:\s*var\(--bg-terminal\)/);
    // 选择器语义：命中主画布、排除叠加渲染层。
    expect(main.matches(MAIN_CANVAS_SELECTOR)).toBe(true);
    expect(overlay.matches(MAIN_CANVAS_SELECTOR)).toBe(false);
  });

  it('flags the historical blanket rule (guard self-check)', () => {
    // 检测侧自检：若 `paintsOpaqueBackground`（含 `var()` 判定）或 `matches` 退化，
    // 下面的负向断言会静默通过；这里用本次 bug 的原始写法确认管道能报出它。
    expect(
      overlayBackgroundViolations(
        '.adl-terminal-canvas .xterm canvas { background: var(--bg-terminal); }',
      ),
    ).toEqual(['.adl-terminal-canvas .xterm canvas']);
  });

  it('leaves overlay render layers without an opaque background', () => {
    // 先证明枚举器确实读到了样式表（否则空列表断言会空转通过）。
    expect(
      listRuleGroups(terminalCss).some(({ selector }) => selector === MAIN_CANVAS_SELECTOR),
    ).toBe(true);
    expect(overlayBackgroundViolations(terminalCss)).toEqual([]);
  });
});

describe('.adl-terminal-view__scrollbar custom scrollbar', () => {
  it('keeps a 14px hit strip flush to the right edge with a thin 3px thumb that widens on hover/drag', () => {
    const track = exactRuleBody(terminalCss, '.adl-terminal-view__scrollbar');
    expect(track).not.toBeNull();
    expect(track).toMatch(/position:\s*absolute/);
    expect(track).toMatch(/right:\s*0/);
    expect(track).toMatch(/width:\s*14px/);
    expect(track).toMatch(/z-index:\s*2/);

    const thumb = exactRuleBody(terminalCss, '.adl-terminal-view__scrollbar-thumb');
    expect(thumb).not.toBeNull();
    expect(thumb).toMatch(/right:\s*2px/);
    expect(thumb).toMatch(/width:\s*3px/);
    expect(thumb).toMatch(/border-radius:\s*var\(--radius-full\)/);

    const hoverGroups = findRuleGroups(terminalCss, '.adl-terminal-view__scrollbar:hover');
    expect(
      hoverGroups.some(
        (body) =>
          /right:\s*0/.test(body) &&
          /width:\s*14px/.test(body) &&
          /border-radius:\s*var\(--radius-none\)/.test(body),
      ),
    ).toBe(true);
    const dragGroups = findRuleGroups(terminalCss, '.adl-terminal-view__scrollbar.is-dragging');
    expect(
      dragGroups.some(
        (body) =>
          /right:\s*0/.test(body) &&
          /width:\s*14px/.test(body) &&
          /border-radius:\s*var\(--radius-none\)/.test(body),
      ),
    ).toBe(true);
  });
});
