# 10: R2c2c1 图片预览与工作区媒体端点

**What to build:** 为 Files 面板接入图片文件预览：服务端提供工作区受限媒体读取端点，Rune 将图片字节解码为 `Pixels` 并在编辑区按视口适配显示；图片文件不进入文本编辑器通道，历史与外部修改保护机制保持生效。

**Blocked by:** 09: R2c2b2 外部文件监听与外部修改提示

**Status:** done

- [x] 协议 `WorkspaceMediaQuery`；服务端 `GET /api/v1/workspace/media?relativePath=` 返回文件字节与扩展名 MIME，路径 canonical containment、25MB 上限
- [x] 适配器 `read_media_file` + MIME 映射（png/jpg/gif/webp/bmp/svg/pdf/audio/video/json/html 等粗粒度提示）
- [x] Rune transport `get_bytes_query` + `Effect::WorkspaceMedia`/`WorkspaceMediaLoaded`/`WorkspaceMediaFailed`
- [x] 图片扩展名选择时走媒体通道（不读文本），解码 `Pixels`，历史栈记录图片路径，`preview_mode=true` 且禁止切回无编辑器状态
- [x] 图片预览填满编辑区按 `SurfaceFit::Fit` 适配；解码失败/加载/错误有明确状态
- [x] 服务端契约 `workspace_media_returns_bytes_mime_and_rejects_traversal`；Rune 测试强制媒体效果、解码、历史与渲染；真实服务打开真实 PNG 显示图片预览
- [x] golden 新增 `files-image-preview-light.png`（总数 37），Rune 48 项测试通过

## 验证与证据

- 真实服务端到端（临时数据根/工作区）：`r2c2c-live-image-tree.json/.png`，`files-preview-image` 可用，`files-preview-image-canvas` 为真实像素。
- 图片缩放/平移、SVG 栅格化与更复杂 MIME/格式支持留给 11。

## 移交 11（不在本票声称完成）

- HTML 渲染、PDF、Office、音视频与更完整 Markdown；
- 文件右键菜单/复制路径/行号/换行设置；
- 搜索取消/排除过滤/加载更多；多工作区入口与跨工作区操作。
