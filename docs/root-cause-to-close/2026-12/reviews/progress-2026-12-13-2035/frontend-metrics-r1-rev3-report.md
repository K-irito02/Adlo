## 范围

- scope：frontend-metrics
- phase：r1
- rev：3
- 文件（本 scope 归属，`manifest-r1-rev3.md` 的 `## Scope changes` 标记「有变化，需要复审」）：
  - `adlo/frontend/src/app/utils/appPerfMetrics.ts`（新增，176 行）
  - `adlo/frontend/src/app/utils/__tests__/appPerfMetrics.test.ts`（新增，62 行）
- 本轮改动判定：rev3 的 `appPerfMetrics.ts` 快照 6261 B，rev2 为 6256 B，差值 5 字节恰为 `MAX_` → `MAX_PERF_`；逐节对照后仅 `:109` 一行文本不同。测试快照与 rev2 同尺寸（2247 B），行内容一致。工作区源码 `:109` 已含 `MAX_PERF_SAMPLES`，与快照一致。
- 方式：只读源码 + 删除性推演（未运行测试套件、未启动 dev server / 浏览器 / CDP，未占用端口）。上下文只读核对：`main.tsx`（副作用导入）、`terminalPerfCounters.ts`（`:1-40` 无顶层定时器/落盘）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（low，注释引用失效常量名）— 已关闭。**
  - `:109` 现为「开始按间隔采样（环形缓冲保留 `MAX_PERF_SAMPLES` 条；10 s 间隔约覆盖 2 小时）。」，与 `:38 export const MAX_PERF_SAMPLES = 720;` 一致。
  - 失效引用清零：`grep MAX_SAMPLES` 在 `adlo/` 下 0 命中；`MAX_PERF_SAMPLES` 共 7 处命中（实现 `:38`/`:109`/`:116`/`:121`，用例 `:3`/`:53`/`:56`），无残留旧名。
  - 同句其余承诺复核（未随改名放松）：`:115-124` 初始入队后 `while` 裁剪、interval 回调单条裁剪，两步各自维持长度 ≤ 720，上限承诺成立；`720 × 10 s = 2 h`，覆盖时长的算术正确。

## 新增发现

- 无。本轮为注释内的常量名更正，无行为变更，也未触碰 `:16-18`、`:66`、`:91` 三处绝对断言；复核其断言仍成立：`ensureObservers()` 唯一直接调用点是 `:93`，`startPerfSampling` 经 `:115` 间接调用，模块顶层只有 `:174-176` 的全局 API 安装，无定时器 / observer / 落盘。

## 记录不修

- rev1 / rev2 记录项本轮未变，维持原判断：默认路径「零定时器」无专门锁用例（头注释断言可由代码证明，但若有人把 `ensureObservers()` 提到模块顶层，现有 4 条用例都不会变红）；`Number.isFinite` 回退使字符串入参 `'5000'` 由 5000 ms 变为 10 000 ms（签名本为 `number`，返回值可观测）；用例 4 未断言「重复 `start()` 只保留一个 interval」；用例 1 的 `pool.size >= 0` 恒真；lag 定时器 / observer 无 `dispose()`；`resetPerf()` 不清 `lastLagMs` 也不停 `sampleTimer`；`perfSamples()` 浅拷贝；`performance.memory` 缺失路径无用例；`window.__adlPerf` 未冻结；最小化 / 休眠后的 lag 尖峰。
- `MAX_PERF_SAMPLES` 的导出仅被用例引用，但常量同时是实现的裁剪阈值，导出使用例引用同一上限而无需复制 `720`，属合理而非死代码。
- `docs/performance/v0.1.6-terminal-perf-test.md` 只写「保留 720 条」、不引用常量名，本轮改名不影响（文档属 P5）。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
