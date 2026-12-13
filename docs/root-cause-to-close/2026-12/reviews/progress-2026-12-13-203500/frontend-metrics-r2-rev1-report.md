## 范围

- scope：frontend-metrics
- phase：r2
- rev：1
- 文件（`manifest-r2-rev1.md` 的 `## Scope ownership` 归属，共 2 个）：
  - `adlo/frontend/src/app/utils/appPerfMetrics.ts`（新增，176 行）
  - `adlo/frontend/src/app/utils/__tests__/appPerfMetrics.test.ts`（新增，62 行）
- 与 R1 的关系：本 scope 两份快照与 R1 rev7 逐字节相同（SHA256 前缀 `C6498B7F…` / `747B367E…` 一致），即 R1 收尾后这两个文件没有任何改动；本轮按 R2 清理口径重新过一遍，不另跑门禁。
- 方式：只读源码 + 删除性推演（未运行测试套件、未启动 dev server / 浏览器 / CDP，未占用端口）。
- 上下文只读核对：`main.tsx:7`（全仓唯一 import，且是副作用导入 `import './app/utils/appPerfMetrics'`）、`terminalPerfCounters.ts`（`snapshotTerminalPerf` 形状与 `resetTerminalPerf` 语义）、`vitest.config.ts:33`（`environment: 'jsdom'`）、R1 三份报告。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

R1 最终报告（rev3）为零问题；历史三条 finding 本轮复核仍为已关闭（行号为当前工作区源码）：

- **R1 F1（medium，注释漂移）— 保持关闭。** 头注释 `:22-24`「默认路径（未调用 snapshot()/start() 时）：只有计数器自增，不建定时器、不挂 observer…首次调用 snapshot() 或 start() 才挂 longtask observer 与 1 s 事件循环滞后采样」与实现一致：`ensureObservers()` 唯一直接调用点是 `:93`，`startPerfSampling` 经 `:115` 的初始 `snapshotPerf()` 间接触发；模块顶层只有 `:174-176` 的全局 API 安装，无定时器 / observer。
- **R1 F2（low，环形缓冲越界）— 保持关闭。** `:116-118` 初始入队后 `while` 裁剪、`:121-123` 回调内 `if` 裁剪各自维持 ≤ 720。删除性推演：删掉 `:116-118`，用例 4 的 `MAX_PERF_SAMPLES + 5` 次 `start()` 把长度推到 725 > 720，`appPerfMetrics.test.ts:56` 变红。
- **R1 F3（low，NaN 绕过钳制）— 保持关闭。** `:112-114` 的 `Number.isFinite` 回退；删掉该分支则 `startPerfSampling(Number.NaN)` 返回 NaN，`appPerfMetrics.test.ts:52` 变红。

## 新增发现

- 无。R2 的四类清理对象（死代码 / 冗余守卫 / 多余的防御 / 应删或降级的诊断日志）逐项核对见下节，均不构成需修复项。

## R2 清理专项核对

**(1) 无调用方的导出 / 字段**

- 五个函数导出 `snapshotPerf` / `startPerfSampling` / `stopPerfSampling` / `perfSamples` / `resetPerf` 都有消费方：同时被 `:150-155` 的 `window.__adlPerf` 引用、被用例 import。模块由 `main.tsx:7` 副作用导入，运行时唯一入口是全局对象（头注释 `:7-20` 的设计），非死代码。
- `PerfSample`（`:23`）是唯一零 import 的导出：全仓 grep 只命中定义本身，无任何类型消费方；但它是类型导出、零运行时足迹，同时充当调试载荷的形状说明，删 `export` 不改变任何行为/事实 → 记「记录不修」。
- 字段均有人消费：`at` / `uptimeMs` / `heapUsedMb` / `heapTotalMb` / `domNodes` / `longTaskCount` / `longTaskTotalMs` / `longTaskMaxMs` / `eventLoopLagMs` / `terminals` 全由 `snapshotPerf`（`:92-107`）产出，经 `window.__adlPerf.snapshot()` 交给排障脚本；`help.usage`（`:161`）明确该序列是 JSON 友好的采样序列，属「仅用于排障且确有消费路径」，不按死字段处理。
- `MAX_PERF_SAMPLES`（`:38`）导出仅被用例引用，但它同时是实现的裁剪阈值，用例引用同一常量以避免复制 `720`；R1 已判合理，维持。
- `help`（`:156-170`）不是代码读取的死字段，而是给 CDP 操作者的运行时说明书：`usage` 五条与 `:150-155` 暴露的五个方法一一对应，`enableInRelease` 四条（`:165-168`）与头注释 `:8-13` 的开启步骤逐字一致，当前无漂移。

