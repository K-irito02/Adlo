## 范围

- scope：icon-replace
- phase：r1
- rev：2
- 文件（8）：`app/components/Toast.tsx`、`design-system/icons.ts`（本轮新增两处修复）+ 上轮 6 个使用点 `NotificationCard.tsx`、`terminal/TerminalPaneView.tsx`、`browser/ExternalLinkError.tsx`、`file-tree/fileTree.tsx`、`workspace-changes-tree/WorkspaceChangesEntry.tsx`、`workspace-file-tree/WorkspaceFileTreeEntry.tsx`
- 只读上下文：`app/icons/status.tsx`、`app/icons/index.ts`（plugin-panel scope）、`design-system/__tests__/icons.test.ts`、`app/components/Toast.test.tsx`、`styles/components/toast.css`、`app/features/about/thirdPartyNotices.ts`

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上一轮（rev1）该 scope 主表为空，无 finding 需要关闭；rev1 报告「记录不修」中提出的两点（Toast 仍渲染三角、`design-system` 仍注册 `alert-triangle`）已在本轮 rev2 作为修复实现，属新变更而非上轮 finding 的关闭项。

### 本轮两处新修复的定向核验

1. **`Toast.tsx`：`warning: 'alert-triangle'` → `'alert-circle'`**（`Toast.tsx:35`）— 已核验，正确。
   - `TOAST_ICONS` 仍是 `Record<ToastType, IconName>`，三键（`success` / `warning` / `error`）齐全，未改结构。
   - 渲染路径未变：`Toast.tsx:77` `renderIcon(TOAST_ICONS[type], { size: 'sm', decorative: true }).value`；`renderIcon` 对存在的名字返回 `<svg class="icon icon--sm" ...>`，`decorative` 走 `aria-hidden`，与 `toast.css:41-52`（`.adl-toast__icon` 16×16 flex 居中、`svg{display:block}`）配合正常。`--icon-sm: 16px`（`styles/tokens.css:201`）。
   - 颜色仍由 `.adl-toast--warning svg { color: var(--color-warning) }`（`toast.css:59-62`）驱动，与图标形状无关；`toast.css:8` 注释「success (green), warning (orange), error (red)」仍成立，未提三角形。
   - 三种 type 的图标互不相同（`check-circle` / `alert-circle` / `x-circle`），语义区分未退化。

2. **`design-system/icons.ts`：删除 `AlertTriangle`**— 已核验，删除完整、无残留。
   - 类型联合（`icons.ts:17-118`，101 条）与 `ICON_PATHS`（`icons.ts:122-274`，101 条）条目数一致且 `Record<IconName, string>` 由编译器强制对齐；`'alert-triangle'` 在两处均已不存在（`icons.ts:28` 现为 `alert-octagon` → `alert-circle`，`icons.ts:135-137` 现为 `alert-octagon` → `alert-circle`），无「只删类型不删表」的半删状态。
   - 删除位置前后条目完整：`alert-octagon`（`icons.ts:135-136`）与 `alert-circle`（`icons.ts:137`）无被误删的行；两处 diff hunk 与源码逐行一致。

3. **`alert-circle` 存在且 SVG 合法**— 已核验。
   - 类型联合含 `'alert-circle'`（`icons.ts:29`）；`ICON_PATHS['alert-circle'] = '<circle cx="12" cy="12" r="10" /><path d="M12 8v4" /><path d="M12 16h.01" />'`（`icons.ts:137`）：单一 `<circle>` + 两段 `<path>`，标签闭合、属性引号成对，作为 `renderIcon` 内插到 `viewBox="0 0 24 24"`、`fill="none"`、`stroke="currentColor"`、`stroke-width="2"` 的 `<svg>` 中合法（`icons.ts:308-310`）。
   - 与既有几何测试一致：`design-system/__tests__/icons.test.ts:35-38` 断言 `alert-circle` 含 `<circle cx="12" cy="12" r="10"` 与 `M12 16h.01`，本轮未改动该用例，仍能通过（删掉注册条目会先编译失败，且该用例会拿到空串而变红）。

4. **删除 `alert-triangle` 后无其它消费方**— 已核验。
   - 全仓检索 `alert-triangle` / `IconAlertTriangle`：代码区零命中（`adlo/frontend/src`、`adlo/scripts`、`adlo/packages`、`adlo/src-tauri` 均无）；剩余命中全部是文档（`docs/**`）与 `thirdPartyNotices.ts` 的第三方许可图标名单（见下条）。
   - 全部 `renderIcon(...)` 调用点（`design-system/components.ts:99/143/273`、`app/components/{ErrorToast,FileOpNotice,Icon,ToastCard,Toast}.tsx`）实参均为字面量或 `IconName` 类型字段，不存在从外部数据（插件 manifest / IPC 字符串）按名查表的路径，故不会有运行时 `ICON_PATHS[undefined]` 静默空白。`renderIcon` 的 `if (!path) return raw('')` 兜底也未失去意义（仍防非法名）。
   - `app/icons/index.ts:121` 的 `IconAlertCircle` 导出与 `app/icons/status.tsx:18` 的定义成对（plugin-panel scope 的同一需求改动），与本 scope 无冲突、无重名。

