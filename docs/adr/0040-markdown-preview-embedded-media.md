# 0040 Markdown 预览内嵌资源统一走工作区媒体端点

- Status: Accepted
- Date: 2026-11-29
- Domain: 文件预览 / Markdown

## Context

文件面板与变更面板的 Markdown 预览此前只处理正文链接；`![](相对路径.png)` 的 `src` 由 markdown-it 原样输出，WebView 按应用自身 origin 解析，工作区文件不可达，图片全部 404。同类产品（VS Code / Obsidian / Typora / GitHub）都支持相对路径内嵌，只是本地文件来源方式不同（自定义协议 / webview resource roots / 服务端重写）。

本仓已有 `workspace.mediaSource` → `GET /workspace/media`（HEAD 探测 + Range 流式，双端同构）与 `resolveMarkdownFileLink`（相对 md 目录、`/` 工作区根、盘符绝对路径、`file://`、UNC/越界拒绝）。

## Decision

1. 内嵌资源只复用 `/workspace/media`，不新增自定义协议，不启用 Markdown 原始 HTML。
2. `![]()` 按扩展名分流：图片 `<img>`；`.mp3/.wav/.m4a/.ogg/.flac` → `<audio>`；`.mp4/.webm/.ogv/.mov/.m4v` → `<video>`；`.pdf` → 内嵌 iframe。未知扩展名仍按图片处理。
3. 本地路径规则与正文文件链接完全一致（复用 `resolveMarkdownFileLink`），越界或不存在时回退原始 `src`。
4. 远程 `http(s)` / `data:` 原样加载；远程 PDF 只保留回退链接，不注入 iframe，避免第三方页面在预览区执行脚本、绕过工作区边界与 DOMPurify。
5. 解析在渲染后按 `data-adl-md-src` 逐项进行；文件面板与变更面板共用 `useMarkdownEmbedSrc`，各自使用文件所属工作区与相对路径。
6. 图片 `loading="lazy"`；解析失败（切换工作区、资源被移除）回退原始 `src`，不残留旧工作区 URL。

## Alternatives considered

- **自定义 `adl-asset://` 协议**：需要新增 Tauri 协议与 capability，浏览器预览还要另做一套，违背双端同构。
- **直接使用 Tauri `asset:` 协议**：当前 `assetProtocol` scope 只覆盖背景图目录，扩大 scope 等于把整个工作区暴露给 asset 协议。
- **开启 markdown-it `html: true` 支持 `<video>/<iframe>`**：扩大 XSS 面，且需要额外清洗策略。
- **远程 PDF 也注入 iframe**：会绕过工作区校验与 DOMPurify，收益不足。
