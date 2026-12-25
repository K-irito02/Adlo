## 范围

- scope：terminal-store-menus
- phase：r1
- rev：3
- 审查对象：manifest-r1-rev3 中归属 terminal-store-menus 的 28 个前端文件。与 rev2 逐文件比对（SHA-256）仅 `wslProfileGuard.ts` 与 `__tests__/wslProfileGuard.test.ts` 有变化，本轮只复审这两个文件的 rev3 增量，并回看 `useTerminalMenus.ts` / `useTerminalMenu.ts` / `terminalSlice.ts` 的调用链以确认无回归；其余 26 个文件与 rev2 逐字节相同，沿用 rev2 已关闭结论。
- 证据方式：只读当前工作区源码 + rev3 快照 diff；未运行任何测试套件、未启动 dev server / 浏览器，未占用端口，未修改源码/配置。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 已关闭（medium「探测在途时 un-inject / reset 后旧探测 resolve 不应写回 WSL 引用」）：`wslProfileGuard.ts:101-106` 在 `await env.detectWsl()` 落定后重新读取最新 `injectedWslProfiles` 中的同名条目，条目缺失或 `status !== 'active'` 时直接返回 `false`（不写失效条目、不弹提示卡）；两个 hook（`useTerminalMenus.ts:91-95`、`useTerminalMenu.ts:162-166`）拿到 `false` 后均不写入选择，引用保持复位后的值。`wslProfileGuard.test.ts:130-166` 新增用例覆盖 `uninject` 与 `reset` 两条路径，均以延迟 resolve 的 `detectWsl` 构造在途探测，断言 guard 返回 `false` 且 `injectedWslProfiles` 保持空、`errorToasts` 为空。删除性推演：删掉 `wslProfileGuard.ts:101-106` 的复查块（或将其改为仅检查 distros）后，探测 resolve 时 `distros` 含该发行版，两条路径都会返回 `true`，`expect(await pending).toBe(false)` 即变红；用例从导出的 `ensureWslProfileUsable` 公共入口进入，不依赖私有字段。残余的 `status !== 'active'` 分支按 rev2 建议保持静默返回（不弹卡、不写条目），符合「un-inject/reset 后不打扰」的契约，未引入行为回归。

## 新增发现

- 无。

## 记录不修

- 预存（沿用 rev2，非本轮 rev3 增量、未列入主表）：`terminalSliceTypes.ts` 的 `TERMINAL_PANE_STATUS_SET` 与 `ErrorToast.tsx` 的 `ERROR_TITLE_BY_CODE` 对原型链键的处理仍为普通对象下标（HEAD 既有）；`terminalSlice` 相关的 pre-existing 项不影响本轮回归判断。按复审收敛口径不新增主表。
- 普通指针外部点击可能先后触发 `pointerdown` 与 `mousedown` 导致 `onClose` 调用两次：rev2 已按接受方案在注释中如实说明并依赖调用方幂等，仍属可选优化。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0。
