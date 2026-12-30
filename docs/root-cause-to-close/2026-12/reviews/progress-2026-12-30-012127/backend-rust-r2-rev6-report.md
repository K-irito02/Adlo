## 范围

- scope：backend-rust（`adlo/crates/**`、`adlo/browser-engine/**`、`adlo/resources/**`）
- phase：r2
- rev：6
- 审查对象：本轮 backend-rust 相对 r2-rev5 仅 `adlo/crates/server/src/handlers/storage.rs` 一个文件有差异（其余 backend-rust 快照 diff 与 rev5 逐字节相同），改动均为注释清理；定向核对 rev5 F1 的修复落点并回扫该文件残留的 frontend/壳层/shell/Tauri/设置页 引用。未运行测试套件，未启动任何 dev server / 浏览器 / 后台进程，未占用端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（handlers/storage.rs 仍以不存在的「前端区段」描述 tree-cache 失败语义）——已关闭**：`adlo/crates/server/src/handlers/storage.rs:170-171` 已改为“仍非绝对则 `InvalidInput` 拒绝建库（fail-loud：调用方返回错误，仅相对路径配置时触发，正常部署为绝对路径）”，不再出现「前端区段」消费方断言；同步删除 `:173-174` 的「壳层无 `--data-dir`」、`:219` 的 `T6 httpBridge`、`:347` 的 shell DTO 对比、`:1-10`/`:50-55`/`:105-109` 的 shell/frontend/设置页残留。文件内已无 `前端`/`壳层`/`frontend`/`shell` 字样（`grep -i` 仅命中 `:2` 的 `settings` 普通名词“tree-cache settings”，属端点语义）。行为与注释一致：`:177-185` 仅在 `tree_cache_store_dir()` 与 `paths.root` 均非绝对时返回 `AppError::InvalidInput`，经 `ipc::to_response` 回传调用方。新增改动未触及可执行逻辑或测试断言，无回归。

## 新增发现

- 无。

## 记录不修

- `adlo/browser-engine/README.md` 仍写 `shared_frame` / `shared_frames` 回退说明 → P5 按当前 CEF 实现同步文档（沿用 rev5）。
- `adlo/crates/browser/src/download_manager.rs` 的 `.lock().ok().map(|mut m| m.remove(...))` 风格问题保持不修（前轮已记录）。
- `adlo/rune-app/src/i18n_catalog.rs` 中 `treeCacheTtl*`、`firstRunRerun*` 等无 Rune 代码消费的死键属 rune-app/i18n 清理范围（非 backend-rust），供主代理转交 rune-app 或 P5（沿用 rev5）。

## 结论

- 需修复项：0（critical 0 / high 0 / medium 0 / low 0）
- critical/high/medium/low：0 / 0 / 0 / 0
