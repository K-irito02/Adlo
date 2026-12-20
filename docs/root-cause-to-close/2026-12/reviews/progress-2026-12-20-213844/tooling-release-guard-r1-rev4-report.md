## 范围

- scope：tooling-release-guard
- phase：r1
- rev：4
- 归属文件（3 个）：`adlo/frontend/dev/logFlags.mjs`、`adlo/scripts/release.mjs`、`adlo/scripts/check-release-guards.test.mjs`。
- 审查依据：`review-brief.md`、manifest r1 rev4、本 scope 的 3 份 rev4 快照、上轮报告 `tooling-release-guard-r1-rev3-report.md`（并参 rev2 报告）、需求真源进度文件、`tests-ack-r1-rev4.md`（仅参考）；规约读 `review-judgements.md`、`dev-rules.md`、`mandatory-testing.md`、`shell-encoding.md`、`adlo/AGENTS.md`、`.husky/pre-commit`。
- 只读上下文：`adlo/frontend/src/app/utils/appPerfMetrics.ts`、`adlo/frontend/package.json`、`adlo/frontend/.prettierrc`。
- 快照对比：`logFlags.mjs`、`release.mjs` 的 rev4 快照内容与 rev3 一致（仅 `check-release-guards.test.mjs` 的扫描助手由自制启发式替换为 TypeScript AST），沿用已核对结论，无新增 finding。
- 实跑：仅单个测试文件 `node --test scripts/check-release-guards.test.mjs`（cwd `adlo/`）→ `tests 7 / pass 7 / fail 0`（约 287ms，其中新增用例 25.6ms，TypeScript 从 `frontend/node_modules/typescript/lib/typescript.js` 成功加载）。另用临时只读探针 `C:\Users\31432\AppData\Local\Temp\opencode\probe-rev4.mjs` 复用新 AST 助手对当前 `appPerfMetrics.ts`、合成正负对照与重构变体输出判定（未修改任何源码/配置/其它报告，未运行其它测试套件或门禁，未启动 dev server，未占用端口、未遗留后台进程）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，`adlo/scripts/check-release-guards.test.mjs` 自制顶层调用扫描助手用子串/花括号启发式，存在简洁箭头与类方法误报、`functionMap`/IIFE/模板漏检，`check-release-guards.test.mjs:103-139`）：**已关闭**。理由与实测证据：
  - 实现改为 TypeScript 编译器 AST：`parseTs` 建 SourceFile（:35-37）→ `topLevelStartPerfSamplingCalls` 只把「`CallExpression` + 标识符 callee `startPerfSampling` 且祖先不含非 IIFE 函数类节点」列为模块顶层可执行调用（:39-88），`windowGuardThenTexts` 从顶层 `IfStatement` 取 then 文本（:90-100）；旧的 `maskCommentsAndStrings` / `extractBalancedBlock` / 子串/花括号栈扫描已删除。
  - 两类误报合成对照（测试 :207-209 与探针）：`const helper = () => startPerfSampling();` → `0`；`function helper() { startPerfSampling(); }` → `0`；`class Debug { helper() { startPerfSampling(); } }` → `0`。
  - 三类漏检合成对照（测试 :210-212 与探针）：`const functionMap = { x: startPerfSampling() };` → `1`；`(() => { startPerfSampling(); })();` → `1`（探针另验表达式体 `(() => startPerfSampling())()` 与 `(function () { startPerfSampling(); })()` 同为 `1`）；模板字面量 `` const label = `${startPerfSampling()}`; `` → `1`。旧形态正对照（:205-206）：块状 `if (!import.meta.env.TEST) { startPerfSampling(); }` 与无花括号 `... startPerfSampling(10000);` 均为 `1`。
  - 当前 `appPerfMetrics.ts`：探针输出 `calls: []`、`guardCount: 1`、守卫 then 文本 `{\n  installGlobalPerfApi();\n}`（含 `installGlobalPerfApi();` 且不含 `startPerfSampling`）；函数体内调用（:346 `startAutoPerfTelemetry` 内）与值引用（:374 `start: startPerfSampling`）均未被误报。
  - 合法重构（探针）：守卫块上移到 import 之后并保留后续函数、或守卫块后追加 `function debugHelper() { startPerfSampling(); }`，均仍为 `calls: []`、`guardCount: 1`、守卫文本仅 29 字节（不再吞入后续代码）。
  - 测试有效性（删除性推演）：删掉 `topLevelStartPerfSamplingCalls` 的 `!isInsideDeferredFunction(node)` 条件或删除 AST 遍历，则合成负向对照（:207-209）或旧形态正对照（:205-206）至少一条变红；删掉 `windowGuardThenTexts` 的 then 文本检查，则 :185-198 的守卫断言失效/空转；实跑 7 pass / 0 fail。
  - 依赖说明：`Test-Path adlo/frontend/node_modules/typescript/lib/typescript.js` 为 `True`；在 `adlo/` 下 `node --test scripts/check-release-guards.test.mjs` 可加载并全部通过（`.husky/pre-commit:216-220` 的 `scripts/*.test.mjs` 与前端工具同环境，前端依赖为常规安装前提），不构成阻断项；更稳妥的解析方式见「记录不修」。

## 新增发现

- 无。

## 记录不修

- 上轮记录项维持：`log-flags-core.test.ts` 可选补测 `--perf-telemetry` 后跟其它参数不被吞（`logFlags.mjs:42-44` 直接 `continue` 不推进索引，行为正确）；规格外 `adlo/package.json` 的 `build` 未强制能力（未设环境变量时 false，仅显式 `1` 才允许，规格只限定 `release.mjs build`）；`release.mjs` 可用纯 helper 替代源码正则守护，属可选重构。
- F3 子项 3 维持：`assert.match(/export function startAutoPerfTelemetry/)` 只锁入口存在、不锁调用条件；启动条件由 `frontend-perf-telemetry` scope 的行为用例覆盖，不另列需修复项。
- 新 AST 助手的非阻断边界（均非当前 `appPerfMetrics.ts` 形态，未由本轮修复引入回归）：`windowGuardThenTexts` 的条件判定仍做去空白后的子串匹配，只认单引号且原序的 `typeof window !== 'undefined'`（探针：双引号或 `'undefined' !== typeof window` 均为 `guardCount: 0`，当前 `.prettierrc` `singleQuote: true` 会保持单引号形态）；`topLevelStartPerfSamplingCalls` 对实例字段初始化器 `class X { f = startPerfSampling(); }` 报 `1`（实际不在模块加载时执行），对 `.call`/`new` 形式的立即执行函数与 `const s = startPerfSampling; s()` 别名调用不识别（探针 `method-call: 0`）。属廉价守卫的可选硬化，不列需修复项。
- TypeScript 依赖路径：`check-release-guards.test.mjs:6` 直接以相对路径加载 `../frontend/node_modules/typescript/lib/typescript.js`，绕过包 exports 并依赖前端依赖已安装；如需更稳健可改为 `createRequire(new URL("../frontend/package.json", import.meta.url))("typescript")`（仍依赖前端 devDependency，或另行在脚本侧声明依赖）。当前环境实测可用，记为可选改进。
- 文档类留 P5：进度文件事项 2 所列 `@adlo-release` 技能、ADR-0055、GLOSSARY、性能手册/架构文档与旧 `perf-logs-*.jsonl` 清理说明，均留 P5，R1 不审不修。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
