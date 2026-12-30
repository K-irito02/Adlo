## 范围

- scope：legacy-removal
- phase：r1
- rev：3
- 定向确认 rev2 主表 F1/F2/F3 的修复落点：`adlo/scripts/package-rune-nsis.test.mjs`、`adlo/scripts/package-rune-nsis.mjs`、`adlo/scripts/setup-worktree.mjs`、`adlo/scripts/review-snapshot.mjs`、`adlo/packages/plugin-sdk/src/manifest.ts`、`adlo/crates/plugin/src/storage.rs`。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 已关闭：`package-rune-nsis.test.mjs:32-37` 已对 `renderNsisScript` 输出补断言，覆盖 `taskkill.exe" /F /IM adl-server.exe /T`、`AdlWaitFileUnlocked "$INSTDIR\adlo-rune.exe"` 与 `$INSTDIR\adl-server.exe`、`AdlRecordUpdateFailure preinstall` / `preuninstall` 及 `update-install-failure.log`；与 `package-rune-nsis.mjs:66-170` 的实际输出逐条对应。删除性推演：删掉 `taskkill` 行（120/157）、对应宏调用（132/167）或日志文件名（72）任一修复，测试会分别在第 32/35/36/37 行变红，回归保护成立。
- F2 已关闭：`setup-worktree.mjs:52-58` 已改为检查 `node_modules/husky`，日志/注释只提 husky，不再出现 lint-staged 无限重装与失实提示；`review-snapshot.mjs:1205-1206` 注释已改为「恢复索引，避免 intent-to-add 条目残留到后续暂存或提交操作」，不再依赖已删除的 lint-staged；`adlo/scripts` 中其余 prettier 命中仅为无关的折行说明与 `.prettierignore` 断言。
- F3 已关闭：`adlo/packages/plugin-sdk/src/manifest.ts:5` 已改指向规范真源 `docs/plugin-spec/SPEC.md`，不再引用已删除的 frontend 路径；`adlo/crates/plugin/src/storage.rs:19` 已删除「与 shared/ipc/plugin-bus.ts 的 KEY_MAX_BYTES 成对」表述，改为本文件边界用例锁定上限、总线/宿主侧键校验需保持一致，不含对已删除「另一侧」的事实断言。

## 新增发现

- 无。本轮三处修复均为窄改动；未发现修复引入的功能回归、契约错误或失效注释。

## 记录不修

- `adlo/crates/server/src/handlers/plugin.rs:22` 与 `adlo/crates/plugin/src/storage.rs:399` 仍有指向已删 `shared/ipc/plugin.ts` / 「总线侧同名字面量」的旧注释，属 rev2 主表未列出的 pre-existing 措辞（不在本轮定向确认范围、非本次修复引入），按简报 §6 rev≥2 不进入本轮主表。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
