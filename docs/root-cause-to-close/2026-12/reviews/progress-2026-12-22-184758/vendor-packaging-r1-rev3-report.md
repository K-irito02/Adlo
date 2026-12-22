## 范围

- scope：vendor-packaging
- phase：r1
- rev：3
- 文件：50 个归属文件（`.gitignore`、`adlo/Cargo.toml`、`adlo/Cargo.lock`、`adlo/frontend/package.json`、`adlo/frontend/vite.config.ts`、`adlo/pnpm-lock.yaml`、`adlo/pnpm-workspace.yaml`、`adlo/src-tauri/installer-hooks.nsh`、`adlo/src-tauri/tauri.conf.json`、`adlo/src-tauri/resources/libghostty-vt/VENDORED.md` 及 `x64/{LICENSE,README.md,ghostty-vt.dll,ghostty-vt.lib,include/ghostty/**}`），按 `-r1-rev3.diff` 快照与当前工作区源码核对。
- 本轮增量核对：对归属范围内所有 rev3 diff 与 rev2 diff 逐一做 SHA-256 比对，除新增的 `adlo_pnpm-workspace.yaml-r1-rev3.diff` 外其余快照字节相同（含 `x64` 资产与头文件）；rev3 实际变更只有 `adlo/pnpm-workspace.yaml` 删除 `node-pty: true` 一行。
- 复核方法（只读，未跑测试套件）：实算 `ghostty-vt.dll` SHA-256 `ee214517…40a1`（2 655 744 B）、`ghostty-vt.lib` SHA-256 `937450db…c493`（57 796 B），与 `VENDORED.md:28-29`、`vendor_lock.rs:3-4` 常量一致；全仓 grep `node-pty|@xterm|node-addon-api`：`adlo/pnpm-lock.yaml`、`adlo/frontend/package.json`、`adlo/e2e/package.json`、`adlo/frontend/src/**`、`adlo/pnpm-workspace.yaml` 均零命中；`adlo/scripts/data/npm-license-cache.json:1228` 仍有 `@xterm/addon-webgl@0.19.0` 历史缓存条目（见记录不修）。
- 交叉核对（只读上下文）：`adlo/crates/ghostty-vt/tests/vendor_lock.rs` 归属 rust-ghostty-vt，但为验证上轮项与 S4 打包锁一并核对；`VENDORED.md:31` 所称「版本构建信息」由 `adlo/crates/ghostty-vt/src/sys.rs:204-209` 的 `version_and_build_info_match_pinned_release`（断言 `1.1.0` 与 major/minor/patch）实际覆盖，无事实漂移。
- `claims-r1-rev3.md` 列出的绝对断言全部位于 `adlo/src-tauri/resources/libghostty-vt/x64/include/ghostty/**`，为官方 1.1.0 上游头文件逐字节 vendored（MIT，本轮未改写），不属于本仓自写注释；rev3 变更的 `pnpm-workspace.yaml` 无新增注释断言。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，`pnpm-workspace.yaml` 残留无生产者的 `allowBuilds: node-pty: true`）— **已关闭**。`adlo/pnpm-workspace.yaml:4-9` 现仅保留 `edgedriver: false`、`esbuild: true`、`geckodriver: false`，连同其说明注释；diff `adlo_pnpm-workspace.yaml-r1-rev3.diff:5-9` 仅删除 `node-pty: true` 一行。删除性验证：`node-pty@1.1.0` 与 `node-addon-api@7.1.0` 已不在 `adlo/pnpm-lock.yaml`，`adlo/frontend/package.json`、`adlo/e2e/package.json` 与 `adlo/frontend/src/**` 均无 `node-pty` 声明或导入，删除该白名单不影响任何现存原生构建；保留的 `esbuild: true` 仍是 Vite 构建所需。
- 上轮 rev2 的 F1–F3 均已在前轮关闭并沿用；rev2 报告 F1（node-pty 白名单）为本轮唯一待复核项，现已关闭且未引入回归：`installer-hooks.nsh:1,9,11-27` 头注释与三个宏（POSTINSTALL 复制 DLL/PREINSTALL 与 PREUNINSTALL 结束 sidecar/PREUNINSTALL 删除 DLL）逐句相符；`tauri.conf.json:60-66` 资源清单含 DLL 与 LICENSE；`vendor_lock.rs:55-66` 分宏断言 CopyFiles 源/目标与 Delete；`VENDORED.md` 哈希与实算一致。

## 新增发现

- 无。rev3 唯一变更（删除 `pnpm-workspace.yaml` 的 `node-pty` 构建白名单）为纯失效配置清理，未触及构建依赖、声明生成物或运行时打包路径，未见 Spec 或 Standards 回归。

## 记录不修

- `.agents/skills/desktop-e2e-wdio/references/wdio-tauri-setup.md:121-132`（及 `.opencode`/`.trae` 镜像）的 `pnpm-workspace.yaml` 节选仍列 `node-pty: true`：属技能文档（非源码/代码注释），按 review-brief §2 不进入 R1 主表，留 P5 同步三目录镜像。
- `adlo/crates/ghostty-vt/tests/vendor_lock.rs:67` 的 PREINSTALL 断言较宽松（`DetailPrint` 文案即可满足）属前轮记录不修项，PREINSTALL 结束 sidecar 为迁移前既有逻辑、本轮未改动，按 rev≥2 收敛约定保留。
- `adlo/scripts/data/npm-license-cache.json:1228` 的 `@xterm/addon-webgl@0.19.0` 为本地生成缓存而非依赖声明，不影响声明输出，沿用前轮记录留待自然刷新。
- 进展文件、ADR/GLOSSARY 与文档同步归 P5，不在本轮范围。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
