# Code Quality / Diff Viewer

变更查看器（Diff Viewer）渲染、Gutter 悬停、折叠与主题修复的经验教训。

## 文件

| 文件 | 说明 |
|------|------|
| [diff-viewer-empty-line-hover-scroll-fix-2026-06-13.md](./diff-viewer-empty-line-hover-scroll-fix-2026-06-13.md) | 空变更行悬停背景色错误与快速滚动闪烁修复（折叠图标、CSS 选择器、滚动同步） |
| [diff-viewer-fold-gutter-fix-2026-06-07.md](./diff-viewer-fold-gutter-fix-2026-06-07.md) | 折叠 Gutter 功能完整性修复（17 项：图标渲染、点击交互、Tooltip、行号悬停高亮） |
| [diff-viewer-gutter-hover-fix.md](./diff-viewer-gutter-hover-fix.md) | Gutter 悬停/点击高亮同步汇编（overlay 方案 + A/B 侧背景色 DOM 类归属根因 + 覆盖层内容坐标/所有权隔离） |
| [diff-viewer-theme-fix-2026-06-06.md](./diff-viewer-theme-fix-2026-06-06.md) | 删除行背景色不可见与无变更行自动折叠修复（CSS 选择器覆盖、主题变量） |
| [heavy-diff-line-tint-and-paired-fold-2026-12-13.md](./heavy-diff-line-tint-and-paired-fold-2026-12-13.md) | 重型差异只染变更行号 + 未变更行成对折叠 + plain 双栏滚动同步（漏接线、下标配对陷阱） |
