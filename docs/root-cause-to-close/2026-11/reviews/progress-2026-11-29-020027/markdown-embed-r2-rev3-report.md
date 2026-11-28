# markdown-embed — R2 rev3 清理审查报告

## 范围

工作树 `E:\AI-DIGITAL-LIFE\SourceWorkspace-worktrees\slot-2`，base=`40decd42c`，rev=3（R2 清理面：死代码 / 重复守卫 / 重复解析 / 诊断日志 / 重复逻辑 / CSS 冗余）。

只审清单内代码文件（`manifest-rev3.md`）：

- `adlo/frontend/src/app/features/preview/MarkdownPreview.tsx`
- `adlo/frontend/src/app/features/preview/markdownEmbed.ts`（新）
- `adlo/frontend/src/app/features/preview/markdownPreviewUtils.ts`
- `adlo/frontend/src/app/features/preview/openByMethod.ts`
- `adlo/frontend/src/app/features/preview/useMarkdownEmbedSrc.ts`（新）
- `adlo/frontend/src/app/regions/right-panel/FilePreviewRenderers.tsx`
- `adlo/frontend/src/app/regions/right-panel/panels/DiffEditorSection.tsx`
- `adlo/frontend/src/styles/regions/rightpanel/markdown-preview.css`
- 用例：`previewMediaWiring.test.ts`、`MarkdownPreview.test.ts`、`__tests__/MarkdownPreview.test.tsx`、`__tests__/markdownEmbed.test.ts`、`__tests__/openByMethod.test.ts`、`__tests__/FilePreviewRenderers.test.tsx`

上下文只读核对：`adlo/frontend/src/app/stores/mediaSourceResolver.ts`、`adlo/frontend/src/app/regions/right-panel/fileTypeRouter.ts`、`adlo/frontend/src/styles/vendor/markdown-theme-vars.css`、`adlo/frontend/src/app/features/preview/LazyPreviews.tsx`、`adlo/frontend/src/app/regions/right-panel/EditorSurfaceShell.tsx`、`adlo/frontend/src/app/features/preview/markdownTheme.ts`。

未运行测试套件、未启动 dev server / 浏览器、未执行 git diff/log/show、未占用任何端口。结论全部来自源码静态核对与删除性推演。

## 上轮问题关闭情况

R1 rev3 主表为零问题，无未关闭的上一轮 finding。对 R1 rev3 报告里 4 条「记录不修」做定向复核：

- `MarkdownMediaKind` 导出无外部消费 — 仍成立。全仓仅 `markdownPreviewUtils.ts:32`（定义）与 `:51`（返回类型）引用，无外部 import。已在下方「记录不修」延续。
- PDF 成功态 fallback 隐藏缺独立断言 — 仍成立。`__tests__/MarkdownPreview.test.tsx:166-176` 仍只断言 iframe src，未断言 `fallback.hasAttribute('hidden')`；代码本身正确（`markdown-theme-vars.css:394-396` 的 `[hidden]{display:none!important}` 压过 `markdown-preview.css:779-782`）。非行为错误。
- catch 分支不回退原始 src — 仍成立（`MarkdownPreview.tsx:87-89`）。默认 resolver 链路不会抛出（`markdownEmbed.ts:41-42` 的 `requestMediaSource` 恒返回 `IpcResult`），该路径不可达。
- null 回退可能写回被 DOMPurify 剥掉的 scheme — 仍成立且不可利用（目标仅 `img/audio/video`；危险 `data:` 子类型在 markdown-it `validateLink` 阶段即被拒/置空）。

## 新增发现

无主表项（无 critical/high/medium，也无改变行为或事实的 low）。

R2 六条覆盖面的核查结论：

| 覆盖面 | 结论 |
| --- | --- |
| 死代码 / 未使用导出 / 只被测试使用的包装 | 无阻断项；`MarkdownMediaKind`、`mediaKindFromSrc` 导出、`data-adl-md-kind` 非 pdf 值仅测试消费，见记录 1–3 |
| 根因修复后多余的防御 / 重复守卫 | PDF 两条失败分支体完全重复（记录 5）；成功分支缺同值守卫而失败分支有（记录 6）；`!url` 提前返回、`isConnected`、`cancelled` 三道语义不同，均必要，不误报 |
| 重复解析 | `resolveMarkdownEmbedSrc` 与 `requestMediaSource` 各解析一次工作区根（记录 4）；图片每次 `sanitizedHtml` 变化都会重新 HEAD 探测，属本轮既有实现，非 rev3 修复引入 |
| 诊断日志 / console.warn | 唯一一处应保留，不降级（记录 13） |
| 同一逻辑多处重复 | 两处「远程 src」判定集合有意不同（`data:` 被 PDF 守卫排除），不能直接合并；`changePreview?.path ?? selectedChangePreviewPath` 三处重复（记录 9）；`mediaKindFromSrc` 与 `fileTypeRouter.ts` 扩展名表重叠但集合有意收窄（记录 8） |
| CSS 未使用选择器 / 冗余属性 | 6 个新选择器均有生产消费；`.adl-md-image` 整条规则无效（记录 7）、`.adl-md-video` 内 `max-width` 冗余（记录 8 的 CSS 部分） |

## 记录不修

**死代码 / 未使用导出**

