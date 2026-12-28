## 范围

- scope：frontend-dsh
- phase：r2
- rev：2
- 审查对象：`.review-diffs/manifest-r2-rev2.md` 中归属 frontend-dsh 的 31 个文件（DSH 手动重启三入口/确认框/运行状态卡、mockDsh、store actions/slice、tabHosting `centerReturnToEntry`、i18n、settings.css / themes.css / center-entry.css / dsh-settings.css、settingsSearchIndex 与锚点/状态徽章测试、`localAuthPorts.ts`），完整快照复审；重点核对上轮 frontend-dsh 两项 low 与 rust-dsh 跨 scope 指出的 `localAuthPorts.ts` 注释修复，以及修复是否引入回归/契约错误或新清理问题。
- 对照需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-28-074347.md`；对照上轮报告：`.review-diffs/frontend-dsh-r2-rev1-report.md`、`.review-diffs/rust-dsh-r2-rev1-report.md`。
- 未启动 dev server / 浏览器，未执行测试套件或门禁；结论由源码与测试阅读推演。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（frontend-dsh，low，`centerReturnToEntry` 死字段 `returned`）：**已关闭**。
  - `StoreState.ts:532-538` 返回类型已收敛为 `{ closedBrowserTabId: string | null }`，JSDoc 只说明返回被移除的空白浏览器标签 id；`tabHosting.ts:92-135` 全部分支只返回 `{ closedBrowserTabId: ... }`，无 `returned` 残留。
  - 全仓前端 grep `centerReturnToEntry` / `returned`：生产消费者仅 `CenterReturnEntryButton.tsx:24-26`（读取 `result.closedBrowserTabId`），测试 `tabHosting.test.ts:101,117,140,158,176` 均以 `toEqual({ closedBrowserTabId: ... })` 精确断言单字段形状，同时保留 state 断言；不存在残留消费者或 re-export。
- F2（frontend-dsh，low，`mock-dsh.ts:120` 无效果赋值）：**已关闭**。
  - `mock-dsh.ts` 已无 `sourceStatus.starting = false` 赋值；`starting` 仅在 `:46` 初始化为 `false` 与 `:197` 读取（`starting: sourceStatus.starting ?? false`），行为与修复前等价，`mock-dsh.test.ts:92` 仍成立。
- F2（rust-dsh 跨 scope 指出的本 scope 文件，`localAuthPorts.ts` 注释漂移）：**已关闭**。
  - `localAuthPorts.ts:15-16` 扩展步骤已改为「在 `webapp-host` 新增 marker 常量并扩展 `is_auth_required_body`（当前仅匹配 dsh 0.2.3+ host gate 标题 + token 提示）」，全前端代码 grep 无「匹配表」/`DSH_AUTH_REQUIRED_BODY`/旧文案残留；核对 `webapp-host/src/lib.rs:23-35`（`DSH_URL_MARKER` 与双常量 `body.contains(title) && body.contains(tokenHint)`），注释与实现一致。

## 新增发现

- 无。本轮修复未引入回归、契约错误或新清理问题：
  - 清理链：`centerReturnToEntry` 返回字段删除已同步类型、实现、mock（无 mock 实现）、测试与唯一调用方；无额外只写字段。
  - `tabHosting.test.ts` 新增 `recentWorkspaces` 重置与 `workspaceEntry` 夹具不影响既有用例；剪枝顺序用例仍锁住先转 launcher 再 `browserCloseTab`。
  - `mock-dsh.ts` 删除赋值后 `markMockRunning()` 仍更新 `running` 并 `syncEffective()`；`open`/`restart` 仍调用它。
  - `localAuthPorts.ts` 其余描述（端口查表启发式分流、`is_auth_required_body` 与 stdout marker、`OPENER_BY_PORT` 单源）与实现一致。

## 记录不修

- P5 台账：`docs/design-system/components/components.md:190` 紧凑徽章色板清单仍缺少本轮新增的 neutral（`--status-badge-neutral-*` 已纳入 `COMPACT_TONES` 与守卫复算）→ P5 在设计系统文档补齐 neutral 清单与下限说明。
- 上轮记录不修的纯风格/可选保留项（`DshRestartConfirmDialog.tsx` catch 兜底、`settings.css` 非紧凑 neutral 对称色板规则等）本轮无回归，仍维持记录不修。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0。
