import { describe, expect, it } from 'vitest';
import {
  ensureNonEmptyTabs,
  isCenterTab,
  isPanelTab,
  pickActiveId,
  shouldHostHideTab,
} from '../tabLocation';

describe('tabLocation', () => {
  it('缺省 location 视为面板', () => {
    expect(isPanelTab({})).toBe(true);
    expect(isCenterTab({})).toBe(false);
  });

  it('location 区分中心与面板', () => {
    expect(isCenterTab({ location: 'center' })).toBe(true);
    expect(isPanelTab({ location: 'center' })).toBe(false);
    expect(isPanelTab({ location: 'panel' })).toBe(true);
  });

  it('宿主只隐藏仍归自己管理的标签', () => {
    expect(shouldHostHideTab('panel', { location: 'center' })).toBe(false);
    expect(shouldHostHideTab('center', { location: 'center' })).toBe(true);
    expect(shouldHostHideTab('panel', { location: 'panel' })).toBe(true);
    expect(shouldHostHideTab('center', { location: 'panel' })).toBe(false);
  });

  it('标签已删除时仍要隐藏残留表面', () => {
    expect(shouldHostHideTab('panel', undefined)).toBe(true);
    expect(shouldHostHideTab('center', undefined)).toBe(true);
  });

  it('活动标签钳制：仍在候选内保留，否则取最后一个', () => {
    const tabs = [{ id: 'a' }, { id: 'b' }];
    expect(pickActiveId(tabs, 'a')).toBe('a');
    expect(pickActiveId(tabs, 'gone')).toBe('b');
    expect(pickActiveId([], 'gone')).toBe('');
  });

  it('空标签集合补一个兜底标签（中心 launcher 不变量）', () => {
    expect(ensureNonEmptyTabs<string>([], () => 'launcher')).toEqual(['launcher']);
    expect(ensureNonEmptyTabs(['a'], () => 'launcher')).toEqual(['a']);
  });
});
