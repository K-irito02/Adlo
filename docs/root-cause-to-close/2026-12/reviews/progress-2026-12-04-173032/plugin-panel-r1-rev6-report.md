## 范围

- scope：plugin-panel
- phase：r1
- rev：6（定向复核 rev5 的 1 条 low；只看 `manifest-rev6.md` + `*-rev6.diff`，本 scope 唯一改动文件即本用例）
- 审查文件（新增/改动）：`adlo/frontend/src/app/regions/right-panel/panels/__tests__/ChangesNavigatorToolbar.searchBox.test.tsx`（rev5→rev6 89 行，新增注释 + 改 fixture + 删恒真断言 + 改标题）
- 只读上下文：`panels/ChangesNavigatorToolbar.tsx`（三档按钮 `:151-195`，取值 `staged :163` / `unstaged :178` / `untracked :193`）、`i18n/zh-CN/{changes,file,workspace,common}.ts`（`已暂存/已修改/未跟踪` 与工具按钮 aria-label 无撞名）、`i18n/zh-CN/index.ts`、`regions/right-panel/changesTree.ts:5`（`ChangeFileState`）、`src/test-setup.ts:17-18`（`afterEach(cleanup)`）、rev5 diff / rev5 报告
- 未运行测试套件 / 未实跑该文件（按简报 §1）；判定为「读实现 + 读断言」的删除性推演。未启动 dev server / 浏览器，未占用端口，未留后台进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（`new Set([1,2,3]).size === 3` 恒真 + fixture 1/2/3 与档位序号同形 → 「计数写死成序号」抓不到；标题「and nothing else」超出断言）→ 已关闭**。
  1) 恒真断言已删除：rev5 `:73-75` 的 `const counts = [1, 2, 3]; expect(new Set(counts).size).toBe(3)` 在 rev6 不存在，测试文件内不再有 `new Set(...).size` 断言被测组件之外的字面量。
  2) fixture 与循环断言同步改为与档位序号无关的互异值：`:24` `totalChangesStats: { staged: 4, unstaged: 6, untracked: 9 }`，`:62-66` 逐档断言 `4/6/9`；`totalChangeCount: 3`（`:13`）与三档值均不同，且不落在筛选行子树（表头 `:84` 在 `.adl-tool-navigator__meta`，不在 `:72` 的 `.adl-tool-navigator__summary-stats`），不会污染。
  3) **「写死计数」推理成立（已逐项核对）**：实现 `:163` 为 `{totalChangesStats?.staged ?? snapshot?.staged.length ?? 0}`。把 `staged` 取值改成常量 `1` → staged 按钮文本变为 `已暂存S:1`；旧 fixture 期望 `toContain('1')` **绿**（1 恰等于期望，正是原缺陷），新 fixture 期望 `toContain('4')` → `:68` **红**。同理写死 `modified=2` → `:68` 期望 `6` 红；写死 `untracked=3` → 期望 `9` 红。三档任一写死序号都会被新 fixture 抓住。
  4) 标题残留「and nothing else」已收敛为 `shows each status filter with only its own count`（`:56`），`:71` 注释也从「多出**控件**会改变按钮数」改为「多出**按钮**会改变数量」，与 `:73` 的 `querySelectorAll('button')` 逐句相符。
  5) 残留文案（「only」的严格覆盖、`:45` 的「实测」措辞）不构成新修复项，记入「记录不修」，理由见下。

## 定向复核：三条用例删除性推演（§5 第 1 / 9 条）

- **第 1 例 `renders no search box anywhere in the toolbar`（`:48-54`）**：加入 `<input type="search">`（即使无 `adl-tool-search` 类名、无 aria-label）→ `:52` `container.querySelector('input[type="search"]')` 红，且 `:53` 任意 `input` 也红；换成封装好的 `<SearchInput/>` → `:51` `queryByRole('searchbox')` 红。删除实现本身时该例会绿（负向断言的通性），但第 2/3 例的 `getByRole('button')` 会抛错变红，所以整文件不空转。
- **第 2 例 `shows each status filter with only its own count`（`:56-74`）**：把实现 `:163`/`:178` 取值互换 → staged 文本 `S:6`，`:68` 期望 `4` 红；写死序号 → 见上条全红；忽略 `totalChangesStats` 退回 `snapshot`（本 fixture 未传）→ 三档均显示 `0` → `:68` 三档全红；筛选行增删按钮 → `:73` 红；改类名 `.adl-tool-navigator__summary-stats` → `:72` 取到 null，`querySelectorAll` 抛错红。
- **第 3 例 `forwards the clicked status to exactly one callback`（`:76-88`）**：`calledWith('staged') + times(1)`（`:81-82`）锁首击参数且证明每次点击只回调一次——双击/联动触发 → `:82` 红；仅首个按钮接线（第二档无 `onClick`）→ 第二次点击无调用，`:86` `lastCalledWith('untracked')` 红；所有按钮参数写死 `'staged'` → `:86` 红；首击参数写错 → `:81` 红；挂载即回调 → `:82` 红。`toHaveBeenLastCalledWith('untracked') + times(2)` 与首段组合后实际固定为「第 1 次=staged、第 2 次=untracked、总共 2 次」，能区分「只回调一次」与「参数写死」。
- **标题与断言逐句 / 返回值使用**：三例标题均有可失败的断言支撑（第 1 例「anywhere」由更严的任意 `input` 兜住，属既有有意加强）。`renderToolbar` 返回的 `container` 在第 1 例使用（`:49`），`props` 在第 3 例使用（`:77`），两者均被消费；第 2 例不取返回值，直接经 `screen`/`document` 查询，不构成未使用返回值。

## 新增发现

- 无。

## 记录不修

- `:64` / `:72` 的 `as HTMLElement` 是多余断言（`getByRole` 已返回 `HTMLElement`，`querySelector` 结果用 `as` 收窄 null）：`eslint.config.js` 未启用 `no-unnecessary-type-assertion`，无门禁命中，属风格（rev5 已记录）。
- `:45` 注释「已用不带类名的 `<input type="search">` 实测变红」的「实测」措辞本轮未复现；`:53` 的「任何 input 都不许有」在结构上是其超集，结论不依赖该措辞（rev4/rev5 已判定并关闭，不重开）。
- 第 2 例标题的「only」按「每档按钮只承载本档计数（不与其它档混在共享父容器）」理解并由逐档子树断言支撑；严格读作「按钮内不得再有其它数字」则无对应断言——但只有「一个按钮同时渲染三档数字」这种非合理路径能骗过（staged/modified/untracked 都各自 `toContain` 绿、`:73` 仍为 3），当前实现不存在该路径，记为边界不修。
- 第 3 例标题不再断言「其它 props 回调未被触发」（该排他性断言 rev4 判为恒真已删），按 `toHaveBeenCalledTimes` 的字面契约可接受（rev5 已记录）。
- 直接渲染叶子组件、绕过 `ChangesToolbar` 的 `placement` 分支与 `changesNavigatorMode !== 'outline'` 门控（`ChangesNavigatorToolbar.tsx:148`）：Q3 契约只涉及该叶子组件筛选区，既有可接受边界。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
