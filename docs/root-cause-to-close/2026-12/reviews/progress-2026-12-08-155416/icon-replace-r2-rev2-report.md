## 范围

- scope：icon-replace
- phase：r2
- rev：2
- 文件（11）：`app/components/NotificationCard.tsx`、`app/components/Toast.tsx`、`app/components/terminal/TerminalPaneView.tsx`、`app/features/browser/ExternalLinkError.tsx`、`app/features/file-tree/fileTree.tsx`、`app/features/workspace-changes-tree/WorkspaceChangesEntry.tsx`、`app/features/workspace-file-tree/WorkspaceFileTreeEntry.tsx`、`design-system/icons.ts`、`design-system/index.ts`、`design-system/tokens.ts`、`styles/tokens.css`
- 只读上下文（不产出 finding）：`app/icons/{index,status}.tsx`（plugin-panel owner）、`design-system/__tests__/icons.test.ts`、`styles/components/icon.css`、`app/features/about/thirdPartyNotices.ts`、`styles/index.css`、`.agents/rules/design-system.md`

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1 `listIcons()` 零消费方 → 已关闭。**
  - `design-system/icons.ts:290-310` 现以 `renderIcon` 收尾，`listIcons` 函数体与被其消费的 `Object.keys(ICON_PATHS)` 整段已删；文件尾为 `  );\n}` 后单一换行，无残留空段。
  - `design-system/index.ts:13` 已合并为 `export { renderIcon, type IconName, type IconSize, type RenderIconOptions } from './icons';`，`listIcons` 不再转出。
  - 全仓（`adlo/**` 含 `scripts` / `packages` / `frontend/dev` / `e2e`、`docs/**`）检索 `listIcons`：零命中。删除性推演：无任何用例断言该函数，恢复它不会让任何测试变红 —— 与「它本就没有消费者」一致，属纯死代码清除，不要求新增回归。

- **F2 `IconSize` 的 `'2xl'` 不可达 → 已关闭，四处同步删净。**
  - 类型联合：`icons.ts:120` `export type IconSize = 'xs' | 'sm' | 'md' | 'lg' | 'xl';`（已去 `'2xl'`）。
  - 映射：`icons.ts:283-289` `SIZE_CLASS` 现 5 键 `xs/sm/md/lg/xl`，`'2xl': 'icon--2xl'` 已删。
  - token 枚举：`design-system/tokens.ts:92` `ICON_SIZE_TOKENS = ['icon-xs', 'icon-sm', 'icon-md', 'icon-lg', 'icon-xl'] as const;`（已去 `'icon-2xl'`）。
  - CSS 值：`styles/tokens.css:199-204` 现 `--icon-xs: 12px` … `--icon-xl: 32px`，`--icon-2xl: 48px` 已删。
  - 全仓再检索 `icon--2xl` / `--icon-2xl`：`adlo/**` 零命中，唯一残留是文档 `docs/design-system/foundations/tokens.md:66`（见「记录不修」，交 P5）。

### 本轮定向复核项

1. **`IconSize` 与 `SIZE_CLASS` 键集是否仍一一对应**— 一致，且每个键都有对应 CSS 规则。
   - 脚本比对：`IconSize` 成员 `['xs','sm','md','lg','xl']`、`SIZE_CLASS` 键 `['xs','sm','md','lg','xl']`，`typeOnly: [] / sizeKeysOnly: []`（双向零差集）；`Record<IconSize, string>` 由编译器闭合，漏键即编译失败。
   - 五个值类 `icon--xs/sm/md/lg/xl` 在 `styles/components/icon.css:23-42` 全部有真实规则（逐条命中，`missing css: []`），不再存在「映射有类名、CSS 无规则」的本次修复前缺陷。
   - `SIZE_CLASS[size]`（`icons.ts:305`）在 5 键闭合下不可能为 `undefined`，兜底 `raw('')` 无关此路径。

2. **`IconName` 与 `ICON_PATHS` 是否仍一一对应**— 一致（本轮两项删除都未动图标表）。
   - 类型联合 101 项、`ICON_PATHS` 101 键，`typeOnly: [] / pathsOnly: [] / dupes 0`；`'alert-triangle'` 仍在两处均不存在，`'alert-octagon'`（`:135-136`）与 `'alert-circle'`（`:137`）条目完整。

3. **`check:comment-claims` 是否被本轮改动波及**— 未波及。
   - 按 `comment-claims.mjs` 的规则（`CLAIM_PATTERN` / `NUMERIC_CLAIM_PATTERN`，只判 `git diff` 的**新增**注释行）对本轮 11 个文件逐一扫描新增行：本轮 scope 内新增行**全部是代码行**（`import { IconAlertCircle … }`、`<IconAlertCircle … />`、`warning: 'alert-circle'`、`export type IconSize = …`、单行 `export {…} from './icons'`、`ICON_SIZE_TOKENS = […]`），注释行数为 0，故无新增绝对/计数断言可被打标。
   - 既有注释未被删除动作带偏：`icons.ts:1-13` 文件头（SVG only / 统一 viewBox / stroke-width 2 / 「扩展 `ICON_PATHS`，未用图标保留字面量、`renderIcon()` 只输出请求项」）与实现仍逐句相符——它只描述 `ICON_PATHS` + `renderIcon`，从未提及 `listIcons` 或尺寸枚举，故删 `listIcons` / `'2xl'` 不产生文本漂移；`styles/tokens.css:199` 的 `/* --- Icon size tokens --- */` 仍是该段唯一分母且内容为纯 token 列表，无计数表述。

