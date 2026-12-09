## 范围

- scope：translate-plugin；phase：r1；rev：4
- owner 文件：`adlo/packages/builtin-plugins/translate/content.js`、`content.mjs`、`content.test.mjs`、`panel/index.html`；依据为本轮四份 `*-r1-rev4.diff` 快照。
- 方式：只读静态审查 + 与 rev3 快照逐文件比对（`content.js` 12279→12279、`content.mjs` 4967→4967、`panel/index.html` 4576→4576 字节数一致，`content.test.mjs` 10204→10230 仅「无工作项」用例变更）+ 删除性推演。未实跑测试、未启动服务、未改动源码；未占用端口。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-09-212417.md` 事项 3 / 4。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（「无工作项」用例未锁 `return;`，删掉 return 仍全绿）— **已关闭**。
  - `content.test.mjs:235-246` 现按整段规范化文本匹配：`const compact = js.replace(/\s+/g, " ")`，断言 `compact.includes('if (work.items.length === 0) { showStatus((copy) => copy.noText(), "done"); return; }')`。
  - 与实现对照：`content.js:573-576` 恰好是
    `if (work.items.length === 0) {` / `showStatus((copy) => copy.noText(), "done");` / `return;` / `}`；空白折叠后与断言串逐字相等，当前实现为绿。
  - 删除性推演：删掉 `content.js:575` 的 `return;` 后，折叠结果变成 `... "done"); }`，不再包含以 `return;` 结尾的整段串，`includes` 必为 false → 用例变红。由于是定长子串匹配（非"包含两个片段"），不存在其它语句补位的可能，推演结论确定（未实跑）。
  - 用例标题「all-blank pages report no text instead of falling back to the endpoint API」与断言现已一致：断言锁住了提示 `noText()` + 立即 `return;`，即不会继续落到后续宿主 / 端侧分支。
- rev4 只改动该用例，其余三份 owner 文件与 rev3 快照字节数一致，未见修复引入的回归。

## 新增发现

- 无。

## 记录不修

- 新断言为精确格式化文本匹配：若守卫被等价改写（如 `showStatus(\n (copy) => copy.noText(),\n "done",\n);` 或调整参数写法），用例会误红。rev2/rev3 已记录内容脚本源码文本锁的同类成本，属可接受。
- 用例未锁定守卫位于 `if (canUseHost())` 之前（rev3 建议中的「顺带」项）：若把整段守卫移动到宿主分支之后，文本仍存在、用例仍绿，而 N1 的「误回退」会复现。当前实现顺序正确，且移动守卫属刻意改动，暂不单独立项。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
