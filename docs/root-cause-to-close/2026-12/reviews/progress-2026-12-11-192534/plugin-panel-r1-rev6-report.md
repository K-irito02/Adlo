## 范围

- scope：`plugin-panel`
- phase：r1
- rev：6
- 审查文件（唯一 owner）：
  - `adlo/frontend/src/app/regions/right-panel/panels/__tests__/ChangesNavigatorToolbar.searchBox.test.tsx`
- 只读上下文：`adlo/frontend/src/app/regions/right-panel/panels/ChangesNavigatorToolbar.tsx`、`adlo/frontend/src/app/i18n/zh-CN/changes.ts`、`adlo/frontend/src/app/regions/right-panel/changesTree.ts`、`adlo/frontend/vitest.config.ts` / `src/test-setup.ts`。
- 快照现象与降级：审查开始时 `.review-diffs/`（含 rev6 manifest 与骨架报告）仍可读，其后被环境清空为 0 项。按 review-brief §1「目录消失降级」，未覆盖重生成，改用
  `node adlo/scripts/review-snapshot.mjs --base 5a7070a1 --phase r1 --rev 6 --out "$env:TEMP\opencode\review-diffs-rev6"`
  生成稳定快照；本报告同写一份到该目录。
- 未跑测试套件；无 dev server / 浏览器 / 端口占用。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

### F1（low，测试有效性）— 已关闭

原问题：`new Set([1,2,3]).size === 3` 只断言字面量本身（恒真）；fixture 1/2/3 与三档序号同形，掩盖「计数写死成序号」；标题写「and nothing else」但断言不覆盖。

1. **恒真断言已删除**：全文件已无 `size`/字面量自证式断言，三例断言均落在渲染后 DOM 或 `vi.fn()` 回调上（见下方删除性推演）。
2. **fixture 4/6/9 确实能抓住写死**：组件把计数渲染进各自按钮的 `textContent`（`已暂存`+`S:`+count）。若 staged 写死为 `1`，`toContain("4")` 为假 → 红；若写死为档位序号 1/2/3，staged 不含 `4` → 红；若两档取值互换，staged 显示 `6` → 也不含 `4` → 红。原推理成立：旧 fixture 下 staged 期望值恰为 `1`，写死 `1` 会假绿。
   - 复核标签无数字：`zhCN.changesStaged='已暂存'`、`changesModified='已修改'`、`changesUntracked='未跟踪'`，`S:/M:/U:` 也不含 4/6/9，`toContain` 不存在跨档数字串命中（4、6、9 互不包含）。
3. **标题已收敛为断言覆盖的行为**：`shows each status filter with only its own count` 对应「每档按钮自己的子树里含自己的计数」；`and nothing else` 已移除，不再承诺未断言的内容。

### 断言删除性推演（逐条：删掉什么会红）

- 第 1 例 `renders no search box anywhere in the toolbar`
  - 在工具栏内加 `<input type="search">` 或任意 `<input>` → `queryByRole('searchbox')` / `input[type=search]` / `input` 三条任一变红。
  - 局限（负向用例固有）：整个工具栏不渲染也会绿；这不是空断言，而是「不存在违规项」类断言的天然形状，不按缺陷计。
- 第 2 例 `shows each status filter with only its own count`
  - staged 计数写死为 `1`（或任何非 4 值）→ `已暂存` 按钮 `textContent` 无 `4` → 红。
  - staged/unstaged 取值互换 → staged 显示 `6`，不含 `4` → 红。
  - 计数挪到共享父容器、按钮子树内不再有自己的数 → 循环断言红。
  - 筛选行多出第 4 个按钮 → `toHaveLength(3)` 红。
- 第 3 例 `forwards the clicked status to exactly one callback`
  - 删掉 untracked 按钮的 `onClick` → 第二次点击不产生调用 → `toHaveBeenLastCalledWith('untracked')` 与 `calledTimes(2)` 红。
  - 两档都写死 `'staged'` → 第二次 `lastCalledWith('untracked')` 红；都写死 `'untracked'` → 第一次 `toHaveBeenCalledWith('staged')` 红。
  - 每次点击回调两次 → `calledTimes(1)` / `calledTimes(2)` 红（区分「只回调一次」）。
  - 参数互换 / 多带参数 → `toHaveBeenCalledWith('staged')` 红。
  - 两段组合一起排除了「未调用」「重复调用」「参数写死」「第二次点击不触发」四类回归。

### 其它复核项

- `renderToolbar()` 的返回值：`container` 在第 1 例 52–53 行使用，`props` 在第 3 例 81–88 行使用；第 2 例直接 `renderToolbar()` 不接收返回值，未声明变量。**无未使用变量/import**（`fireEvent/render/screen`、`describe/expect/it/vi`、`TCopyProvider/zhCN`、组件均被使用）。
- 用例间隔离：`src/test-setup.ts` 有 `afterEach(cleanup)`，第 2 例的 `document.querySelector` 不会命中上一例残留 DOM；`getByRole` 也不会有重复匹配。
- 可访问名匹配成立：三个筛选按钮均有 `aria-label={t.changesStaged|changesModified|changesUntracked}`，`getByRole('button', { name })` 精确命中各自按钮。

## 新增发现

- 无。

## 记录不修

- 第 2 例用 `toContain` 断「含自己的计数」，严格意义上的「不含别人的计数」没有反向断言；结合「按钮子树取数 + 筛选行恰好 3 个按钮」已覆盖现实回归（来源互换/写死/挪到共享父容器），保留现状。
- 第 1 例的 `container.querySelector('input')` 比「无搜索框」更严（禁止任意 input）；属可选收紧，未来若工具栏加入非搜索输入需同步调整，不阻塞本轮。
- `.review-diffs/` 被环境清空中途发生，非本轮改动引入；稳定快照与报告副本见 `%TEMP%\opencode\review-diffs-rev6\`。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
