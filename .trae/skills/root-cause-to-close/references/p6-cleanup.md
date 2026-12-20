# P6：清理 + 总结

**顺序铁律：** 最后一次分级测试 / 全量门禁通过后，再清理与总结提交；门禁返工产生新增改动时，先重建快照并重跑同范围审查，清理前确保改动已验证（清理删除快照后无法复审）。

## 6.1 清理（预授权，无需再问；先用读取确认存在，年龄按 `LastWriteTime`）

- [ ] 两处 `.adl-logs/`（仓库根与 `adlo/`）超 7 天文件 + 本次运行残留的 `debug-logs*`。清单用非递归命令（`Get-ChildItem -Recurse` 被 shell 权限拒绝）；**保留最新一份 `adl-server-logs*.txt`**——retro 与收尾排查要用它复核运行时 ERROR。管道直接喂 `Remove-Item` 在部分 harness 会被拒，改用显式路径：
  ```powershell
  $cut = (Get-Date).AddDays(-7)
  $keep = (Get-ChildItem adlo/.adl-logs -Filter 'adl-server-logs*.txt' -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1).FullName
  foreach ($f in Get-ChildItem .adl-logs -File -ErrorAction SilentlyContinue) {
    if ($f.LastWriteTime -lt $cut -or $f.Name -like 'debug-logs*') { Remove-Item -LiteralPath $f.FullName -Force }
  }
  foreach ($f in Get-ChildItem adlo/.adl-logs -File -ErrorAction SilentlyContinue) {
    $stale = $f.LastWriteTime -lt $cut -or $f.Name -like 'debug-logs*'
    $oldServerLog = ($f.Name -like 'adl-server-logs*') -and ($f.FullName -ne $keep)
    if ($stale -or $oldServerLog) { Remove-Item -LiteralPath $f.FullName -Force }
  }
  ```
- [ ] `debug-logs*.txt`、`debug-logs-browser*.txt`、`adl-server-logs*.txt` 运行残留。
- [ ] 根 `test-artifacts/` 超 3 天临时文件。
- [ ] `grep` 确认 `[DBG-` 诊断前缀清零；有残留先删。
- [ ] 运行 `node adlo/scripts/archive-review-reports.mjs --progress <progress.md> --cleanup`：归档最后一轮 `*-report.md` → 校验报告格式 → 校验 P6 归档门 → 删除 `.review-diffs/`。禁止把拷贝与 `Remove-Item .review-diffs` 链在同一 shell 命令里；若不用 `--cleanup`，必须先手动跑 `node adlo/scripts/check-review-gate.mjs --phase p6 --progress <progress.md>` 通过后再删快照。
- [ ] 用过 `playwright-cli`：`close-all` 关闭残留会话，删除仓库内 `.playwright-cli/` 与测试截图；Temp 产物整批删除。
- [ ] 收尾提交前若只有文档 / 进度 / 归档变化（最后代码改动后的完整门禁已通过），不重复跑 `check:repo` / `check:changed`；跑 `pnpm --dir adlo run check:docs-links`、`check:docs-index` 与 `check:stale-terms` 等文档快检即可。若 P6 又改了非文档文件，按顺序铁律回到完整门禁与复审。

**边界：** 上述「本技能自有临时产物」才属预授权；`.run-logs/`、`diagnostic-logs/`、发布态 `<数据根>/logs/` 及被跟踪文件需另行询问。删除未提交源码 / 他人改动 / 被跟踪文件、或 `cargo clean` 等破坏性操作前，必须先问用户。

## 6.2 提交

- `git status` 确认只含本轮改动；按 `type(scope): summary` 提交（scope：`core/frontend/rust/stores/browser/terminal/ipc/docs/deps/tooling`）。
- 进度文件只记录本次提交的 subject；最终 hash 在提交完成后的会话总结中报告，不写进正在创建的同一次提交，避免 amend 后 hash 自引用。
- 提交信息可简述根因 / 修复要点（及关联 issue），便于后续排查；含中文或特殊字符时用 `git commit -F <文件>`。
- 不 `push`（由用户执行或明确批准）；不绕过 pre-commit（不用 `--no-verify`）。

## 6.3 总结（只读进度文件生成）

1. 总表每个单元格只写**一行短结论**（状态图标 + ≤20 字；不换行、不含 `|`、不写括号长说明）。
2. 轮次、数量、hash、理由等细节放表下条目，一行一条。
3. 子代理转写与索引另起段落，不进表。

```markdown
## 收尾完成

| 步骤     | 结果                       |
| -------- | -------------------------- |
| 事项     | ✅ N 项已确认 / M 项待确认 |
| 审查     | ✅ R1 x 轮 + R2 y 轮零问题 |
| 日志     | ✅ 无未解 ERROR            |
| 质量检测 | ✅ 通过（受影响范围）      |
| 文档同步 | ✅ 更新 N 个               |
| 领域模型 | ✅ GLOSSARY / ADR 已核对   |
| 清理     | ✅                         |
| 提交     | ✅ <hash> <subject>        |

- 审查：R1 首轮结论…；R1 复审…；R2…；共 N Agent。
- 日志：诊断前缀 / 日志年龄 / 保留项。
- 质量检测：前端文件数 / 用例数；Rust clippy / 单测。
- 文档同步：更新文件列表；其余类别无需理由。
- 清理：删除项；保留项及理由。
- 提交：完整 hash + 分支状态。
- 子代理报告转写：…（报告路径索引附后）。
```

**Exit criteria：** 清理清单全部勾选、提交完成、总结表已按模板输出。
