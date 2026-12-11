import { describe, expect, it } from 'vitest';
import { THIRD_PARTY_NOTICES } from './thirdPartyNotices';

/**
 * 人工维护的「随包素材 / 移植代码」声明数据。
 *
 * 生成物覆盖 Cargo.lock 与 pnpm-lock 的依赖（Cargo 侧只收带 `source` 的外部包）；
 * 这里的手抄声明必须锁住：正文被替换、URL 退化，或 React Symbols / Untitled UI /
 * Devicons 的版权行被改写，都不会被其他用例发现（bklit-ui 与 Lucide 的版权行另有面板用例覆盖）。
 */
describe('third-party notices', () => {
  it('keeps names unique and every entry complete', () => {
    const names = THIRD_PARTY_NOTICES.map((notice) => notice.name);
    expect(new Set(names).size).toBe(names.length);
    for (const notice of THIRD_PARTY_NOTICES) {
      expect(notice.name.length).toBeGreaterThan(0);
      expect(notice.detailKey.length).toBeGreaterThan(0);
      expect(notice.url, notice.name).toMatch(/^https:\/\//);
      expect(notice.text.length, notice.name).toBeGreaterThan(500);
    }
  });

  it('declares the upstream license per entry', () => {
    const byName = new Map(THIRD_PARTY_NOTICES.map((notice) => [notice.name, notice]));
    expect(byName.get('bklit-ui')?.license).toBe('MIT');
    expect(byName.get('React Symbols')?.license).toBe('MIT');
    expect(byName.get('Untitled UI')?.license).toBe('MIT');
    expect(byName.get('Devicons')?.license).toBe('MIT');
    expect(byName.get('Lucide')?.license).toBe('ISC');
  });

  it('keeps the full MIT text for every MIT entry', () => {
    for (const notice of THIRD_PARTY_NOTICES) {
      if (notice.license !== 'MIT') {
        continue;
      }
      expect(notice.text, notice.name).toContain('MIT License');
      expect(notice.text, notice.name).toContain('Permission is hereby granted');
      expect(notice.text, notice.name).toContain('THE SOFTWARE IS PROVIDED "AS IS"');
    }
  });

  it('keeps both the ISC and the Feather-derived MIT section for Lucide', () => {
    const lucide = THIRD_PARTY_NOTICES.find((notice) => notice.name === 'Lucide');
    expect(lucide).toBeDefined();
    expect(lucide?.text).toContain('ISC License');
    expect(lucide?.text).toContain('The MIT License (MIT)');
    expect(lucide?.text).toContain('Permission is hereby granted');
    expect(lucide?.url).toBe('https://lucide.dev/');
    expect(lucide?.copyright).toBe('Copyright (c) 2026 Lucide Icons and Contributors');
  });

  it('records the upstream copyright lines (Devicons has none upstream)', () => {
    const byName = new Map(THIRD_PARTY_NOTICES.map((notice) => [notice.name, notice]));
    expect(byName.get('bklit-ui')?.copyright).toBe('Copyright (c) 2026 uixmat');
    expect(byName.get('React Symbols')?.copyright).toBe('Copyright (c) 2022 Pablo Hernández');
    expect(byName.get('Untitled UI')?.copyright).toBe('Copyright (c) 2025 Untitled UI');
    expect(byName.get('Devicons')?.copyright).toBeUndefined();
  });

  it('declares the on-device translation engine and models under MPL-2.0', () => {
    // 这两条不由生成器覆盖，属于必须手工登记的资产/源码：
    // - fxtranslate 是 vendored 源码（workspace 成员，锁文件条目没有 `source`，且我们打了补丁）；
    // - 模型文件是资产，由本项目 Release 分发。
    // MPL-2.0 §3.4 要求再分发时保留许可声明，删掉这两条即违约。
    const byName = new Map(THIRD_PARTY_NOTICES.map((notice) => [notice.name, notice]));

    const engine = byName.get('fxtranslate');
    expect(engine?.license).toBe('MPL-2.0');
    expect(engine?.url).toContain('translations');
    // 许可全文必须真的内嵌（非空且包含关键条款文本）。
    expect(engine?.text).toContain('Mozilla Public License Version 2.0');
    expect(engine?.text.length).toBeGreaterThan(10_000);

    const models = byName.get('Firefox Translations Models');
    expect(models?.license).toBe('MPL-2.0');
    expect(models?.url).toContain('mozilla/translations');
    expect(models?.text).toContain('Mozilla Public License Version 2.0');
  });

  it('declares the vendored PTY crate and the bundled ConPTY host under MIT', () => {
    // 两者都不由生成器覆盖：rust-pty 经 [patch.crates-io] 变成本地包（锁文件条目
    // 没有 source），conpty.dll / OpenConsole.exe 是二进制资产。删掉条目即丢失再分发声明。
    const byName = new Map(THIRD_PARTY_NOTICES.map((notice) => [notice.name, notice]));

    const pty = byName.get('rust-pty');
    expect(pty?.license).toBe('MIT');
    expect(pty?.url).toContain('rust-expect');
    expect(pty?.copyright).toBe('Copyright (c) 2024 rust-expect contributors');

    const conpty = byName.get('ConPTY (OpenConsole)');
    expect(conpty?.license).toBe('MIT');
    expect(conpty?.url).toContain('microsoft/terminal');
    expect(conpty?.copyright).toBe('Copyright (c) Microsoft Corporation. All rights reserved.');
    expect(conpty?.text).toContain('Permission is hereby granted');
  });
});
