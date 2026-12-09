## 范围

- scope：ui-probe
- phase：r2
- rev：2
- 审查文件：`adlo/scripts/ui-probe.mjs`、`adlo/scripts/ui-probe.test.mjs`（只读 `adlo_scripts_ui-probe.mjs-r2-rev2.diff`、`adlo_scripts_ui-probe.test.mjs-r2-rev2.diff`；未跑 git 命令、未跑测试、未启动 dev server / 浏览器，无端口占用）。
- 本轮为 R2 清理复审：只验证上轮 F1 的关闭情况与其是否引入回归；R1/R2 rev1 已定结论的功能项不复审。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，死代码：`selectPageTarget` 的 `if (!preferredUrl) return false` 与 `waitForPageTarget` 的 `!preferredUrl` 项不可达）→ **已关闭**。
  - 证据 1：`adlo/scripts/ui-probe.mjs:322-328` 的 `match` 已无该早退，函数体只剩 `normalize`/比较；`preferred` 仍由 `:329` 的 `preferredUrl ? candidates.find(match) : null` 三元守卫，`match` 只在 `preferredUrl` 非空时被调用。
  - 证据 2：`:347` 已为 `if (page && (!requireMatch || matched))`；唯一调用点 `:491-496` 传 `preferredUrl = options.url`、`requireMatch = attach && Boolean(options.url)`，`requireMatch` 为真必然蕴含 `preferredUrl` 非空，故删除 `!preferredUrl ||` 对所有输入等价。`waitForPageTarget` 未导出，全 `adlo/**/*.mjs` 仅该一处调用。
  - 证据 3：两轮快照逐行对比，rev2 相对 rev1 在 `ui-probe.mjs` 只差这两处守卫删除（其余仅为 hunk 行号偏移与末尾换行）；`ui-probe.test.mjs` 的 diff 完全一致，无测试锁残留。
  - 回归核对：`selectPageTarget` 的四种输入（`:5174` 命中、`:5174/` 命中、`:9999` 未命中回退、空串回退）输出未变；删除性推演说明该删除不改变任何断言结果——对等价死代码清理而言属预期，不记为「测试失效」。错误路径（`:355-360`）的 `preferredUrl` 判断与 `available` 展示逻辑未受影响。

## 新增发现

- 无。

## 记录不修

- `waitForPageTarget` 的 `available` 在 `preferredUrl` 为空（`--attach` 不带 `--url`）时收集但不会被拼进错误消息（`:359` 仅在 `preferredUrl` 非空时附加）：属可选诊断强化，不影响判定逻辑。
- `selectPageTarget:310-312` 与 `waitForPageTarget:344-346` 重复同一 page-target 过滤谓词；提取共享谓词属可选去重（R2 rev1 已记录）。
- `--eval`/`--eval-file`、`--eval-after-load`/`--eval-after-load-file`、`--attach` 与 `--port`/`--headed` 同时给出时的静默优先级：R1 rev2/rev4 已记录为参数互斥体验项，维持不修。
- attach 的 viewport / reduced-motion 清理是「清除 override」而非还原外部原有 override：R1 rev2 已记录为可选强化，维持不修。
- 接线锁仍为源码文本匹配（注释掉调用仍会命中）：R1 rev4 已记录为可选强化，维持不修。
- 头注释「无法序列化时输出 null」严格只覆盖 `Runtime.evaluate` 返回 `undefined`（循环引用会先抛错）：R1 rev2 已核可该措辞，维持不修。
- rev1 建议在参数注释注明 `requireMatch` 仅在给定 `preferredUrl` 时有意义，本次未加注释；现无相反注释，无漂移，属可选文档强化。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
