## 范围

- scope：menu-scroll-styles
- phase：r1
- rev：2
- 文件：`adlo/frontend/src/styles/components/menu-scroll-area.css`、`adlo/frontend/src/styles/components/reveal-scrollbar.css`、`adlo/frontend/src/styles/components/settings.css`、`adlo/frontend/src/styles/menu-scroll-area.test.ts`、`adlo/frontend/src/styles/regions/rightpanel/file-tree-browser.css`、`adlo/frontend/src/styles/testing/cssRules.ts`
- 本轮相对 rev1 仅 `menu-scroll-area.test.ts` 与新增 `testing/cssRules.ts` 有变化，其余 4 份 CSS diff 与 rev1 逐字节一致（SHA-256 比对），仅作上下文复核。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，正确性，Standards）——**已关闭**：
  - 位置：rev1 `menu-scroll-area.test.ts:21-25,62-70,78-80`。
  - 关闭依据 1（共享提取器单一真源）：`styles/testing/cssRules.ts:123-138` 新增 `selectorReferencesClass` 与 `listRulesUsingClass`；后者复用 `listRuleGroups`，测试文件删除了私有 `hasExactSelector`。类名按 token 边界正则 `.class(?![A-Za-z0-9_-])` 匹配，不再要求选择器文本全等；覆盖裸类、复合类（`.a.x`）、逗号选择器组、后代/子代、`:hover`/`:active`/`:not()`、`:is()`、伪元素，以及 `[class~="x"]` / `[class="x"]`（单双引号）。
  - 关闭依据 2（负向守卫改用共享 helper）：`menu-scroll-area.test.ts:108-110` 用 `listRulesUsingClass(revealCss, HORIZONTAL_REVEAL_CLASS)` 取代旧全等比较；`:119-124` 用 helper + `PSEUDO_AFTER_RE = /::?after\b/i` 取代旧的 `--with-sub::after` 全等选择器比较，`::after` / `:after` / `:hover::after` 与后代写法均会被报出。
  - 关闭依据 3（历史原样写法正向对照）：`menu-scroll-area.test.ts:24-50` 覆盖裸类、后代 thumb、hover/active 两组组合、`:is()`、`[class~=]`；`:52-78` 覆盖 `::after`、`:after`、`:hover::after`、`.probe .class::after`；`:95-106` 把全部规则逐条跑同一 helper 并断言命中，同时断言前缀更长的 `.adl-reveal-scrollbar--horizontal-extra` 返回 0 条（无误报）；`:112-117` 对 4 条桥接规则跑同一管道并断言含 after 伪元素。删除性推演：删掉 `selectorReferencesClass` 的类 token/属性分支或让 `listRulesUsingClass` 恒返空，self-check 立刻变红；恢复任意一条历史后代/悬停/等价写法到正式 CSS，对应负向断言变红（与进度文件记录的实测一致，本轮未重跑套件）。
  - 满足 `review-judgements.md` #22：判定基于类名 token 边界而非「选择器字符串包含子串」，共享提取器落在 `cssRules.ts`；负向断言均配同管道、历史原样写法的正向对照；推翻旧写法不再是空转枚举。#22 首条列举的裸元素/选择器组/`:is()`/直写目标类名写法均被覆盖。
  - 满足 brief §5.9：各用例标题承诺均有会变红的断言（负向两例分别断言整表无命中 / after 规则为空；self-check 断言命中数量 > 0），`tests-ack-r1-rev2.md` 逐条填写了删除性推演，与实现相符。
- 修复未引入回归：`cssRules.ts` 只新增两个 export（`listRulesUsingClass` 唯一消费方为 `menu-scroll-area.test.ts`），未改动既有 `findRuleGroups` / `listRuleGroups` / `exactRuleBody` / `allExactRuleBodies` 行为；4 份 CSS 与 rev1 完全一致，无新样式或声明漂移。注释与实现相符（`selectorReferencesClass` 注释「裸类、复合类、后代、伪类/伪元素、:is() 与选择器组」与正则能力一致；`listRulesUsingClass` 注释「复用 listRuleGroups 单一真源」属实）。
- Spec 轴核对：本轮修复只收紧测试守卫，不改产品行为；Spec 行为面（菜单卡片仅纵向滚动、移除横向 Reveal 与 `--with-sub::after` 桥接）与进度文件真源一致，亮暗两套 `ui-probe` 计算样式证据已在进度文件记录（`overflow-x: hidden; overflow-y: auto` 等）。

## 新增发现

- 无。

### Spec 轴核对

- 无新增缺失 / 范围蔓延 / 实现错位。

### Standards 轴核对

- 无硬违规、判断项违规或注释漂移。

## 记录不修

- `cssRules.ts:124-130` 的 `selectorReferencesClass` 仍是语法启发式：理论上的等价写法如无引号属性 `[class~=adl-reveal-scrollbar--horizontal]`、子串属性 `[class*="adl-reveal-scrollbar--horizontal"]`、带 `i`/`s` 标志的属性值或 CSS 转义类名不会被正则识别。属可选加固（如需彻底消除可改 jsdom + `Element.matches`，参考 `terminal-panel-layout.test.ts` 做法）；不影响本轮历史写法与常规等价写法的关闭结论，未计入需修复项。
- `menu-scroll-area.test.ts:52` 注释把 4 条桥接规则统称「历史……原样写法」，实际仅 `::after` 为历史原句式，其余 3 条为等价/后代变体（与 `:24` 横向块注释明确区分「与等价写法」略有措辞差异）；仅测试夹具注释，不改变断言事实，未计入需修复项。
- 负向守卫只检查 `reveal-scrollbar.css` / `file-tree-browser.css` 两个原始落点文件，若有人在其它 CSS 文件重引入同名类不会报出；属可选扩大扫描范围，非本轮修复引入，未计入需修复项。
- 本轮未运行任何测试套件；结论来自逐字阅读 diff / 实现与删除性推演。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0

<!-- 返回前运行：pnpm --dir adlo run review:report -- check <本文件>（退出码 0 才算完成） -->
