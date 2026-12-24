# 执行计划 · 2026-12-25 加深候选

> 状态真源：本文件 + [README.md](./README.md) 的状态表 + 进度文件 `docs/architecture/deepening/2026-12/progress-2026-12-25-023126.md`。按用户选定顺序推进，每完成一项跑该层验收并单独提交。
>
> 执行状态：3/3 已落地（C1 `3b54e789b`、C2 `8db3137a7`、C3 `6ac875d02`）；R1/R2 双轴收口（R1 修复 `f51025e5e`，R2 修复 `77ddd5333`）；P5/P6 记录见进度文件。

## 顺序与理由（若全选或按推荐顺序）

| 序 | 候选 | 理由 |
| --- | --- | --- |
| 1 | 01 WebView2 启动参数单源（B-20） | 修的是 ADR-0022 承诺的用户能力（本地 HTML 读同目录资源）；当前环境变量压过所有显式 options，整个应用实际缺 flag；范围小（共享常量 + `main.rs` 派生 + 扩 1 条 Rust 单测），先建立可验证基线 |
| 2 | 02 门禁 `--base` 解析收敛（B-06） | 纯脚本改动、独立于前项；删除 3 个本地 parser、补齐组合测试清单，直接收口 12-17 D6 |
| 3 | 03 dev-status 实例探针收一份（B-05） | 已有实测基线（27.4–28.9 ms / 次、`:51730` 误配可复现）；合并净监听表与 socket probe，涉及新探针 module + 测试，放最后 |

> 用户选定子集时按其选择顺序执行；上表顺序只作建议，不强制。

## 每项完成定义

1. 行为变化有红绿测试（或删除类改动有门禁 / 引用检查兜底）；性能候选记录改前 / 改后测量（命令、环境、数字），无实测不宣称提升。
2. 受影响测试绿：Rust 改动 `pnpm --dir adlo run cargo:test` 内相关 crate / `cargo test -p adlo`；脚本改动 `node --test <相关文件>`。
3. 类型与格式：`pnpm --dir adlo/frontend run check:slice`（未提交小改动）或 `check:round`；完整 `check:changed` 只在 P4 退出前与 P6 提交前跑。
4. 文档同步：行为 / 契约 / 术语变化更新 `CONTEXT.md`、`GLOSSARY.md`、`docs/architecture/**`、ADR（按需，P5 统一表态）。
5. 提交：`type(scope): <summary>`，一项一提交（修复与文档分开）；不绕过 pre-commit、不自动 push。
6. 涉及桌面路径时按每项卡片「after 之后，请这样验」走桌面与浏览器模式。

## 各候选落地要点

### 01 WebView2 启动参数收成一个真源，补回 `--allow-file-access-from-files`（B-20）

- `main.rs` 不再手写基础参数串：从共享常量（`commands::browser_webview_setup::WEBVIEW_ADDITIONAL_ARGS` 或等价小 module）派生，保留调试端口追加逻辑（`--remote-debugging-port=<port>` 只追加一次）。
- 抽纯函数（基础串 / 可选端口 → `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` 值）便于单测。
- 测试：`main_window_shares_webview_additional_args` 保持 `tauri.conf.json` 含常量断言；新增 / 扩展单测断言 `main.rs` 基础串 == 常量、含 `--allow-file-access-from-files`、无端口时不追加、有端口时只追加一次、非法端口忽略。
- 验证：`cargo test -p adlo` 相关用例；桌面探针用本地 `index.html` + `fetch('./data.json')`（改前失败、改后成功）；带 `ADL_WEBVIEW_DEBUG_PORT` 确认调试端口仍可连。
- 注意事项：`media_session.rs` 注释提到「`tauri.conf.json` 与 `main.rs` 的环境变量兜底」，P5 同步指向单一常量；不修改 tauri/wry 版本。

### 02 剩余 3 个门禁脚本的 `--base` 解析收进 shared `parseBaseArg`（B-06）

- shared 解析方案二选一（grilling 定）：给 `parseBaseArg` 增加可组合形态（如 `parseBaseArg(argv, { extraFlags })` 或拆出 `parseBaseFromArgs`），或各脚本先分离自有 flag 后把剩余 argv 交 `parseBaseArg`；3 个脚本改走共享。
- `check-no-new-any.mjs`：删除本地 `parseArgs`；只接受 `--base` / `--base=`，缺值 / 未知参数报错并保留 usage 输出。
- `check-comment-claims.mjs`：`--base` / `--base=` 走 shared，保留 `--verbose` / `--help`，`--base --verbose` 必须报缺值而不是把 `--verbose` 当 ref。
- `check-ui-evidence.mjs`：`--base` / `--base=` 走 shared，保留 `--help`；缺值不再静默回落 `merge-base`。
- 测试：`check-gate-composition.test.mjs` 的 `parseBaseArg` 与 `git-scope` 模块清单加入 3 个脚本；为 3 个脚本补 CLI 参数用例（正常 / `--base=` / 缺值 / `--base --verbose` / 未知 ref）。
- 验证：`node --test adlo/scripts/check-gate-composition.test.mjs` 及各脚本测试；`node scripts/check-no-new-any.mjs --base HEAD` 等正常退出。

### 03 dev-status 实例探针收一份：一次 netstat 表 + 精确端口匹配（B-05）

- 新增探针 module（如 `scripts/lib/dev-probe.mjs` 或并入 `dev-instance.mjs` 导出）：纯解析 `parseListenerTable(text)` → `Map<port, pid>`（精确匹配本地地址的最后 `:port`，支持 `127.0.0.1:port` / `[::1]:port`，忽略非 LISTENING 行）；一次 `collectListenerPids()` → 快照 map（Windows；非 Windows 返回空）。
- `isOpen` / 令牌抓取与 `dev-instance.waitForPortClosed` / `prototype-instance.readPrototypeToken` 的 TCP probe 收成可注入 helper（`probePort(port, { host, timeoutMs, createConnection })` 或等价），各调用点复用。
- `dev-status.mjs` 用一次快照查 pid，不再每端口 `spawnSync("netstat")`；`pidFor` 子串匹配删除。
- 测试：新探针单测注入 netstat 文本（`:5173` vs `:51730`、`[::1]:5173`、ESTABLISHED、空输出）；`spawnSync` 计数断言 1 次（注入 runner）；`dev-instance` / `prototype-instance` 既有测试保持绿。
- 验证：`node --test adlo/scripts/dev-instance.test.mjs adlo/scripts/prototype-instance.test.mjs adlo/scripts/dev-tools.test.mjs` + 新探针测试；本机 `pnpm run dev:status` 正常 / 无监听两种输出。
- 注意事项：不改变 `dev:stop` / `prototype:stop` 行为；一次运行内共享快照不刷新。