**(2) `ensureObservers` 的重复初始化判断是否必要**

- `:48` 的 `longTaskObserver === null` 与 `:65` 的 `lagTimer === null` 都不是多余守卫：`snapshotPerf` 每次采样都调用 `ensureObservers()`（`:93`，`startPerfSampling` 的 interval 回调经 `:120` 每 tick 一次），去掉任一判断都会在每次采样新建 observer / 定时器——observer 叠加会重复累计 longtask，定时器叠加会出现多个 1 Hz tick。
- `:48` 的 `typeof PerformanceObserver !== 'undefined'` 也非纯装饰：它是「无该 API 的环境不抛 `ReferenceError`」的唯一出口（`catch` 只覆盖构造/`observe` 抛错，不覆盖标识符不存在），且 jsdom（`vitest.config.ts:33`）对 `PerformanceObserver` 的实现并不完整。按 brief「正当错误处理 / 系统边界校验不标」，不列为多余防御。
- 唯一可讨论处：`:60-63` 的 `catch` 把 `longTaskObserver` 重置为 `null`，于是「有 `PerformanceObserver` 但不支持 `longtask`」的运行时（Firefox/Safari 浏览器模式）每次采样都会重新构造并再次抛错被吞（本模块不写日志，无噪声输出）。属既有错误处理分支，影响仅限已显式开启采样的会话 → 「记录不修」。

**(3) 根因修后多余的防御**

- `:116-118` 的 `while` 裁剪不是「F2 修好后多余」：`start()` 可在缓冲已满（720）时再推入一条，删除即用例 4 变红（见上轮 F2 推演），仍在守护上限。
- `:112-114` 的 `Number.isFinite` 回退必要：`Math.max(NaN, 1000)` 仍为 NaN，`setInterval(fn, NaN)` 按规范折算 0 ms。
- `:100` 的 `typeof document === 'undefined'` 与 `:174` 的 `typeof window !== 'undefined'` 当前环境（浏览器 / jsdom）下分支不可达，但属模块级环境边界校验、零成本，按 brief 不列。
- `:129` 的 `sampleTimer !== null` 判断技术可省（`clearInterval(null)` 本身无操作），属纯风格、便于类型收窄，不列。

**(4) 应删 / 降级的诊断日志**

- 两个文件内没有任何 `console.*` / `debugger` / `TODO` / `FIXME` / `eslint-disable`（grep 0 命中）。本 scope 的诊断输出只有按需调用的 `window.__adlPerf` 快照，默认路径零日志，与头注释 `:22-23`「不写日志、不落盘」一致，无需删除或降级。

**(5) 测试是否与实现重复**

- 四条用例断言的都是可观测行为（快照形状、全局 API 存在、fake timers 下的条数与停止、上限与 NaN 回退），没有复制实现的裁剪逻辑或手抄常量（用例 4 引用 `MAX_PERF_SAMPLES`）。用例 3（删初始入队 / 删 `stopPerfSampling`）与用例 4（删 `while` 裁剪 / 删 `Number.isFinite` 分支）的删除性推演均会变红，不是空断言。
- `appPerfMetrics.test.ts:18` 的 `expect(pool.size).toBeGreaterThanOrEqual(0)` 恒真（R1 已记、非本轮引入）；同用例 `frameCount === 0` 与 `sessions` 数组断言仍有效，故不重复计为 finding。

## 记录不修

- `PerfSample`（`:23`）的 `export` 无类型消费方：类型导出零运行时代价，作为调试载荷形状说明保留；若日后要收紧 API 面可去掉 `export`，不改任何行为。
- 头注释 `:8-13` 复述了 `help.enableInRelease`（`:165-168`）的四条命令，两处当前逐字一致；改写为「开启方式见 `window.__adlPerf.help`」会削弱文件首屏可读性，保留复述（改动任一处需同步另一处）。
- `startPerfSampling` 的「push + 裁剪」在 `:115-118` 与 `:120-123` 各写一次（`while` / `if` 形态不同、语义相同）；R1 F2 建议的 `pushSample()` 抽提未落地，属可选去重。
- 不支持 `longtask` 的运行时每次采样重试 observer 构造（见专项核对 (2)），影响限于已开启采样的会话。
- R1 已记录且本轮未变：lag 定时器 / longtask observer 无 `dispose()`；`resetPerf()` 不清 `lastLagMs`、不停 `sampleTimer`；`perfSamples()` 浅拷贝；`performance.memory` 缺失路径与「默认零定时器」无用例锁定；`window.__adlPerf` 未冻结；用例 1 的 `pool.size >= 0` 恒真；用例 4 未断言重复 `start()` 只保留一个 interval；窗口最小化 / 休眠恢复后的 lag 尖峰。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
