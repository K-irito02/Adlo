# dsh-opencode-adapters — R1 rev2 复审报告

## 范围

- 复审对象（仅本 scope 产出 finding）：
  - `adlo/frontend/src/app/features/dsh/dshVersionBridge.ts`
  - `adlo/frontend/src/app/features/dsh/__tests__/dshVersionBridge.test.ts`
  - `adlo/frontend/src/app/features/opencode/opencodeVersionBridge.ts`
  - `adlo/frontend/src/app/features/opencode/__tests__/opencodeVersionBridge.test.ts`（本轮新纳入 scope）
  - `adlo/frontend/src/app/features/opencode/OpencodeSettings.tsx`
  - `adlo/frontend/src/app/i18n/zh-CN/opencode.ts`
  - `adlo/frontend/src/app/i18n/en-US/opencode.ts`
- 依据：`.review-diffs/manifest-rev2.md` + 各文件 `-rev2.diff`；只读源码，未运行 git / 测试 / 门禁，未启动任何服务或端口，除本报告外未写文件。
- 复核重点：rev1 五项 finding 的关闭情况；`recentError` 时间归属、`prereleaseUnknown` 分支、测试隔离是否引入回归；rev2 新增注释/文案与实现是否逐句相符。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（medium，新增行为缺回归锁）：**已关闭（主体）**
  - `dshVersionBridge.test.ts:295` 断言 `fetchDshSettingsSnapshot` 实参 `true`；`:428` 断言 `fetchDshVersionStatus` 实参 `true`——删掉 silent 修复会变红，根因修复有了锁。
  - `:522-549` 新增两条 `prereleaseUnknown` 分支用例（稳定版读数存在 / 双通道皆空），均为旧实现会走 `harnessVersionNoUpdate` 或 `dshCheckUpdateNoStable` 的形态，删除性推演会变红。
  - `opencodeVersionBridge.test.ts:234-284` 新增「双通道择一」与「unknown 不误报已是最新」，旧实现分别会播报 `opencodeCheckUpdateFound` / `harnessVersionNoUpdate` → 会变红。
  - 子项「`OpencodeSettings` 组级恢复顺序专项断言」未新增：判为**不构成未关闭**。理由：实现顺序本身正确（清缓存 → 预热 → 清 ops → 重挂），缺口只影响「首帧不闪旧值」这一低风险视觉回归，且该测试文件未在本 scope 的 rev2 变更内；最小补法已写入「记录不修」供后续按需补。
- F2（medium，`prereleaseUnknown` 被误报「已是最新」）：**已关闭**
  - `dshVersionBridge.ts:304-309` 与 `opencodeVersionBridge.ts:288-293` 均把 `prereleaseUnknown` 判据前置到「无候选」分支首部，先于 `NoReleases` 与 `NoUpdate`；与后端 `latest_available=Some(...)` + `prerelease_unknown=true` 的降级/部分腿失败形态吻合。
  - 候选存在时仍先播报发现版本（不受未知影响），语义正确。
- F3（low，`failed()` 注释过度承诺 + `recentError` 可能取到旧/其他错误）：**已关闭**
  - `dshVersionBridge.ts:88-100` 注释已如实描述「有原因→静默交行内；无原因→通用文案+补 toast」，与实现一致。
  - `:74-86` 新增 `errorSince`，「操作开始后」才认错误；`errorSince` 在 install/revert/uninstall/reinstall/reinstallVersion/update 六处均设置（`:147/167/191/211/235/257`），且六处 `failed()` 调用点（`:151/171/195/215/239/261`）都在设置之后。
  - 旧错误不可能混入：这些 mutation action 入口均 `clearError(scope='dsh')`，且 `failed()` 在 await 返回的同一微任务内同步读取，本操作自身的 `captureError` 是最后入队项，`entries[last]` 取到的就是本次原因。
  - 残余：若操作期间另有非 silent 的 dsh 动作（如跨组刷新）写入更晚的错误，理论上仍可能被取到；但本操作自身 capture 最后入队 + 同 tick 读取，实际命中概率可忽略，不另立 finding（见记录不修）。
- F4（low，OpenCode `checkUpdate` 注释仍写旧三态）：**已关闭**
  - `opencodeVersionBridge.ts:249-254` 注释已改为当前分支集合（发现正式/预发布 / 预发布通道未知 / 暂无可安装 / 已是最新 / 检查失败），与 `:279-295` 实现逐一对应。
- F5（low，恒真负向断言 + `beforeEach` 未清 `errorToasts`）：**已关闭（含一处风格残留）**
  - `dshVersionBridge.test.ts:104` 的 `errorToasts: []` 已补，测试隔离恢复。
  - 原 `dshCheckUpdateNoStable` 断言已删除（全仓本 scope 文件内无残留引用）；用例标题 `reports the prerelease when no stable release exists` 也已与断言一致。
  - 删除处替换成了与上一行重复的 `expect(actions.updateDsh).not.toHaveBeenCalled()`（`:570`、`:572`），属测试风格残留（非行为/契约错误），记入「记录不修」。

## 新增发现

无。本轮未发现「上轮主表未关闭」或「本次修复引入的回归/契约错误」需要修复。

补充核对（均通过）：
- `recentError` 时间归属：`(entry.lastSeenAt ?? 0) >= errorSince` 使用毫秒级 `Date.now()`，同毫秒内 capture 也不会漏；`reportError` 去重路径会刷新 `lastSeenAt`，去重命中仍可被认出。
- unknown 分支：`st.prereleaseUnknown` 在 `pickHarnessUpdateCandidate` 之后、`NoReleases` 之前，四种组合（有候选 / 未知 / 双空 / 有稳定读数已最新）语义正确；DSH 与 OpenCode 同构。
- 测试隔离：`errorToasts` 已重置；新增用例均从公共入口（`bridge.install` / `bridge.checkUpdate` / `adapter.checkUpdate`）进入，未调私有字段；新增断言在删除实现后会变红。
- rev2 新增注释/文案与实现逐句相符；`errorSince` 未引入跨操作串扰（每次 mutation 都重设）。

## 记录不修

- `dshVersionBridge.test.ts:570` 与 `:572` 同一断言（`expect(actions.updateDsh).not.toHaveBeenCalled()`）重复出现：纯测试冗余，不影响行为与事实；建议下一次触达该文件时删掉 `:572` 一行（rev1 F5 的删除处不应再补一条等价断言）。
- `dshVersionBridge.ts:332` 在 `afterMutation` 里也设置 `errorSince`，但该路径不调用 `failed()`，是一次未被读取的赋值；无害，可按需删除以保持「只由使用方设置」。
- `OpencodeSettings` 组级恢复顺序的最小补法（记录供后续按需）：在 `OpencodeSettings.test.tsx` 的组级恢复用例确认后追加「`getVersionSourceStatus/getVersionStatus` 被再次调用（预热）」与「卡片立即显示重置后的来源（自动检测）且不出现骨架」两条断言。该测试文件不在本 scope rev2 变更内，本轮不要求补。
- 操作进行期间若另有非 silent 的 dsh 动作在 `errorSince` 之后写入错误，理论上存在被行内小字取用的可能；因本操作自身 capture 最后入队且 `failed()` 同步读取，实际不可达，保留现状。
- `opencodeVersionBridge.ts:252` 的「双候选按发布时间择一」在目录缺失时会回退版本序（`pickHarnessUpdateCandidate` 已在其自身注释说明）；与 DSH 既有措辞同源，不视为本轮新增漂移。

## 结论

- 需修复项：0
- 明细：critical 0 / high 0 / medium 0 / low 0；rev1 五项均判为已关闭。
