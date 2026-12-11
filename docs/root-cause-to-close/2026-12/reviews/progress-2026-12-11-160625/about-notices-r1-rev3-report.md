## 范围

- scope：about-notices
- phase：r1
- rev：3
- 文件：`adlo/frontend/src/app/features/about/{thirdPartyNotices.ts,thirdPartyNotices.test.ts,AboutSettings.test.tsx,thirdPartyNotices.generated.ts,thirdPartyNoticeNames.generated.ts}`、`adlo/frontend/src/app/i18n/{en-US,zh-CN}/about.ts`
- 本轮 rev2→rev3 的实际改动只有三处注释（`thirdPartyNotices.ts:138`、`:157`、`thirdPartyNotices.test.ts:7`）；i18n、生成物、`AboutSettings.test.tsx` 与本轮 rev2 逐字节相同。
- 只读复算：`pnpm --dir adlo run notices:inspect -- --stats`、`-- --package rust-pty`、`-- --package "ConPTY (OpenConsole)"`、`-- --package fxtranslate`、`pnpm --dir adlo run notices:check`；另核对 `adlo/Cargo.lock`（`fxtranslate`、`rust-pty` 条目）与 `adlo/scripts/third-party-notices-lib.mjs` 的收录判据。未启动 dev server / 浏览器 / CDP，未占用端口，未跑测试套件。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- rev2 F1（low，三处注释把「Cargo 侧只收带 `source` 的外部包」写成生成器的统一判据）：**已关闭**。逐处核对最终代码：
  - `thirdPartyNotices.ts:138` → 「这两条都不由生成器覆盖（Cargo 生成部分只收锁文件里带 `source` 的外部包）」。括注已限定为「Cargo 生成部分」，同文件 `:7-8` 的「锁文件能覆盖的 npm / Cargo 依赖由 generated 承载」不再与之冲突。
  - `thirdPartyNotices.ts:157` → 同句，作用于 `rust-pty` + ConPTY。
  - `thirdPartyNotices.test.ts:7` → 「生成物覆盖 Cargo.lock 与 pnpm-lock 的依赖（Cargo 侧只收带 `source` 的外部包）」，同时覆盖两种生态并只对 Cargo 侧加限制，与 `parsePnpmLock()` 无 `source` 判据、`parseCargoLock()` 要求 `source`（`third-party-notices-lib.mjs:36-48`、`:54-72`）一致。
  - 事实侧复算：`notices:inspect -- --stats` → `lockfiles: cargo=708 external, npm=1148 snapshots`、`packages 1856 (npm 1148 / cargo 708)`；`-- --package rust-pty` / `-- --package fxtranslate` / `-- --package "ConPTY (OpenConsole)"` 均 `no package matched`；`notices:check` → `notices are up to date`。
  - `adlo/Cargo.lock:2048-2051`（`fxtranslate 0.5.0`）与 `:4619-4621`（`rust-pty 0.6.0`）条目均无 `source` / `checksum`，注释中的「锁文件条目没有 `source`」成立。

## 新增发现

- 无。rev3 未改动数据、文案、断言与 i18n，只把三处注释改到与判据一致；未发现修复引入的回归。

## 复核要点（非 finding）

- 删除性推演（沿用 rev2 结论，本轮代码未变）：删掉 `rust-pty` 条目 → `pty?.license` 为 `undefined`，`toBe('MIT')` 变红；删掉 `ConPTY (OpenConsole)` → `conpty?.copyright` 为 `undefined` 变红；替换 `conpty.text` → `toContain('Permission is hereby granted')` 变红。新用例从公开数据 `THIRD_PARTY_NOTICES` 进入，不依赖私有实现。
- `AboutSettings.test.tsx:478-480` 的 11 与数据一致：手工条目 9 条（bklit-ui / React Symbols / Untitled UI / Devicons / Lucide / fxtranslate / Firefox 模型 / rust-pty / ConPTY）+ alpha + beta（gamma 无正文不渲染 `details`）；删任一手工条目即变红。
- 测试顶部注释的括注「bklit-ui 与 Lucide 的版权行另有面板用例覆盖」可证：`AboutSettings.test.tsx:453-456` 断言 `Copyright (c) 2026 uixmat` 与 `Copyright (c) 2026 Lucide Icons and Contributors`（均来自真实 `THIRD_PARTY_NOTICES`）；`React Symbols / Untitled UI / Devicons` 的正文与版权行确实无其它用例断言（面板用例用的是合成 generated 数据）。
- 生成物未与手工条目重名：`thirdPartyNoticeNames.generated.ts` 不含 `rust-pty` / `fxtranslate` / `ConPTY`；`notices:inspect -- --stats` 仍为 0 duplicate bodies、0 uncovered ids。
- i18n 与实现一致：`aboutNoticeRustPty`（外挂 `conpty.dll` 加载入口、Windows 下原样透传）对应 `crates/rust-pty/VENDORED.md` 补丁 1–2 与 passthrough 实测；`aboutNoticeConpty`（不再经 conhost 重绘）对应 `src-tauri/resources/conpty/VENDORED.md` 的取用与加载说明；两端 key 齐全，`CopyKey = keyof typeof zhCN` 保证缺一端即类型错。

## 记录不修

- en 文案 `an added loader for an out-of-box conpty.dll` 的 `out-of-box` 仍易读成「开箱即用」（rev1/rev2 已记录，可选措辞打磨；中文「外挂」语义正确）。
- `AboutSettings.test.tsx:478-479` 用「5 条 + …」复述条目构成，属计数推导而非实现清单，且数值 9/11 可复核；保持现状。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
