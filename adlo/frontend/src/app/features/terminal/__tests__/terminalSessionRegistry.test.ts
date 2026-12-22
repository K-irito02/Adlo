import { describe, expect, it } from 'vitest';
import { TerminalSessionRegistry } from '../terminalSessionRegistry';

describe('TerminalSessionRegistry', () => {
  it('新建后同时算「本次创建」与「存活」', () => {
    const registry = new TerminalSessionRegistry();
    registry.markCreated('s1');
    expect(registry.isCreated('s1')).toBe(true);
    expect(registry.isLive('s1')).toBe(true);
  });

  it('自然退出 / kill：存活作废但保留「本次运行创建过」', () => {
    const registry = new TerminalSessionRegistry();
    registry.markCreated('s1');
    registry.markDead('s1');

    expect(registry.isLive('s1')).toBe(false);
    expect(registry.isCreated('s1')).toBe(true);
  });

  it('关闭 / 替换：连「本次创建」一起清掉', () => {
    const registry = new TerminalSessionRegistry();
    registry.markCreated('s1');
    registry.retire('s1');

    expect(registry.isCreated('s1')).toBe(false);
    expect(registry.isLive('s1')).toBe(false);
  });

  it('同网格且同度量 resize 返回 false，尺寸或度量变化返回 true 并记住新值', () => {
    const registry = new TerminalSessionRegistry();
    expect(registry.updateDims('s1', 80, 24)).toBe(true);
    expect(registry.updateDims('s1', 80, 24)).toBe(false);
    expect(registry.updateDims('s1', 80, 24, 7.6, 15)).toBe(true);
    expect(registry.updateDims('s1', 80, 24, 7.6, 15)).toBe(false);
    expect(registry.updateDims('s1', 80, 24, 8, 15)).toBe(true);
    expect(registry.updateDims('s1', 100, 30, 8, 15)).toBe(true);
  });

  it('clear 清空身份、存活与尺寸', () => {
    const registry = new TerminalSessionRegistry();
    registry.markCreated('s1');
    expect(registry.updateDims('s1', 80, 24)).toBe(true);
    registry.clear();

    expect(registry.isCreated('s1')).toBe(false);
    expect(registry.isLive('s1')).toBe(false);
    expect(registry.updateDims('s1', 80, 24)).toBe(true);
  });
});
