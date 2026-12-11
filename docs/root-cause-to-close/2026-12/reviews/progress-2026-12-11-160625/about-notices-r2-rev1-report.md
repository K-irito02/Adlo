## 范围

- scope：about-notices
- phase：r2
- rev：1
- 文件：`adlo/frontend/src/app/features/about/{thirdPartyNotices.ts,thirdPartyNotices.test.ts,AboutSettings.test.tsx,thirdPartyNotices.generated.ts,thirdPartyNoticeNames.generated.ts}`、`adlo/frontend/src/app/i18n/{en-US,zh-CN}/about.ts`
- 只读复算：`pnpm --dir adlo run notices:inspect -- --stats`（`packages 1856 (npm 1148 / cargo 708)`、`unknown license 1, missing text 1`、`duplicate bodies within a package: 0`、`declared ids with no matching text: 0`）；检索两个生成物无 `rust-pty` / `rust-expect` / `conpty` / `fxtranslate`；核对 `adlo/Cargo.lock` diff（rust-pty 只删 `source` + `checksum`）与 `third-party-notices-lib.mjs` 的收录判据。未跑测试套件，未启动 dev server / 浏览器，未占端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无未关闭 finding。R1 rev3 结论为 0；其关闭的两条在本轮最终代码上仍成立：
  - rev1 F1（`thirdPartyNotices.ts:157`「不在锁文件里」与事实不符）：**已关闭**。`:158-159` 现写「仍在 Cargo.lock，但条目没有 `source` / `checksum`」，与 `Cargo.lock` diff 一致。
  - rev2 F1（把 Cargo 侧判据写成生成器统一判据）：**已关闭**。`:138`、`:157` 的括注已限定为「Cargo 生成部分只收锁文件里带 `source` 的外部包」，`thirdPartyNotices.test.ts:7` 同时覆盖 Cargo.lock 与 pnpm-lock；与 `parseCargoLock()`（无 `source` 即 `continue`）、`parsePnpmLock()`（无 `source` 判据）一致。

## 新增发现

- 无。本条 scope 本轮改动是数据、文案、断言与生成物，没有控制流分支，清理面（死代码 / 冗余守卫 / 多余防御 / 应删或降级的诊断日志）无命中。

## 复核要点（非 finding）

1. **手工条目 × 生成物：没有可消除的重复维护。**
   - `rust-pty` 是「生成物 → 手工」迁移，不是新增重复：`Cargo.lock` 去掉 `source`/`checksum` 后生成器跳过该条目（`notices:inspect` 对 `rust-pty` 无匹配），生成物头部哈希 `20668b9644d0 → 3eb85ee9bdf6`。
   - `fxtranslate`（workspace 成员、锁文件条目无 `source`）与 ConPTY（二进制资产）本来就不由生成器覆盖；`--stats` 仍为 0 duplicate bodies。
   - 「依赖清单里也有」的两处属 `thirdPartyNotices.ts:8-9` 明示的资产版权策略：手工 `React Symbols` ↔ 生成 `@react-symbols/icons`、手工 `Lucide`（ISC 主文 + Feather MIT 段）↔ 生成 `lucide-animated`。名称不同、面板不会并排出现两条同名记录，且版权行来源不同（包元数据 vs 资产原文），不能只留生成物。
2. **`thirdPartyNotices.test.ts` 与面板用例的重复断言：存在，但不可删。**
   - `bklit-ui` / `Lucide` 的版权行同时被 `AboutSettings.test.tsx:454` / `:456` 断言（走真实 `THIRD_PARTY_NOTICES` 渲染路径），测试顶部注释已标注「另有面板用例覆盖」，属有意的交叉锁定。
   - `React Symbols` / `Untitled UI` / `Devicons` / `rust-pty` / `ConPTY` 的版权行仍只有 `thirdPartyNotices.test.ts` 锁。
   - 唯一实质重叠是新用例的 `expect(conpty?.text).toContain('Permission is hereby granted')`——既有「keeps the full MIT text for every MIT entry」循环已覆盖，删掉不会变红；但它与 Lucide 用例「在专属用例里点正文」的写法一致，不值得为此单独改一轮。
3. **en 文案 `out-of-box`：维持不改。** 「an added loader for an out-of-box conpty.dll」两种读法（开箱即用 / 外部提供）都不构成事实错误：`conpty.dll` 确实随包分发，加载入口也确实面向外挂 DLL；中文「外挂」语义准确。R1 rev1/rev2/rev3 已记录，属可选措辞打磨。
4. **i18n 无死 key**：`aboutNoticeRustPty` / `aboutNoticeConpty` 由两条新增条目的 `detailKey` 引用，`CopyKey = keyof typeof zhCN` 保证缺一端即类型错。
5. **生成物无残留**：`thirdPartyNoticeNames.generated.ts` 与 `thirdPartyNotices.generated.ts` 均检索不到 `rust-pty` / `rust-expect` / `conpty` / `fxtranslate`，手工条目不会与生成物重名。

## 记录不修

- `AboutSettings.test.tsx:478-479`「9 条随包声明（原来的 5 条 + …）」计数注释：R1 rev3 已记录；数值 11 与数据同轮可复核，保留。
- 面板对 curated × 生成清单不做同名去重（R1 rev1 记录）：只在撤掉 `[patch.crates-io]` 时让 `rust-pty` 出现两份；当前无触发条件，可选加固用例。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
