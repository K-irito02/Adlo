## 范围

- scope：rules-docs
- phase：r1
- rev：1
- 本轮 diff 文件：`README.en.md`（1 个文件）。其余 `.agents/**`、`.opencode/**`、`.trae/**`、根治理文档、`adlo/AGENTS.md`、`adlo/CONTRIBUTING.md`、`adlo/README.md`、`adlo/public/**` 无 diff（治理/规则文档由 manifest 归入 P5 同步）。
- 核对依据：规格 `docs/superpowers/specs/2026-12-30-adlo-full-rune-migration-design.md`、进度 `docs/root-cause-to-close/2026-12/progress-2026-12-30-012127.md`；`adlo/package.json` 与 `adlo/scripts/{run-rune-surface,package-rune,package-rune-nsis}.mjs`。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

- 无代码/配置 finding。本轮 `rules-docs` scope 仅含文档 `README.en.md`（README 文案，非代码/注释/i18n），按审查简报 §2/§6 文档不在 R1/R2 主表范围。

## 记录不修

- README.en.md 变更行事实核对：`pnpm run dev` 确由 `run-rune-surface.mjs` 启动隔离 `adl-server` 并运行 Rune 壳；`pnpm run build` 确为 `package-rune.mjs --profile release` 暂存 release 产物；`rune:package:release` 与 `rune:nsis --package rune-app/package` 脚本与默认输出目录均存在。技术栈/仓库结构描述与当前代码一致。
- README.en.md 中「Installer」说明行写「Generates the Rune NSIS installer」，而 `rune:nsis` 不带 `--build` 时只生成 `.nsi` 脚本、不调用 `makensis` 产出 `.exe`；措辞略欠精确（文档类，留 P5 措辞同步）。
- README.en.md / README.md 中未改动段落仍有迁移前能力描述（如「Save flow: Ctrl+S, idle autosave, and external change guards」「WebGL2/Canvas2D renderer」「Markdown preview ... PDF」与其余功能清单），需在 P5 按 Rune 实际对等状态统一核对措辞。
- README.en.md 的 `%APPDATA%\com.adlo.app` 数据目录与 `adlo/AGENTS.md` 中 `%APPDATA%\<identifier>` 描述一致，无需修。
- P5 台账：README.en.md 的 Installer 期望与其余能力清单措辞 → P5 统一按 Rune 实际实现核对并同步；README.md 同源同步。
- P5 台账：`.agents/**` / `.opencode/**` / `.trae/**` 与根治理文档（`AGENTS.md`、`adlo/AGENTS.md` 等，本轮无 diff 但 manifest 列为 P5 文档同步）→ P5 核对 `run-project-surfaces`/`dev:tauri` 等旧入口与 Rune 新入口描述是否一致并同步。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
