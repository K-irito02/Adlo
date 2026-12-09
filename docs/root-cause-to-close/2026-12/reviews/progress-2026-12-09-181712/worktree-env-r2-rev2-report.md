## 范围

- scope：worktree-env | phase：r2 | rev：2
- 文件：`adlo/scripts/worktree-env.mjs`、`adlo/scripts/worktree-env.test.mjs`、`adlo/scripts/worktree-registry.mjs`、`adlo/scripts/worktree-registry.test.mjs`
- 只读 `.review-diffs/*-r2-rev2.diff` 与本轮工作区源码，未跑 git 命令；按简报禁令未跑测试套件，结论为删除性推演。
- 本轮为 R2 rev2 定向复核：只验证 r2-rev1 的 F1 是否关闭，以及该修复是否引入回归/契约错误。
- 未启动 dev server / 浏览器，无残留进程、无端口占用。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 [low/死代码] `staleTakeoverHint` 的冗余 `sessions.length === 0` 守卫：**已关闭**。
  - 实读 `adlo/scripts/worktree-registry.mjs:165-172`：守卫三行已删除，首行即 `const oldestAgeMs = Math.max(...sessions.map(({ ageMs }) => ageMs));`，随后 `if (oldestAgeMs < thresholdMs) return null;`。
  - 空数组路径推演：`Math.max(...[])` 得 `-Infinity`，`-Infinity < thresholdMs`（默认 12h，且 `TAKEOVER_HINT_AFTER_MS` 恒正）为真 → 返回 `null`，与原守卫返回值一致；`Math.max` 无副作用、不抛错，故删除后无可观测差异。
  - 回归锁：`worktree-registry.test.mjs:86` 新增 `assert.equal(staleTakeoverHint([]), null)`，与 rev1 建议一致；该断言在“守卫被误加回”时仍会通过，但空数组分支的返回语义已被显式锁住（删除性推演：删掉整段阈值判断会让本断言变红）。
  - 相邻 `activeClaimMessages` 的空数组守卫（`:176`）保留且必要：删掉它会让空集合产出基础消息，属另一个守卫，未被一并误删。
  - 未发现被本次删除掩盖的其它读者：`staleTakeoverHint` 仅被 `activeClaimMessages`（`:182`）调用，调用前已在 `:176` 处理空数组。

## 新增发现

- 无。本轮未发现上一轮主表未关闭项，也未发现该守卫删除引入的回归或契约错误。

## 记录不修

- `staleTakeoverHint(sessions, thresholdMs = TAKEOVER_HINT_AFTER_MS)` 的 `thresholdMs` 无调用方传值（Speculative Generality）；删参数会改动 helper 公共契约，R1/R2 已多次记录，留后续决策。
- 同函数 `Math.max(1, Math.floor(oldestAgeMs / 3_600_000))` 的钳制在默认 12h 阈值下不可达，随 `thresholdMs` 保留。
- `staleTakeoverHint` 注释「活跃占用达到 12h 时…」在传入自定义 `thresholdMs` 时严格说是「达到阈值」；默认路径与实现一致，属可选措辞微调。
- `worktree-env.test.mjs` 仍是源码文本断言（三条 `assert.match`），锁 helper 调用/消息遍历/退出码 2，锁不住分支可达性；行为契约由 `activeClaimMessages` 单测覆盖，spawn 式 CLI 测试留待后续。
- 12h hint 走池级 `--reap`，会把其它工作树同龄 active 条目一并暂停，且阈值低于本模块 24h stale 定义；属已批准规格（文案要求先询问用户），reaper 尚无 worktree scope 参数。
- `formatForeignSession` 对 <1h 占用显示 `(active, just now)`，措辞略拗口，属 `formatAge` 既有行为。
- `formatForeignSession` 的 `record.session ?? name` 回退在缺 `session` 时显示注册表文件名（含 `.json`），pre-existing。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
