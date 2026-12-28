## 范围

- scope：frontend-dsh
- phase：r1
- rev：3
- 审查对象：`.review-diffs/manifest-r1-rev3.md` 中归属 frontend-dsh 的 30 个文件；相对 rev2 唯一增量是新增文件 `adlo/frontend/src/app/components/settings/SettingsPanel.test.tsx`（其余 29 个文件 diff 与 rev2 逐字节相同，已用文件哈希核对）。
- 本轮增量：`SettingsPanel.test.tsx:1064-1069` 的 DSH `getSourceStatus` mock 返回体补上 `versionSource`（`mode: 'auto'`、`effective: 'none'`、`resolvedByMode: { auto: 'none', host: 'none', system: 'none' }`、`hostVersion: null`）。
- 对照需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-28-074347.md`（事项 1 Q1/Q2、事项 2 Q3/Q4 与 P3 反馈修正）及上轮报告 `.review-diffs/frontend-dsh-r1-rev2-report.md`。
- 未启动 dev server / 浏览器，未执行测试套件或门禁；结论由源码与测试阅读推演。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上一轮（rev2）无新增 finding；更早 rev1 的 F1–F5 已于 rev2 关闭。本轮除 `SettingsPanel.test.tsx` 夹具外无任何文件变化，五项结论继续成立：
  - F1 high（`centerReturnToEntry` 顺序）：**已关闭（维持）**，`tabHosting.ts` 与 `tabHosting.test.ts` 与 rev2 逐字节相同。
  - F2 medium（compact neutral 徽章 token 与守卫）：**已关闭（维持）**，`themes.css`、`settings.css`、`settings-status-badge.test.ts` 与 rev2 逐字节相同。
  - F3 low（运行状态卡接入设置搜索索引/锚点）：**已关闭（维持）**，`settingsSearchIndex.ts`、`DshRuntimeCard.tsx`、`settingsSearchAnchors.test.tsx` 与 rev2 逐字节相同。
  - F4 low（`center-entry.css` 注释）：**已关闭（维持）**，与 rev2 逐字节相同。
  - F5 low（`zh-CN dshRuntimeDesc` 措辞）：**已关闭（维持）**，与 rev2 逐字节相同。

## 新增发现

- 无。

### 核查记录（双轴）

- 轴：Spec — 本轮增量仅修复测试夹具，不涉及需求行为：新增字段补齐了 `DshSourceStatus.versionSource`（`shared/ipc/dsh.ts:40-46` 必需契约）在测试桩中的缺失，与真实后端/`mock-dsh.ts`/同文件 844、883、1095 行既有夹具形状一致（`mode: 'auto'`、`effective: 'none'`、`resolvedByMode` 三模式齐备、`hostVersion: null`），不是为通过断言而放宽测试，也未引入范围蔓延。
- 轴：Standards — 缺失根因核对：`useDshSettings.ts:44-53` 新 `immediate: true` 轮询触发 `fetchDshRunning` → `setDshRunning`（`dshSlice.ts:132-149`）读取 `state.sourceStatus.versionSource.resolvedByMode[versionSource.mode]`，旧 fixture 缺 `versionSource` 会在运行态轮询回调里抛 TypeError 形成未处理 Promise 拒绝；补全夹具后该路径可正常返回，且 `useDshSettings.ts:91-104` 的 `versionSource?.mode`、`config.version_source ?? 'auto'` 均安全。该夹具 `config` 未写 `version_source` 属 rev3 增量之外的既有测试桩简化（读取端均有 `?? 'auto'` 兜底，无运行时异常），不构成新增 finding；未发布阶段也不在 `setDshRunning` 增加无契约依据的防御分支。无新增注释/i18n 文案、无硬编码文本、无样式/行为改动、无穷举条件；`tests-ack-r1-rev3.md` 中既有条目均已勾选且本轮未新增/改名用例（夹具文件不在 ack 列表属预期）。
- 未运行测试套件/门禁（按审查只读约束由主代理执行；进度文件记录主代理定向复跑 SettingsPanel 84 passed）。

## 记录不修

- P5 台账：`docs/design-system/components/components.md:190` 紧凑徽章色板清单仍为 success / info / warning / danger / purple，未列本轮新增的 neutral（代码已新增 `--status-badge-neutral-*` 并纳入 `COMPACT_TONES`/守卫复算）→ P5 在设计系统文档补齐 neutral 清单与下限说明。
- 上轮记录不修的纯风格/可选项（`DshRestartConfirmDialog.tsx` 的 if/else 风格、两处 busy 谓词内联、`DshSettings.test.tsx` 的调用次数断言、`mock-dsh.ts` 的 mock 状态保真）本轮无改动，仍维持记录不修。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
