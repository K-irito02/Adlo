## 范围

- scope：rules-docs
- phase：r2
- rev：1
- 本轮 diff 文件：`README.en.md`（1 个文件，仅文档）。`.agents/**`、`.opencode/**`、`.trae/**`、根治理文档、`adlo/AGENTS.md`、`adlo/CONTRIBUTING.md`、`adlo/README.md`、`adlo/public/**` 无 diff，由 manifest 归入 P5 同步。
- 核对依据：`README.en.md` 当前全文与本轮 diff、`adlo/package.json` 脚本、manifest「文档（未写 diff，P5 同步）」清单；R1 报告 `rules-docs-r1-rev1-report.md`（结论零）。
- R2 清理核对：本 scope 无代码/配置 diff（无死代码/残留配置/测试标题项可查）；唯一改动为 README 文案（文档类，按简报 §2/§6 不进 R1/R2 主表）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（R1 结论「需修复项：0」）。

## 新增发现

- 无。本 scope 无代码/配置改动；文档类观察均记入「记录不修」留 P5。

## 记录不修

- README.en.md 本轮改动行（Rust + Rune / Rune text editor / Rune desktop / Release build / Installer / Tech stack / Repository layout）与 spec「Rust + Rune 迁移」一致，未发现本轮改动引入的错误引用。
- README.en.md 未改动段落仍有迁移前描述，需 P5 按 Rune 当前实现核对：第 28 行「custom WebGL2/Canvas2D renderer」、第 34 行「WebView / iframe dual mode」、第 54 行「First launch runs environment preparation (Node / Git / Bash detection)」、第 46 行「Unified data root, startup migration, storage group in settings」。
- README.en.md 第 66 行 Installer 行仍写「Generates the Rune NSIS installer」，而 `rune:nsis` 不带 `--build` 时只生成 `.nsi` 脚本（R1 已记，留 P5 措辞同步）。
- README.md（中文版）未在本轮 diff 内，需与 README.en.md 同步核对（P5）。
- P5 台账：README.en.md 未改动段落的 Rune 能力/技术栈措辞（WebGL2/Canvas2D、WebView/iframe、环境准备、存储迁移） → P5 按 Rune 实际对等状态统一核对并同步，README.md 同源同步
- P5 台账：README.en.md 第 66 行 Installer 描述「Generates the Rune NSIS installer」 → P5 改为准确描述（默认只生成 `.nsi` 脚本，需 `--build` 才调用 makensis）
- P5 台账：`.agents/**` / `.opencode/**` / `.trae/**` 与根治理文档（`AGENTS.md`、`adlo/AGENTS.md` 等，本轮无 diff） → P5 核对 `dev:tauri` 等旧入口描述并同步为 Rune 入口

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