1. `markdownPreviewUtils.ts:32` `MarkdownMediaKind` 无外部消费（已知记录）。可改为非导出，或并回 `mediaKindFromSrc` 的返回类型。
2. `markdownPreviewUtils.ts:51` `mediaKindFromSrc` 的 `export` 仅服务单测（生产消费在同文件 `:404`）。同一映射已由 `MarkdownPreview.test.ts:58-89` 从渲染入口覆盖，可去掉 `export`；属测试便利，非缺陷。
3. `markdownPreviewUtils.ts:407` `data-adl-md-kind` 只有 `pdf` 值有生产读取点（`MarkdownPreview.tsx:54`），`image/audio/video` 值仅测试断言、CSS 走 class 不走该属性。不是无用属性（分类信息本身驱动标签选择），仅“值域多于消费点”。

**重复守卫 / 重复解析**

4. `markdownEmbed.ts:33` 与 `mediaSourceResolver.ts:43` 各调用一次 `resolveWorkspaceRootForMedia`（后者在 `requestMediaSource` 内部）。同一 `state` + `workspaceId` 必然同结果，只是多一次 `recentWorkspaces.find`；`markdownEmbed` 需要根路径做相对化，无法在不改 API 的前提下省掉。
5. `MarkdownPreview.tsx:57-61`（`!url`）与 `:65-69`（远程 PDF）两条分支体逐行相同，可合并为 `if (!url || REMOTE_RE.test(raw))`。纯可读性，行为等价（`data:` 与 `blob:` 现有差异必须保留：`!url` 只在解析失败时命中，远程守卫另行排除 `data:`）。
6. `MarkdownPreview.tsx:86` 成功分支直接 `setAttribute('src', url)`，PDF 成功分支先 `existing?.remove()` 再重建 iframe，都没有「与当前值相同则跳过」的保护；而失败分支 `:81` 有 `getAttribute('src') !== raw` 守卫。resolver 身份变化但解析结果不变（同文件切回、远程 src 透传）时会重写相同 `src` / 重建 iframe，可能引起图片或 PDF 重载。属优化项，自 rev1 起既有，本轮未引入回归。

**重复逻辑**

7. `markdownPreview.css:751-754` `.adl-markdown-preview .adl-md-image { max-width:100%; height:auto }`：`max-width` 已被 `markdown-theme-vars.css:450` `.markdown-body img { max-width:100% }` 覆盖（且组件根节点同时带 `markdown-body`），`height:auto` 是 `<img>` 初始值，全仓无其它 `img { height }` 规则。整条规则当前不产生任何计算值变化，属冗余属性。
8. `markdownPreview.css:759` `.adl-md-video` 的 `max-width:100%` 与同规则 `width:100%` 冗余；`display/width/margin` 与 `.adl-md-audio`（`:765-769`）可合并选择器，纯风格。另：`mediaKindFromSrc` 的音频/视频扩展名集合与 `fileTypeRouter.ts:81-113` 重叠但有意收窄（浏览器可播放子集），不建议共用同一张表。
9. `DiffEditorSection.tsx:223-226`、`:204`、`:232` 三处重复 `changePreview?.path ?? selectedChangePreviewPath`；`:197` 的 markdown key 只取 `changePreview?.path`（口径差异，不是本轮改动）。可把 `previewPath` 提到 hook 之前复用。无行为变化。

**测试**

10. `previewMediaWiring.test.ts:20-26` 用 `readFileSync` + 正则断言 `DiffEditorSection.tsx` 源码文本，只锁调用字样、不覆盖行为。该文件既有同类「接线」测试（`:10-18`），在 DiffEditorSection 无渲染级用例的前提下作为接线守卫可接受；若后续补渲染用例可删。
11. `FilePreviewRenderers.test.tsx:25-26` 模块级可变 `markdownProps` 跨用例共享、未在 `beforeEach` 重置；当前每个 md 分支用例都会重新渲染并覆盖，暂无串扰。
12. `__tests__/markdownEmbed.test.ts:51` `fakeState` 的 `Pick<StoreState, 'appInfo' | 'recentWorkspaces' | 'externalFileRoots'>` 含 `externalFileRoots`，但无用例传入，测试类型冗余。

**日志（保留项）**

13. `MarkdownPreview.tsx:88` `console.warn('[markdown-preview] embed source resolution failed:', error)` 应保留，不降级也不删除：resolver 由调用方注入、签名允许 reject，空 catch 违反 `error-handling.md`；带上下文前缀且与 `revealSourceLine.ts:163` 的既有 warn 用法一致，非调试遗留。

**延续既有记录（不重复展开）**

14. PDF 成功态 fallback 隐藏缺独立断言；`catch` 不回退原始 src；null 回退写回原始 scheme；本地 PDF iframe 无 `sandbox`（rev2 已评估：本地媒体端点无脚本注入面）——均沿用 R1 rev3 结论。
15. `README.md` / `README.en.md` / 进度文件的措辞与事实留给 P5，不在 R2 主表。

## 结论

- 需修复项：0
- 分级：critical 0 / high 0 / medium 0 / low 0
- 本轮零问题：R2 清理面核查（死代码、重复守卫/解析、诊断日志、重复逻辑、CSS 冗余）未发现阻断项；列出的 12 条均为可选清理或既有记录，不改变行为与事实。
