import { describe, expect, it } from 'vitest';
import {
  HIDDEN_BACKLOG_FALLBACK,
  isTerminalHostVisible,
  PARSE_BUDGET_HIDDEN,
  PARSE_BUDGET_VISIBLE,
  parseBudgetFor,
} from '../terminalOutputPacing';

function mountHost(): { host: HTMLDivElement; cleanup: () => void } {
  const host = document.createElement('div');
  document.body.appendChild(host);
  return { host, cleanup: () => host.remove() };
}

describe('isTerminalHostVisible', () => {
  it('普通挂载的宿主算可见', () => {
    const { host, cleanup } = mountHost();
    expect(isTerminalHostVisible(host)).toBe(true);
    cleanup();
  });

  it('已从文档卸载的宿主算不可见', () => {
    const host = document.createElement('div');
    expect(isTerminalHostVisible(host)).toBe(false);
  });

  it('工具页切换用的 hidden 祖先算不可见', () => {
    const { host, cleanup } = mountHost();
    const wrapper = document.createElement('div');
    wrapper.hidden = true;
    document.body.appendChild(wrapper);
    wrapper.appendChild(host);
    expect(isTerminalHostVisible(host)).toBe(false);
    wrapper.remove();
    cleanup();
  });

  it('右面板折叠的 aria-hidden 祖先算不可见（此前漏判的洞）', () => {
    const { host, cleanup } = mountHost();
    const aside = document.createElement('aside');
    aside.setAttribute('aria-hidden', 'true');
    document.body.appendChild(aside);
    aside.appendChild(host);
    expect(isTerminalHostVisible(host)).toBe(false);
    aside.remove();
    cleanup();
  });

  it('显式 data-terminal-hidden 祖先算不可见', () => {
    const { host, cleanup } = mountHost();
    const wrapper = document.createElement('div');
    wrapper.setAttribute('data-terminal-hidden', 'true');
    document.body.appendChild(wrapper);
    wrapper.appendChild(host);
    expect(isTerminalHostVisible(host)).toBe(false);
    wrapper.remove();
    cleanup();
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
