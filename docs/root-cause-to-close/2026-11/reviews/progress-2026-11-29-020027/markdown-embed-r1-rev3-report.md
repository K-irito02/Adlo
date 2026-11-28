# markdown-embed — R1 rev3 审查报告

## 范围

工作树 `E:\AI-DIGITAL-LIFE\SourceWorkspace-worktrees\slot-2`，base=`40decd42c`，rev=3（定向复核 rev2 的 F1 / F2 + 本轮修复回归）。

只审本轮清单内代码文件：

- `adlo/frontend/src/app/features/preview/MarkdownPreview.tsx`
- `adlo/frontend/src/app/features/preview/markdownEmbed.ts`
- `adlo/frontend/src/app/features/preview/markdownPreviewUtils.ts`
- `adlo/frontend/src/app/features/preview/openByMethod.ts`
- `adlo/frontend/src/app/features/preview/useMarkdownEmbedSrc.ts`
- `adlo/frontend/src/app/regions/right-panel/FilePreviewRenderers.tsx`
- `adlo/frontend/src/app/regions/right-panel/panels/DiffEditorSection.tsx`
- `adlo/frontend/src/styles/regions/rightpanel/markdown-preview.css`
- 用例：`previewMediaWiring.test.ts`、`MarkdownPreview.test.ts`、`__tests__/MarkdownPreview.test.tsx`、`__tests__/markdownEmbed.test.ts`、`__tests__/openByMethod.test.ts`、`__tests__/FilePreviewRenderers.test.tsx`

未运行测试套件、未启动 dev server / 浏览器、未执行 git diff/log/show；未占用任何端口。结论来自源码静态核对与删除性推演（主代理已实测「null 分支改回直接 return」时 `falls back to the raw source when re-resolution fails` 变红，本报告采信）。

## 上轮问题关闭情况

- **F1（解析返回 null 不回退原始 src）— 已关闭。**
  - 非 PDF（图片 / 音频 / 视频共用一个分支）：`MarkdownPreview.tsx:79-85` 在 `!url` 时 `node.getAttribute('src') !== raw` 则写回 `raw`；图片/音视频共用同一代码路径，类型无分支，故三类都生效。`__tests__/MarkdownPreview.test.tsx:212-227` 从公共组件入口「resolver 先返回 URL → 换成返回 null 且内容不变」断言 `src` 回到 `./a.png`；删掉该写回后此断言必然停在旧 URL，用例变红（主代理已实测）。
  - PDF 失败：`MarkdownPreview.tsx:57-62` 撤掉旧 `iframe`、`removeAttribute('hidden')` 恢复回退链接。用例 `__tests__/MarkdownPreview.test.tsx:229-243` 断言 iframe 消失且 fallback 不再 hidden；删掉 `existing.remove()` 或 `removeAttribute` 任一行，该用例变红。
  - PDF 成功：`:70-77` 先 `existing?.remove()` 再 `fallback.setAttribute('hidden','')`，最后 `append(frame)`（不再 `replaceChildren`，符合 rev2 要求）。单次 effect 每个节点只解析一次，跨 effect 由 `cancelled` 丢弃旧结果，`node.querySelector('iframe')` 每轮先删后加，结构上不可能出现两个 iframe（含 rerender 同 resolver 切换场景）。
  - PDF 远程：`:63-69` 用**原始 `raw`**（非解析结果）判定 `^(?:https?:|blob:|\/\/)`，命中即删旧 iframe + 显示回退链接；本地媒体的 `/workspace/media` URL 虽为 http 也不会被误判，判定对象正确。用例 `__tests__/MarkdownPreview.test.tsx:178-191` 覆盖。
  - fallback 显隐：本轮成功路径改为保留 `.adl-md-pdf__fallback` 并加 `hidden`。`markdown-theme-vars.css:394-396` 的 `.markdown-body [hidden] { display: none !important; }` 对本组件容器（`MarkdownPreview.tsx:160` 根节点同时带 `markdown-body`）生效，`!important` 压过 `markdown-preview.css:779-782` 的 `display: inline-block`，成功态不会残留可见链接；失败/远程态 `removeAttribute` 后恢复可见。三种路径显隐与 iframe 数量均正确。
  - 跨工作区同内容场景：resolver 依赖 `[workspaceId, currentRelPath]`（`useMarkdownEmbedSrc.ts:15-19`），identity 变化触发 effect，effect 依赖 `[sanitizedHtml, resolveEmbedSrc]`，`sanitizedHtml` 未变也会重跑 → 失败即回退，旧工作区 URL 不再残留（文件面板 `key={filePath}` 复用同名路径、变更面板无 key 两处均覆盖）。