4. **本轮 scope 内是否引入新的死代码**— 无。
   - `icons.ts`：删除后仅剩 4 个导出（`IconName` / `IconSize` / `RenderIconOptions` / `renderIcon`），`import { raw, type RawHtml }`（`:15`）两者仍在用（`:296`、`:307`、`:291` 返回类型），无孤立导入。
   - `index.ts`：合并后的 4 个符号各有真实消费方（`renderIcon` 见 `app/components/{ErrorToast,FileOpNotice,Icon,Toast,ToastCard}.tsx` + `design-system/__tests__/icons.test.ts`；`IconName` 见 `ActionButton/ErrorToast/Icon/Toast/ToastCard`；`IconSize` 见 `app/components/Icon.tsx`；`RenderIconOptions` 见 `icons.ts` 内部签名）。
   - `tokens.ts` / `tokens.css`：`ICON_SIZE_TOKENS` 与 `--icon-*` 仍 5 对 5，`getIconSizeVar` 的入参类型 `IconSizeToken` 仍由该列表派生，删除后无悬空引用。
   - 11 个文件中无 `console.*` / `debugger` / `@ts-ignore` / 未使用导入（导入符号逐个核对，均 ≥2 次出现：定义 + 使用）。

5. **本轮 scope 内是否引入新的失效注释**— 无（见复核项 3）。

## 新增发现

- 无。

## 记录不修

- **文档残留（P5）**：`docs/design-system/foundations/tokens.md:66` 仍写 `` `--icon-xs` (12 px) → `--icon-2xl` (48 px) ``，而 `--icon-2xl` 已随本轮删除。同一文档的引用链（`:3` 指向 `design-system/tokens.ts` 与 `styles/tokens.css`）仍有效。按简报 `docs/**` 交 P5，不计入本 scope；`check:repo` / `check:docs-links` 只校验链接与选择器存在，不校验尺寸区间文本。
- **`design-system/components.ts` + `design-system/tokens.ts` 的零生产导出（预存，已有明文决定）**：`renderButton/renderPill/renderSegmentedControl/renderCard/renderBanner/renderNavItem/renderStatTile` 与 `CSS_TOKEN_PREFIX/getCssVarName/getSpacingVar/…`、`SPACING_TOKENS/ICON_SIZE_TOKENS/…` 在 `adlo/**` 无生产导入（测试里的 `renderCard`/`renderButton` 均是各自文件内的局部 helper，非本模块导入）。这不是遗漏，而是仓库已明文记录的保留决策：`styles/index.css:10-13` 写明「唯一例外是 design-system/components.ts 的 renderNavItem/renderStatTile 输出字符串中含 nav__item/stack/cluster 类名（0 生产导入，仅转导出），如未来挂载需自带样式，勿复活 layout.css」；`.agents/rules/design-system.md:168-178` 把 `tokens.ts` 定义为「Design Token 类型定义」真源并说明导出列表「可在运行时用于遍历或校验」。二者均未被本轮 `listIcons` / `'2xl'` 删除掩盖或改变（本轮只删了图标注册表里一个函数与一个尺寸），故不写进主表，不做 API 收口。
- **注册表零引用图标名（预存，预期形态）**：`IconName` 中约 62 个名字（`home`/`tasks`/`bell`/`shield`/`monitor`/`keyboard`/`columns`/`pin`/`mail`/`mic`/`lightbulb`/`at-sign` 等）在 `adlo/**` 无字符串字面量消费。`icons.ts:10-12` 明示该表「未使用图标保留字面量、`renderIcon()` 只输出请求项」的 tree-shake 友好设计，属注册表正常形态，非死代码（与 r2 rev1 结论一致）。
- **`IconSize` 的 `'lg'` / `'xl'` 无实际调用方**：现有 `renderIcon(...)` 调用点只传 `'xs' | 'sm' | 'md'`（`components.ts:99/143/273`、`ErrorToast.tsx:33`、`ToastCard.tsx:24`、`Toast.tsx:77`、`Icon.tsx:13`、`FileOpNotice.tsx:129`、`ErrorToast.test.tsx` 断言 `icon--md`）。保留原因是这两档已有完整 CSS 规则（`icon.css:35-42`）且属同一尺寸阶梯；删除属「尺寸档位收口」的另一话题，本轮 `'2xl'` 的问题正是「无规则 + 无调用」，两者不同类，不连带处理。
- **`renderIcon` 的 `if (!path) return raw('')`（`icons.ts:295-297`）**：`Record<IconName, string>` 闭合，类型正确调用方不可达；作为跨模块公共渲染边界保留「非法名不炸渲染」兜底合理（与前轮结论一致）。
- **`WorkspaceFileTreeEntry.tsx:189` `console.warn('[WorkspaceFileTreeEntry] clipboard write failed')`**：剪贴板失败的生产告警，属正当错误路径日志，按简报不降级。
- **`thirdPartyNotices.ts:61` 的 `alert-triangle`**：Lucide 上游 Feather 派生图标名单（外部格式常量，不引用 `IconName`），不同步本地注册表删除。
- **两套注册表 `alert-circle` 半径差（`status.tsx:18-24` r=9 vs `icons.ts:137` r=10）**：本轮未改动任一侧，预存。
- **测试是否守护本次两项删除**：`listIcons` 与 `'2xl'` 均无用例引用（`design-system/__tests__/icons.test.ts` 只断言 4 个 chevron + `alert-circle`/`alert-octagon`/`info` 的 `path d`），恢复任一者都不会有测试变红。属纯不可达/零消费清除，删除本身即证据（类型层 `Record` 闭合 + 映射/CSS 逐键对齐由脚本复算保证），本仓对此类改动不要求图形级或枚举级回归测试。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
