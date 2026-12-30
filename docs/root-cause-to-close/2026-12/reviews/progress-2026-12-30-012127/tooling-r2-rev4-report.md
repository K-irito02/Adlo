## 范围

- scope：tooling
- phase：r2
- rev：4
- 归属：manifest tooling；本轮相对 rev3 仅 `adlo/scripts/package-browser-engine.mjs` 一个文件变化（比对 `*-r2-rev3.diff` 与 `*-r2-rev4.diff` 内容哈希，其余 tooling diff 逐字节相同）。读取当前源码与 rev4 diff 核对，并全仓 grep 复核引用；未启动任何服务或端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（rev3：`package-browser-engine.mjs:24-25` 的 `ENGINE_BUNDLE_DIR` / `ENGINE_BIN_REL` 死导出）：**已关闭**。当前 `adlo/scripts/package-browser-engine.mjs:24-28` 仅保留 `REQUIRED_REL` 读取 `resources/cef-required-files.json` 与 `TARGET_WINDOWS_X64` / `ARTIFACT_NAME` 两个导出，两个无用常量已删除；rev4 diff 与 rev3 相比仅移除这两行 `export const`，`validateStage` / `packageEngine` 行为未变。全仓 grep `ENGINE_BIN_REL|ENGINE_BUNDLE_DIR` 在代码/脚本/测试中零命中（仅进度文档历史记录提及，属 P5 文档范围）；`package-browser-engine.test.mjs:7` 导入的 `ARTIFACT_NAME, packageEngine, validateStage` 均存在，无回归。

## 新增发现

- 无。

## 记录不修

- 前几轮已记录的可选保留项（`rune-manifest.mjs`/`rune-release.mjs` 重复逻辑、`clippy.toml` 空配置块、`dev-instance.mjs:24` 仅内部使用的 `export`）本轮未变化。
- P5 台账：`docs/**`、`.agents/**` 等文档中的旧 `dev:status`/`check:changed` 等命令引用及进度文档历史记录仍留 P5 统一同步。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
