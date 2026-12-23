## 范围

- scope：scripts
- phase：r1
- rev：4
- 审查文件：`adlo/scripts/worktree-{disk,env,registry,session,sessions}.mjs` 及对应 `.test.mjs`（共 10 个；完整 diff 对 base `d05af5def`）。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-23-202553.md` 事项 1–4。
- Spec 结论：四项需求均已落地且与进度决策一致（stale 他人 claim 仅打印 NOTE、不阻塞 `env` / `claim` / `check` / `clean`；`STALE_AFTER_MS = 24h` 单一阈值、`>=` 边界、reap 默认 24h 且不再拼 `--older-than`；报告按 `--include-*` 按需测量、`--clean` 只测待删 payload、`--dry-run` 不扫大小；`usageText()` 补齐跳过条件、stale NOTE 与 `--force` 用户批准说明），未发现缺失实现、范围蔓延或实现错位。rev4 相对 rev3 仅删除 `worktree-disk.mjs` `payload` 条目的三处只写字段，其余 9 个文件快照逐字节一致；`tests-r1-rev4.md` 与 `tests-ack-r1-rev4.md` 的 16 条新增/改名用例断言与源码对应，删除性推演成立。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 [low] 死代码 — 已关闭。`worktree-disk.mjs:367`、`:370`、`:373` 的 `payload.push` 已改为只写 `{ name, bytes }`，三处 `path` 属性均已删除；`payload` 的全部消费点仍为 `:376` `payload.length`、`:382-384` `item.name`、`:389` `item.name` / `item.bytes`、`:390` `item.name`、`:391` `item.bytes`；真实删除仍使用闭包变量 `target` / `nodeModules` / `state`（`:400-405`），`worktree-disk.test.mjs` 对 `plannedBytes` / dry-run 输出 / 删除结果的断言均未受影响。

## 新增发现

- 无。

## 记录不修

- `worktree-env.test.mjs` 两条既有 `fs.readFileSync` 源码正则用例（缺失 registry 提示、`--all` 技能漂移接线）：沿用既有测试，不属本轮新增接线；本轮新增的 env 行为已由两个临时 git 工作树子进程用例覆盖。
- `worktree-env.test.mjs` own 优先断言依赖 `readdirSync` 返回顺序（当前 Windows/NTFS 按名排序并已实跑 RED）：测试夹具文件名 `a-foreign.json` / `z-mine.json` 保障顺序，行为已验证。
- `worktree-disk.mjs:35-40` 头注释句式压缩；`usageText()` `:461-465` 已分开表述报告扫描与 `—` / `0 B` 规则，与 `describeWorktree` / `optionalSize` 实现一致。
- `worktree-session.mjs:279-281` stale NOTE 读取 `entry.record.session` 未回退 `entry.name`，与同文件既有取值方式一致；`worktree-registry.mjs` 的 `staleClaimNotices` 不再直接读取 null 字段。
- `staleClaimNotices` 对理论 null 不兜底：`stale` 非空才进入主体，`staleTakeoverHint(stale)` 有至少一条 stale 记录，无生产路径返回 null。
- `docs/**`、治理文档与进度文件事实/措辞同步留 P5 统一处理，不在 R1 需修复项范围。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
- critical：0
- high：0
- medium：0
- low：0
