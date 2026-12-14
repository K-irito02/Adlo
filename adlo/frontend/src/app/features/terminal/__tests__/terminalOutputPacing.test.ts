import { describe, expect, it } from 'vitest';
import {
  HIDDEN_BACKLOG_FALLBACK,
  isTerminalSessionVisible,
  PARSE_BUDGET_HIDDEN,
  PARSE_BUDGET_VISIBLE,
  parseBudgetFor,
} from '../terminalOutputPacing';
import {
  clearTerminalHostVisibility,
  getTerminalHostVisibility,
  setTerminalHostVisibility,
} from '../terminalHostVisibility';

describe('isTerminalSessionVisible', () => {
  it('宿主显式可见且窗口未最小化时可见', () => {
    expect(isTerminalSessionVisible(true)).toBe(true);
    expect(isTerminalSessionVisible(false)).toBe(false);
  });

  it('窗口最小化覆盖宿主可见性', () => {
    Object.defineProperty(document, 'hidden', { configurable: true, value: true });
    try {
      expect(isTerminalSessionVisible(true)).toBe(false);
    } finally {
      Object.defineProperty(document, 'hidden', { configurable: true, value: false });
    }
  });
});

describe('terminalHostVisibility', () => {
  it('渲染侧登记可见性，未登记默认可见', () => {
    expect(getTerminalHostVisibility('unknown')).toBe(true);
    setTerminalHostVisibility('s1', false);
    expect(getTerminalHostVisibility('s1')).toBe(false);
    clearTerminalHostVisibility('s1');
    expect(getTerminalHostVisibility('s1')).toBe(true);
  });
});

describe('parseBudgetFor', () => {
  it('可见会话按可见预算解析', () => {
    expect(parseBudgetFor(false, 10 * 1024 * 1024)).toBe(PARSE_BUDGET_VISIBLE);
  });

  it('不可见会话按隐藏预算解析', () => {
    expect(parseBudgetFor(true, 0)).toBe(PARSE_BUDGET_HIDDEN);
  });

  it('不可见会话积压到上限后回落到可见预算', () => {
    expect(parseBudgetFor(true, HIDDEN_BACKLOG_FALLBACK - 1)).toBe(PARSE_BUDGET_HIDDEN);
    expect(parseBudgetFor(true, HIDDEN_BACKLOG_FALLBACK)).toBe(PARSE_BUDGET_VISIBLE);
  });
});
