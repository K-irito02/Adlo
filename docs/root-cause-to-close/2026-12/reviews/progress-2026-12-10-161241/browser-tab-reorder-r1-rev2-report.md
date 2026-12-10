## 范围

- scope：browser-tab-reorder
- phase：r1
- rev：2
- owned 文件（本轮有 diff）：
  - `adlo/frontend/src/app/features/browser/useOpenTabReorder.ts`
  - `adlo/frontend/src/app/features/browser/BrowserOpenTabFlatList.tsx`
  - `adlo/frontend/src/app/features/browser/__tests__/BrowserOpenTabFlatList.test.tsx`
- 只读上下文：`BrowserOpenTabFlatListItem.tsx`、`features/file-tree/CustomScrollArea.tsx`、`useOpenTabReorder.test.ts`（仅确认无第三个调用点）、rev1/rev2 diff、`browser-flat-list.css` / `file-tree-core.css`（沿用 rev1 的几何核对结论）。
- 本轮 rev2 相对 rev1 只改了测试文件（hook/component 的 rev1 与 rev2 diff 内容与 blob 哈希一致：`9af910d5a`、`f3b232ee3`），新增 2 条反向用例。
- 未运行任何测试（按简报用删除性推演）；未启动 dev server / 浏览器，未占用端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（rev1，low，反向用例缺失 / 注释把两个防误伤条件写成既有事实）：**已关闭**。
  - 两条新增反向用例都从公共入口 `BrowserOpenTabFlatList` 进入：真实 `render` + `fireEvent.pointerDown`（命中行）+ `pointerMove`/`pointerUp`（window 监听），没有 `as unknown as` 调私有函数或读内部字段。
  - (1) `does not drop at the end when the pointer is outside the list zone`（测试文件 `:264-302`）：`elementFromPoint` 返回挂在 `body` 下的临时 div、`clientY=40`。删除 `if (!zone || (zone !== element && !zone.contains(element))) return null;` 后，`zone` 仍能取到 `.adl-multitree-scroll`，末行 `bottom=30`、`40>30` → 返回 `visibleTabs.length=2`，`validateTarget(normal-a, 2)`（`pinnedCount=0`）通过 → `onReorderTabs` 被调用，断言变红。锁定「落点必须仍在本列表 / 滚动容器内」。
  - (2) `does not drop at the end when the pointer is above the last row`（测试文件 `:304-340`）：`elementFromPoint` 返回 `.adl-multitree-scroll`、`clientY=10 < last.bottom=30`。把末行判断改成无条件 `return visibleTabs.length`（或删掉 `clientY > last.getBoundingClientRect().bottom`）→ 返回 2 → 同上通过 `validateTarget` → 断言变红。锁定「指针必须在最后一行下方」。
  - 两条负向断言不是空断言：拖拽的是 `normal-a`、`pinnedCount=0`，只要进入末尾分支就必然合法并调用 `onReorderTabs`（与 rev1 已说明的 pinned 用例不同，那条无法区分「空区未识别」与「validateTarget 拒绝」）。
  - 实现注释「仅当落点仍在本列表容器内、且指针在最后一行下方时才判为末尾」的两半现在各自都有会变红的用例，rev1 的「注释把两者写成既有事实」不再成立。
  - 补充：主代理记录的「9 passed / 2 failed」对应把整段分支替换为无条件返回的删法；单独删除任一条件也会各自打红对应用例 —— `contains` 的放宽语义另由 rev1 正向用例（`elementFromPoint → ul`）锁定，`zone !== element` 因 `contains` 自反而冗余，属实现细节、无回归风险。
  - 测试污染核对：临时节点 `outsider` 在 `finally` 中 `remove()`；`document.elementFromPoint` 在 `finally` 中还原（与本文件既有 6 处写法一致）；`body` 上的 `adl-browser-tab-dragging` / `adl-browser-dnd-not-allowed` 由 `pointerup → cleanup` 移除。无新增全局残留。
  - 标题与断言方向：新增 4 条与末尾空区相关的标题都与其断言方向一致（drop / not drop）；仅第 (2) 条标题的几何措辞不严谨，见「记录不修」。

## 新增发现

- 无。

（rev2 的 hook / component diff 与 rev1 相同，无实现层新变更；新增的 `listRootRef` 参数为 `RefObject<HTMLElement | null>`，调用方传 `RefObject<HTMLUListElement | null>` 协变可赋值；`useRef` 返回的 ref 对象稳定，加入 effect 依赖不会重复订阅；全仓调用点仅 `BrowserOpenTabFlatList.tsx:38`，`useOpenTabReorder.test.ts` 只用纯函数导出，无漏改调用方。）

## 记录不修

- `BrowserOpenTabFlatList.test.tsx:304` 标题 `does not drop at the end when the pointer is above the last row` 与几何口径不符：`setRect` 后末行矩形为 0–30，`clientY=10` 实际位于末行内部（同用例注释也写的是「指针仍在最后一行内部」）。断言本身锁的是「未到 `last.bottom`」，标题改为「not below the last row」更准确；属测试文案措辞而非断言缺口，记录。
- 同一用例用 `elementFromPoint → .adl-multitree-scroll` 搭配位于末行矩形内的 `clientY`，真实命中测试不会出现这一组合；但作为对 `clientY > last.bottom` 守卫的确定性锁仍然有效，保留。
- rev1 已记录、本轮未变化：`useOpenTabReorder.ts:102` 硬编码 `.adl-multitree-scroll`（换滚动容器类名时 `zone` 回退成 `listRoot`，空区修复会静默失效）；pinned 结尾用例无法区分「空区未识别」与「validateTarget 拒绝」（公共可观测信号相同）。均为设计耦合 / 可观测性限制。
- 既有写法（非本轮引入）：`document.elementFromPoint` 以赋值方式还原，若原值为 `undefined` 会留下值为 `undefined` 的自有属性；本文件既有用例同形，对同文件后续用例无可观测影响，记录。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
