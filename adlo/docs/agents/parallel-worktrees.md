# 并行 worktree、多代理与工具经济性约束

本文承接 `AGENTS.md` 的硬规则，给出可执行流程；细节命令见 `adlo/scripts/README.md`。

## 1. Worktree 池与磁盘

- 最多保留 **2 个可复用 worker worktree**（另加主 `slot-1` 与只读 `slot-2`）。不要为每个切片新建 worktree。
- 复用方式：在干净 worker 上 `git switch -C adlo-<task> slot-1`，保留该 worker 的 `adlo/target` 作为增量缓存；任务合并后把 worker 切回 `slot-1` 或继续分配给下一个任务。
- **不要**让多个不同分支共享同一个 `CARGO_TARGET_DIR`：Cargo 可能复用旧增量产物导致协议字段/依赖不匹配（2026-01 实际遇到）。每个 worker 使用自己的 `adlo/target`；超大 target 由清理 worker 释放，而不是共享 target。
- 每个切片合并进 `slot-1` 且测试通过后立即运行：
  ```powershell
  cd adlo
  node scripts/worktree-gc.mjs           # dry-run，报告可回收与 worker 数量
  node scripts/worktree-gc.mjs --apply   # 删除已合并且干净的 worker + target + 分支
  ```
  `--max-workers 2` 时超出会在 stderr 提示；`--keep=name1,name2` 保留；`--force` 仅用于明确丢弃未提交改动。
- 脚本自身回归：`adlo/scripts/scripts.test.mjs` 覆盖 worktree 路径归一化、已合并/未合并筛选、budget 提示、file-size guard 与 run-logged。

## 2. 多代理 / 分支合并约定

- 子代理开工前从最新 `slot-1` 建分支；完成实现后、最终报告前必须执行 `git merge slot-1` 并解决冲突（或在独立 worker 上 rebase），确保不是基于过期主线交付。
- 共享文件每次只允许一个并行分支修改（或串行化）：`adlo/crates/adlo-protocol/src/lib.rs`、`adlo/crates/adlo-server/src/lib.rs`、`adlo/crates/adlo-server/tests/contract.rs`、`adlo/rune-app/src/app/update/{action,effect,mod,shared}.rs`、`adlo/rune-app/src/transport/mod.rs`、`adlo/rune-app/src/i18n.rs`、`adlo/rune-app/src/app/state.rs`、`adlo/rune-app/src/shell/mod.rs`。其余模块可按文件所有权并行。
- 新功能优先落在独立子模块（如新的 `view/`、`update/` 子文件），避免直接向大文件追加；保持 `re-export` 以兼容已有测试路径。
- 子代理最终报告只给：提交 hash、改动文件/API、测试数与关键证据、未完成残差；不要贴大段源码/diff/原始日志。
- 分支只提交本地 `slot-1`；不 push，不改 `main`/`slot-2`，除非用户明确批准。合并后清理 worker。

## 3. 工具经济性与上下文卫生

- 长命令/大输出统一通过 `node adlo/scripts/run-logged.mjs --name <name> -- <command...>`（完整输出落 `adlo/target/logs/<name>.log`，终端只回显最后 N 行，可 `--tail`/`--timeout`）。
- 内循环用 `node scripts/check.mjs --fast` 或指定 crate 测试；完整 `node scripts/check.mjs` 只在批次收口运行并归档日志。
- 查询代码用 `grep`/`read` 的 limit/offset，避免 `Get-Content` 整文件、`git diff` 全量打印或对大型文档 `Select-String` 输出全文。
- Live 运行先 build 一次，之后 `node scripts/live.mjs --spec ... --no-build`；CEF feature 构建（`cargo build -p adlo-browser-engine --features cef`）不进入默认门禁。
- 子代理/工具结果保持摘要化，防止单条消息上下文峰值（Retro 持续观察到 535k–592k input token 峰值；本轮仍有 1025 次 shell 与 3.9 MB 级输出）；超过 ~40 行输出优先落盘再 tail，读取大文档按标题/行区间截取。

## 4. 文档编辑与单一事实源

- `AGENTS.md` 只保留导航指针、硬规则和极简当前状态；切片历史/实现细节只在 `adlo/docs/parity/feature-ledger.md` 与对应 `issues/*.md`/`spec.md` 写一次，避免在 `docs/README.md`、`oracle/README.md`、`AGENTS.md` 重复复制。
- 更新长中文文档段落时避免超长单行精确匹配：使用短锚点、先读局部再编辑，或分小段追加；如果多处需要同步摘要，只保留一个权威处并用指针。
- `edit` 报 `oldString` 不匹配时不要原样重试：重新读取目标块（尤其子代理合并或他处改动后），改用更小的唯一锚点；同一文件改动保持单写者。
- 新增 ledger Round 条目用多行子 bullet（每条聚焦一个主题），避免单行超过数百字；历史超长行在后续拆分时只减不增。
- 内部源码/文档引用使用相对路径；跨技能固定路径（如 session evidence）统一指向 `adlo/docs/agents/session-evidence.md`。

## 5. 自动化护栏

- 每个完整批次：`node adlo/scripts/check.mjs`（包含 file-size guard、fmt、clippy、workspace tests、脚本测试、wasm、scene smoke、golden）；CI 工作流 `.github/workflows/check.yml` 在 push（`slot-1`）/PR 运行 `node adlo/scripts/check.mjs --skip-golden`（无匹配 GPU 的 hosted runner 跳过截图 golden；测试/wasm/构建/scene smoke 照跑），并配置 30 分钟超时、Rust target 缓存与同分支并发取消；截图 golden 保留在本地全量门禁。
- 可安装本地 pre-commit hook：`git config core.hooksPath .githooks`（`.githooks/pre-commit` 运行 `node adlo/scripts/check.mjs --fast` 与脚本测试）。
- 文件大小规则：`scripts/check-file-size.mjs` 强制新生产 `.rs` 文件 ≤800 行；现有超限文件冻结于 `scripts/file-size-baseline.json`（只允许减小/拆分，不能增长），拆分后请同步从 baseline 移除。
- UI key/文案改名会同时触发 `scripts/golden.mjs`/`scene-smoke.mjs` 回归；改 UI key 后至少运行 `node scripts/scene-smoke.mjs --only <domain>`，批次结束运行完整门禁。
