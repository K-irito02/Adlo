## 范围

- scope：worktree-env | phase：r1 | rev：2 | base：HEAD
- 文件：`adlo/scripts/worktree-env.mjs`、`adlo/scripts/worktree-env.test.mjs`（新增）、`adlo/scripts/worktree-registry.mjs`、`adlo/scripts/worktree-registry.test.mjs`
- 只读 `.review-diffs/*-r1-rev2.diff` 与本轮工作区源码，未跑 git 命令；未跑完整测试套件。
- 实跑（仅用于确认本轮修复文件可运行）：`node --test scripts/worktree-env.test.mjs scripts/worktree-registry.test.mjs` → 9 pass / 0 fail；`prettier --check` 四文件 → All matched files use Prettier code style。
- 未启动 dev server / 浏览器，无残留进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（12h 阈值注释与边界用例）已关闭**：`worktree-registry.mjs:164` 注释改为「活跃占用达到 12h」，与实现 `if (oldestAgeMs < thresholdMs) return null`（`:170`）一致（恰好 12h 触发）。测试 `worktree-registry.test.mjs:85-95` 补了 `12h - 1 → null` 与 `12h → ...--older-than 12h`，删除性推演：把 `TAKEOVER_HINT_AFTER_MS` 改成 12.5h/20h 或把边界改成 `<=`，两条新断言各有一处变红，阈值已被钉住。
- **F2（`stale` 分支零覆盖）已关闭**：`worktree-registry.test.mjs:74-82` 新增 `stale: true, ageMs: 2d → "previous (active, 2d stale)"`。删除 `stale ? " stale" : ""` 后该断言变红；该用例仍是 `formatForeignSession` 的唯一生产者（`worktree-env.mjs:57`）的回归保护。
- **F3（CLI 接线无回归保护）已关闭**：用户可见行为抽成纯函数 `activeClaimMessages`（`worktree-registry.mjs:178-192`），测试 `:97-110` 覆盖空数组 → `[]`、`allowShared` 且 ≥12h → `[]`（不含 hint）、1h blocked → 仅基础消息、12h blocked → 基础消息 + hint；`worktree-env.mjs:82-88` 改为消费该 helper，仅当消息非空才 `process.exitCode = 2`。删除性推演：把 hint 移出 `!allowShared`、或删掉 `for…of` 打印 / `exitCode = 2`，分别由 registry 用例与新增 `worktree-env.test.mjs` 的源码断言变红。行为等价性核对：旧条件 `foreign.length > 0 && !allowShared` 与新条件 `claimMessages.length > 0` 在四种组合（空/非空 × allowShared 真/假）下判定完全相同，基础消息文案与打印顺序未变，`--all` 表仍照常输出。

## 新增发现

- 无。

## 记录不修

- `worktree-env.test.mjs` 是源码文本断言（`assert.match` 三条正则），不是行为级 CLI 测试：能锁住「helper 被调用 / 消息被遍历 / 退出码 2 存在」，但锁不住分支位置（例如把调用塞进不可达分支仍绿）。行为契约已由 `activeClaimMessages` 单测覆盖，代价更低的 spawn 式 CLI 测试留待后续按 `log-tail.test.mjs` 模式补。
- `formatForeignSession` 对 <1h 的占用显示 `(active, just now)`（`formatAge` 既有行为），措辞略拗口；属 rev1 已批准规格，非缺陷。
- `staleTakeoverHint` 的 `thresholdMs` 参数仍无生产调用方传值，`Math.max(1, …)` 在 12h 阈值下亦不可达；同为 rev1 记录的保留项（保留以便按场景收紧阈值）。
- `activeClaimMessages` 的基础消息字面量在实现与测试中各存一份；测试写死期望值属正常做法，不抽常量。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
