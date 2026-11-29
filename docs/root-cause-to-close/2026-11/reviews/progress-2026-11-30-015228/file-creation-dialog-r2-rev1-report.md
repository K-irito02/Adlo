## 范围

- scope：file-creation-dialog
- phase：r2
- rev：1
- owner 文件（rev1 只读快照）：
  - adlo/frontend/src/app/regions/right-panel/FileCreationDialog.tsx
  - adlo/frontend/src/app/regions/right-panel/__tests__/FileCreationDialog.test.tsx
- 快照：`.review-diffs/manifest-rev1.md`（base=HEAD，files=6）；仅读本轮 `*-rev1.diff`，未复用旧快照，未执行 git diff/log/show。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（R1 rev1 报告 `file-creation-dialog-r1-rev1-report.md` 结论为零），无待关闭项。本轮仍按简报完整派发一次 R2 清理审查，不因 R1 零问题而自判跳过。

## 新增发现

- 无。

### 审查说明（非 finding）

- 需求真源核对：进度文件事项 1（用户已确认方向）——确认按钮须与同框取消按钮同款（`adl-btn adl-btn--ghost adl-btn--square`）。rev1 源码唯一改动 `:103` `adl-btn--primary-soft` → `adl-btn--ghost`，与 `:95` 取消按钮完全一致，直接命中；`grep` 复核 owner 文件：两按钮均为 ghost，无 `primary-soft` 残留。

R2 清理四项逐项核对（均以 rev1 diff 与只读源码为准）：

1. 死代码：diff 未新增任何函数 / 变量 / 导出 / 参数 / 字段。新增测试的 `vi.mock` 覆盖组件全部 7 个 `t` 键（`fileNewFile`/`fileNewFolder`/`fileNewNamePlaceholder`/`cancel`/`confirm`/`processing`/`close`），`baseProps` 的 `open`/`target`/`value`/`inputRef`/`onChange`/`onSubmit`/`onCancel` 全部被组件消费，无未用 mock 键或冗余字段。
2. 冗余守卫：本轮唯一源码改动是 className，未新增任何 guard。现存 `if (submitting) return`（:30）、按钮 `disabled={submitting}`（:97/:105）、Enter 键 `!submitting`（:47）三处为既有实现且分别覆盖键盘 / 点击 / 程序化入口，互补而非重复；非本轮引入，按范围归属不在 R2 清理对象内。
3. 根因修后多余防御：源码未新增任何加固分支。测试中 `expect(container.querySelector('.adl-btn--primary-soft')).toBeNull()` 是对根因（旧 class 残留）的直接回归断言，与 `expect(confirm.className).toBe(cancel.className)` 正向断言互补，属有效回归保护而非多余防御（R1 删除性推演已证回退即变红）。
4. 诊断日志：diff 未新增任何 `console.*` / `[DBG-]` 临时日志。源码 :39 `console.error('[FileCreationDialog] handleSubmit failed', error)` 为既有生产 error 日志，带兜底捕获注释（捕获桥接层异常、避免未处理 Promise rejection），非临时诊断日志，按简报「不要标生产 warn/error 日志」排除；`grep` 复核 owner 文件无 `DBG`/`TODO`/`FIXME` 残留。

其他强制项复核：注释与文案——测试注释「回归前确认按钮为 adl-btn--primary-soft」为可由 diff / 进度文件证明的历史事实，不含「必然 / 总是 / 都会 / 唯一」等绝对断言；用例标题「确认按钮与取消按钮同款」与两条断言一致。异步状态专项不适用（无新增 `await` / 缓存 / 落盘）；无 i18n 硬编码展示文本、无蓝色主题色擅用、无 IPC/serde 字段变更。

证据边界：未启动任何 server / 浏览器，无端口占用；未运行测试套件或门禁；未修改源码 / 配置；临时产物仅写入本报告文件。

## 记录不修

- 源码 :39 生产 `console.error` 兜底日志：既有、非临时诊断日志、简报明确排除生产 warn/error 日志 —— 保留。
- 三重防重复提交守卫（:30 / :47 / :97 / :105）：既有、入口互补、非本轮引入 —— 保留。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
