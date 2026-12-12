// @vitest-environment jsdom
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findRuleGroups, ruleBody } from './testing/cssRules';

const terminalCss = readFileSync(
  path.resolve(process.cwd(), 'src/styles/regions/rightpanel/terminal-panel.css'),
  'utf-8',
);

describe('.adl-terminal-region-actions visibility', () => {
  /**
   * 回归（用户 2026-12-12）：动作按钮曾在鼠标点击后常驻——按钮获得焦点后
   * `:focus-within` 一直成立，鼠标移开也不隐藏，直到点击别处才消失。
   * 现在只用 `:hover`（指针悬停）+ `:has(:focus-visible)`（键盘 Tab 聚焦）显露；
   * 鼠标点击通常不触发 `:focus-visible`，移开鼠标即恢复自动隐藏。
   */
  it('reveals on hover or keyboard focus-visible, never on mouse :focus-within', () => {
    // 基规则必须默认隐藏：删掉 `opacity: 0` 会让动作按钮常驻。
    const base = ruleBody(terminalCss, '.adl-terminal-region-actions');
    expect(base, '动作区基规则缺失').not.toBeNull();
    expect(base).toContain('opacity: 0');

    const block = findRuleGroups(terminalCss, '.adl-terminal-region-actions:hover')[0];
    expect(block, 'hover 显露规则缺失').toBeDefined();
    const declarations = block.replace(/\/\*[\s\S]*?\*\//g, '');
    expect(declarations).toContain('.adl-terminal-region-actions:has(:focus-visible)');
    expect(declarations).toContain('opacity: 1');
    expect(declarations).not.toContain(':focus-within');
    expect(terminalCss).not.toContain('.adl-terminal-region-actions:focus-within');
  });
});
