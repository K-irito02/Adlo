## 范围

- scope：vendor-packaging
- phase：r2
- rev：2
- 文件：50 个归属文件（`.gitignore`、`adlo/Cargo.toml`、`adlo/Cargo.lock`、`adlo/frontend/package.json`、`adlo/frontend/vite.config.ts`、`adlo/pnpm-lock.yaml`、`adlo/pnpm-workspace.yaml`、`adlo/src-tauri/installer-hooks.nsh`、`adlo/src-tauri/tauri.conf.json`、`adlo/src-tauri/resources/libghostty-vt/**`），按 `-r2-rev2.diff` 快照与当前工作区源码只读核对。
- 清理与复算结果（只读，未跑测试套件）：
  - `ghostty-vt.dll` SHA-256 `ee214517…40a1`（2 655 744 B）、`ghostty-vt.lib` SHA-256 `937450db…c493`（57 796 B）实算与 `VENDORED.md:28-29` 一致；`tauri.conf.json` 资源清单与 `installer-hooks.nsh` 的 POSTINSTALL/PREINSTALL/PREUNINSTALL 宏保持前轮一致，`installer-hooks.nsh:9` 注释与三个宏行为一致。
  - `frontend/package.json` 现有 93 个依赖与 `pnpm-lock.yaml` 的 `frontend` importer 93 项逐名一致（missing/extra 均为空）；`pnpm-workspace.yaml` 无 `node-pty` 残留；被删的 7 个零消费者依赖在 `pnpm-lock.yaml` 的 importer/packages/snapshots 中全部消失，`vscode-oniguruma@2.0.1` 仅作为 `@wooorm/starry-night@3.11.0` 传递依赖保留（`pnpm-lock.yaml:7438-7443`），`@types/ws`/`ws` 仅作为 `webdriver` 传递依赖保留。
  - 两个生成声明文件已重生成：`@number-flow/react`、`@visx/axis`、`@visx/gradient`、`ansi_up`、`react-window`、`@xterm/*`、`node-pty` 均不再出现在 `thirdPartyNotices.generated.ts` / `thirdPartyNoticeNames.generated.ts`；`libghostty-vt` 手工声明条目仍在 `thirdPartyNotices.ts:170`。
  - 全 `adlo/` 源码/脚本/测试对已删依赖零引用；`vite.config.ts` 中已无失效 `manualChunks` 分支，`setupPreviewTerminalWs` 引用随 `dev/previewTerminalService.ts` 删除同步移除（全仓零引用）。
  - `claims-r2-rev2.md` 未列出本 scope 归属文件（绝对断言仍全部位于上游 vendored 头文件）；`tests-ack-r2-rev2.md` 无本 scope 新增测试。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，死依赖：`@number-flow/react`、`@visx/axis`、`@visx/gradient`、`ansi_up`、`react-window`、`vscode-oniguruma`、`@types/react-window`）— **已关闭**：`package.json` 中 7 项均已删除，`pnpm-lock.yaml` 已重生成且逐名一致（仅 `vscode-oniguruma` 作为 `@wooorm/starry-night` 传递依赖保留），两个生成声明文件不再含这些直接依赖。
- F2（low，失效构建配置：`vite.config.ts` 的 `react-markdown`/`remark-gfm`、`highlight.js`、`mammoth` 分支与冗余 `framer-motion` 操作数）— **已关闭**：`vite.config.ts:225-233` 仅保留 `markdown-it` 与 `motion` 两个有效分支，`manualChunks` 内 `.includes('react-markdown')`/`remark-gfm`/`highlight.js`/`mammoth` 均已删除，`motion` 条件已简化为单一 `id.includes('motion')`；`@xterm` 分支亦随依赖移除一并删除，无残留断言或测试依赖这些 chunk 名。

## 新增发现

- 无。

## 记录不修

- `adlo/crates/ghostty-vt/tests/vendor_lock.rs:67` 的 `NSIS_HOOK_PREINSTALL` 宽松断言：属 rust-ghostty-vt 归属，本轮未改动，沿用前轮记录不修。
- `adlo/scripts/data/npm-license-cache.json:1228` 的 `@xterm/addon-webgl@0.19.0` 历史缓存条目：本地生成缓存、非依赖声明，锁文件与生成声明已无该包，留待自然刷新。
- `.agents/skills/desktop-e2e-wdio/references/wdio-tauri-setup.md:121-132` 及镜像仍列 `node-pty: true`：技能文档按 review-brief §2 不在 R2 范围，留 P5 同步。
- `.gitignore:44,74` 的 `.review-diffs/` 重复条目为既有小冗余，无害且不影响忽略行为，不阻塞本轮。
- 进展文件、ADR/GLOSSARY 与文档同步归 P5，不在 R2 范围。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
