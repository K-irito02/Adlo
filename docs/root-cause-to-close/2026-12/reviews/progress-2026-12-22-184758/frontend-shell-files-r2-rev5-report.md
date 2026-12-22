## 范围

- scope：frontend-shell-files
- phase：r2
- rev：5
- 审查文件（26 个）：本 scope 归属清单与 `manifest-r2-rev5.md` 一致。经逐文件比较 rev4/rev5 快照哈希，本轮仅 1 个文件变化：`adlo/frontend/src/app/features/about/thirdPartyNotices.generated.test.ts`；其余 25 个文件快照与 rev4 逐字节相同（沿用 rev3 零问题结论）。
- 只读依据：`.review-diffs/*-r2-rev5.diff`、`manifest-r2-rev5.md`、`frontend-shell-files-r2-rev3-report.md`、当前源码、生成物 `thirdPartyNotices.generated.ts`、生成器 `adlo/scripts/generate-third-party-notices.mjs` 与锁文件 `adlo/pnpm-lock.yaml`。
- 本轮未运行测试套件（主代理已报告定向用例 5 passed）；未启动 dev server/探针，未占用端口，仅写本报告。测试有效性用删除性推演。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（rev3 结论为零问题；rev4 未改本 scope）。

## 新增发现

- 无。本轮唯一改动 `thirdPartyNotices.generated.test.ts:60` 将断言从已不存在的 `npm:@visx/vendor@4.0.0` 改为 `npm:@visx/vendor@4.0.0-alpha.0`（`spdx:ISC`）。核对结果：
  - 与生成声明一致：`thirdPartyNotices.generated.ts:8` 存在唯一 `@visx/vendor@4.0.0-alpha.0` 记录，`license: "MIT and ISC"`、`licenseIds: ["MIT","ISC"]`、`texts: [{label:"LICENSE",key:"spdx:MIT"},{label:"ISC",key:"spdx:ISC"}]`、`textSource: "package"`；`pnpm-lock.yaml:2307,7064` 也只解析到 `@visx/vendor@4.0.0-alpha.0`，无 `4.0.0` 残留。
  - 仍保持 mixed-license canonical 文本补齐覆盖：已安装的 `@visx/vendor@4.0.0-alpha.0` 仅随包提供 `LICENSE`（MIT 正文），声明中的 `ISC` 由 `generate-third-party-notices.mjs:664-672` 的 `coveredLicenseIds` + `addCanonicalTexts` 回退标准正文补齐；删除该回退分支（或把 `addCanonicalTexts` 从 package 分支移除）后该包 `texts` 将缺少 `spdx:ISC`，本用例变红。用例标题「fills missing license ids from canonical texts for mixed-license packages」与断言一致。
  - 无回归/死代码/失效注释：该改动仅替换测试键，未新增注释或代码路径；测试文件内无其它 `@visx/vendor@4.0.0` 引用，行 62 注释仍对应其后的 pako 等用例，不涉及本轮断言。

## 记录不修

- 残留 `editorHint` 死链路位于本 scope 之外且本轮未改动的文件：`FilesPanel.tsx:47,760`、`EditorSurfaceShell.tsx:53,93,210`、`usePatchReview.ts:29,184-185`、`types.ts:59,152`（沿用 rev2/rev3 记录，交主代理决定）。
- `terminalComposite.test.ts:65,77` 用例标题未提及 `terminalAccessibilityLayer` 断言；断言有效，属可选措辞整理（沿用 rev1–rev3）。
- `review-snapshot.mjs` claims 确认清单与 `check-comment-claims.mjs` 对 vendored 头文件豁免口径不统一属工具链优化（沿用 rev1–rev3）。
- `docs/**`、`GLOSSARY.md`、`ADR/CONTEXT` 与治理文档的事实漂移留给 P5 统一同步（沿用 rev1–rev3）。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
