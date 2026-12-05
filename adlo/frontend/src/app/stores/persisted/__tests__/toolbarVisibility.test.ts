// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { readToolbarVisibility, registry } from '../registry';

/**
 * `adl:plugins.toolbarVisible` 的读盘校验：任一插件条目的 center/panel 不是布尔即
 * **整体拒绝**（返回 undefined，登记表据此回退空表并标记该键待覆盖）。
 * 这里直接驱动读取器，不经过 localStorage。
 */
describe('readToolbarVisibility', () => {
  it('accepts a valid map and returns the same shape', () => {
    const raw = { 'p.a': { center: true, panel: false } };

    expect(readToolbarVisibility(raw)).toEqual({ 'p.a': { center: true, panel: false } });
  });

  it('treats a non-object top-level value as invalid', () => {
    // null / 数组 / 字符串 / 数字都不是「插件 id → 开关」映射。
    expect(readToolbarVisibility(null)).toBeUndefined();
    expect(readToolbarVisibility([])).toBeUndefined();
    expect(readToolbarVisibility('x')).toBeUndefined();
    expect(readToolbarVisibility(42)).toBeUndefined();
  });

  it('rejects an entry that is not an object', () => {
    // 单个畸形条目也让整张表回退，而不是丢掉这一项后返回半截数据。
    expect(readToolbarVisibility({ 'p.a': 1 })).toBeUndefined();
  });

  it('rejects an entry missing a boolean field', () => {
    // 缺 panel 表示写入中途失败或数据不完整，无法确定 panel 的真实值。
    expect(readToolbarVisibility({ 'p.a': { center: true } })).toBeUndefined();
  });

  it('rejects an entry whose field is not a boolean', () => {
    // 'yes' 之类的字符串可能在手工改库后出现，必须拒绝而不是当成 true。
    expect(readToolbarVisibility({ 'p.a': { center: 'yes', panel: false } })).toBeUndefined();
  });

  it('accepts an empty map as a valid value', () => {
    // 空表是合法的「未设置任何插件」状态，与读失败（undefined）必须区分开。
    expect(readToolbarVisibility({})).toEqual({});
  });

  it('is wired into the registry entry for adl:plugins.toolbarVisible', () => {
    const read = registry['adl:plugins.toolbarVisible'].read;

    expect(read?.({ 'p.a': { center: false, panel: true } })).toEqual({
      'p.a': { center: false, panel: true },
    });
    expect(read?.({ 'p.a': { center: false } })).toBeUndefined();
  });
});