- **F2（JSDoc「不传时行为与旧版一致」与音视频/PDF 渲染矛盾）— 已关闭。** `markdownPreviewUtils.ts:23-25` 已改为「返回 null 时回退到原始 `src`。不传时图片仍带原始 src，音视频/PDF 按扩展名渲染（沿用原始 src / 回退链接）」；`markdownEmbed.ts:21` 改为「越界、路径未知、探测失败：返回 null，调用方回退到原始 `src`」。与实现逐句相符：图片/音视频 `setAttribute('src', raw)`、PDF 走 `.adl-md-pdf__fallback` 链接（其 `href` 即原始 src，`markdownPreviewUtils.ts:415`）。

## 新增发现

无主表项。本轮改动未发现新引入的行为回归或注释/实现漂移。

## 记录不修

- PDF **成功路径**的「fallback 加 hidden」与「只保留一个 iframe」没有独立断言：现有 `injects an iframe for pdf embeds`（`__tests__/MarkdownPreview.test.tsx:166-176`）只断言 iframe src，删掉成功分支的 `fallback?.setAttribute('hidden','')` 不会变红。代码当前正确（隐藏由上文 `!important` 规则保证），建议后续在该用例补一句 `expect(fallback.hasAttribute('hidden')).toBe(true)` 以锁住成功态；不构成行为/事实错误，故不入主表。
- `MarkdownPreview.tsx:87-89` 的 `catch` 分支只 `console.warn`，不写回原始 src；注释「失败时回退原始 src，绝不让上一次的旧 URL 留在节点上」在语义上限定于 resolver 按契约返回 null 的分支。默认 resolver 的失败链路（`probeMediaSource` 把网络异常映射为 `IpcResult`、`requestMediaSource` 只返回 ok/error）不会抛异常，故该路径实际不可达；如未来允许抛异常的 resolver，需同步收紧措辞。
- null 回退用 `setAttribute('src', raw)` 会把 DOMPurify 按 URI 白名单剥掉的 scheme 原样写回（如 `blob:`、盘符绝对路径）。目标元素仅 `img/audio/video`，DOMPurify 已放行的危险协议（`javascript:`、`data:text/html`、`data:image/svg+xml`）在 markdown-it `validateLink` 阶段即被拒（`node_modules/markdown-it/lib/rules_inline/image.mjs:40-45` 失败时置空 href），无可利用面，故记录不修。
- `MarkdownMediaKind` 仍为导出类型但无外部消费（rev1/rev2 已记，风格项）。
- `blob:` / 协议相对 `//` 的远程 PDF 守卫分支仍无独立用例（rev2 已记，主向量已锁）。
- 本地 PDF iframe 仍无 `sandbox`（rev2 已评估：本地媒体端点无脚本注入面）。
- fallback 文案用 `alt || src`（内部 md 文本，非 i18n 展示串），维持既有判断。
- `README.md` / `README.en.md` / 进度文件的事实与措辞留给 P5。
- 验证建议（非需修复）：本轮未改 CSS，但成功态隐藏依赖 `[hidden]` 级联，建议主代理按简报 §5.7 用 `ui-probe` 采一次亮/暗两套 `.adl-md-pdf__fallback` 的 `display` 作为计算样式证据。

## 结论

- 需修复项：0
- 分级：critical 0 / high 0 / medium 0 / low 0
- 本轮零问题：rev2 的 F1、F2 均已关闭，未发现本轮修复引入的回归。