5. **`thirdPartyNotices.ts` 的 `alert-triangle`**— 按简报约定不作为 finding。
   - `app/features/about/thirdPartyNotices.ts:61` 位于 `The following Lucide icons are derived from the Feather project:` 段，是 Lucide 上游 Feather 派生图标名单（外部格式常量，与本地 `IconName` 注册表无关）；`thirdPartyNotices.test.ts` 只锁段落/许可正文存在，不校验名单与本地注册表一致。删除本地图标不需要同步该许可名单（名单陈述的是上游 Lucide 的图标集合）。
   - 保留它是安全的：不引用 `IconName`，不参与 `renderIcon`，不会造成类型错误或运行时 undefined。

6. **测试 / 快照是否锁死 toast 图标名字或三角形形状**— 已核验，无需修复。
   - 全仓无 `__snapshots__` 目录、无 `toMatchSnapshot` / `toMatchInlineSnapshot` / 截图断言（`glob **/__snapshots__/**` 与 `toMatchScreenshot` 检索均空）。
   - `app/components/Toast.test.tsx`（38 行）只断言 shimmer class、文案、自动关闭与 `duration<=0` 常驻，未读取 `svg` 或图标名；`styles/components/toast.test.ts` 只断言 shimmer CSS 文本；`shared/__tests__/overlayManager.test.ts:46` 只断言 `.adl-toast` 选择器在 overlay 名单中。均与图标名字/形状无关。
   - `SortableWorkspaceList.test.tsx:106-107` 断言 info 按钮内不存在 `path[d="M12 8v4"]`，作用域限定 `.adl-icon-button--info` 内的 `IconCircleHelp`；本轮 `alert-circle` 虽含同样 path，但不在该按钮内，不会误红。
   - 删除性推演：本轮两处修复属 L1（图标条目替换，无选择器/层叠/布局改动），既有用例不承诺 shape，若回滚（Toast 改回三角、注册表加回三角）不会有用例变红——这与 rev1 已记录的判断一致（此类图标替换本仓不要求图形级测试），不新增回归风险。

7. **注释与实现逐句相符**— 已核验。
   - 两个文件本轮无新增/修改注释（`Toast.tsx` 仅 1 行值变更；`icons.ts` 仅删 1 条类型项 + 1 条表项），不存在「注释仍写三角」的漂移，也没有新增含绝对断言的注释。
   - `icons.ts:1-13` 文件头注释（SVG only、统一 viewBox/currentColor、stroke-width 2、圆角线帽、扩展 `ICON_PATHS`）与实际实现仍相符，`alert-circle` 完全遵守该约定（`<circle>`/`<path>` + 依赖 `.icon` 类的 `stroke` 规则）。

### 记录不修

- **文档残留（P5）**：`docs/design-system/components/components.md:310/367` 仍写 `renderIcon("alert-triangle", …)` 与 `warning → Triangle (alert-triangle)`；`docs/operations/ui-manual/rightpanel/tools/browser.md:784` 仍写「警告三角图标（IconAlertTriangle, 28px）」；`docs/specs/**`、`docs/plans/**` 的历史设计文本同理。均属 `docs/**`，交 P5 同步，不计入本 scope。
- **两套注册表半径差（预存）**：`app/icons/status.tsx:18-24` 的 `IconAlertCircle` 用 `r=9`（与同文件 check/x/circle 家族一致），`design-system/icons.ts:137` 的 `alert-circle` 用 `r=10`。本轮没有改变任一侧半径：6 个使用点走 status 家族（r=9），Toast 走 design-system（r=10）。24 viewBox 下 1 单位差在 16px 上约 0.67px，可忽略；不属本轮引入。
- **`design-system` 其它未消费条目（预存）**：`alert-octagon`（`icons.ts:135-136`）除 `icons.test.ts:40-42` 外无 UI 消费方，`listIcons()`（`icons.ts:313-315`，经 `design-system/index.ts:15` 导出）也无调用方。二者均为本轮 diff 之外的既有注册表/公共导出 API，且未与本轮的删除动作相互掩盖（`alert-triangle` 是 Toast 的唯一消费点，已改走 `alert-circle`）；删除属另一话题的 API 收口，不写进本 scope 主表。

## 新增发现

- 无（复审轮仅确认上轮修复，未发现新问题）。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
