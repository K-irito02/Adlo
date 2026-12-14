import { describe, expect, it } from 'vitest';
import { TerminalSessionRegistry } from '../terminalSessionRegistry';

describe('TerminalSessionRegistry', () => {
  it('新建后同时算「本次创建」与「存活」', () => {
    const registry = new TerminalSessionRegistry();
    registry.markCreated('s1');
    expect(registry.isCreated('s1')).toBe(true);
    expect(registry.isLive('s1')).toBe(true);
    expect(registry.isRetired('s1')).toBe(false);
  });

  it('自然退出 / kill：存活作废但保留「本次运行创建过」', () => {
    const registry = new TerminalSessionRegistry();
    registry.markCreated('s1');
    registry.bindPane('pane-1', 's1');
    registry.markDead('s1');

    expect(registry.isLive('s1')).toBe(false);
    expect(registry.isCreated('s1')).toBe(true);
    expect(registry.isRetired('s1')).toBe(true);
    // 窗格绑定由调用方在终止时解除；markDead 自身不解除，避免 kill 后点按重建时丢映射。
    expect(registry.sessionOfPane('pane-1')).toBe('s1');
  });

  it('关闭 / 替换：连「本次创建」一起清掉并解除窗格绑定', () => {
    const registry = new TerminalSessionRegistry();
    registry.markCreated('s1');
    registry.bindPane('pane-1', 's1');
    registry.retire('s1');

    expect(registry.isCreated('s1')).toBe(false);
    expect(registry.isLive('s1')).toBe(false);
    expect(registry.isRetired('s1')).toBe(true);
    expect(registry.sessionOfPane('pane-1')).toBeUndefined();
  });

  it('退役墓碑有上限：只淘汰最旧的一条，不整表清空', () => {
    const registry = new TerminalSessionRegistry();
    for (let index = 0; index <= 4096; index += 1) {
      registry.markDead(`s-${index}`);
    }
    expect(registry.isRetired('s-0')).toBe(false);
    expect(registry.isRetired('s-1')).toBe(true);
    expect(registry.isRetired('s-4096')).toBe(true);
  });

  it('同尺寸 resize 返回 false，尺寸变化返回 true 并记住新值', () => {
    const registry = new TerminalSessionRegistry();
    expect(registry.updateDims('s1', 80, 24)).toBe(true);
    expect(registry.updateDims('s1', 80, 24)).toBe(false);
    expect(registry.updateDims('s1', 100, 30)).toBe(true);
    expect(registry.dimsOf('s1')).toEqual({ cols: 100, rows: 30 });
  });

  it('clear 清空身份、绑定、尺寸与墓碑', () => {
    const registry = new TerminalSessionRegistry();
    registry.markCreated('s1');
    registry.bindPane('pane-1', 's1');
    registry.updateDims('s1', 80, 24);
    registry.retire('s1');
    registry.clear();

    expect(registry.isCreated('s1')).toBe(false);
    expect(registry.isLive('s1')).toBe(false);
    expect(registry.isRetired('s1')).toBe(false);
    expect(registry.sessionOfPane('pane-1')).toBeUndefined();
    expect(registry.dimsOf('s1')).toBeUndefined();
  });
});
