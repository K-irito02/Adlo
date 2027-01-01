# 19 — R5 浏览器与中心浏览器

- [x] R5a 真实 CEF OSR 垂直切片：恢复适配 `browser-engine`（cef feature 可选、默认快编）、监督器/本地 socket、`/api/v1/browser/*` + 二进制帧、Rune `Pixels` 中心/右侧浏览器、地址/导航/关闭/尺寸、缺 CEF 真实错误、本地 HTTP live 证据
- [x] R5b 新标签页：快捷入口/本地端口/背景媒体
- [x] R5c 导航与元数据：搜索/地址规范化、导航历史、缩放/静音/清理、init_script/SPA/新窗口、favicon/标题/元数据、页面输入与 IME/剪贴板
- [x] R5d 导航器/书签/历史：树/列表/搜索、拖拽、书签文件夹与导入导出、历史保留/去重
- [x] R5e 下载：面板/进度/暂停恢复/重下/打开定位/设置与路径迁移/续传
- [x] R5f 浏览器设置与生命周期（偏好/默认浏览器已落；挂起/Agent 运行期 hook 与浏览器新场景/CDP 基线仍为残差）：默认浏览器、共享 profile、挂起白名单、外部打开、媒体/插件/Agent 规则、覆盖层与持久化
- [ ] 旧版浏览器 CDP 基线、headless 场景/golden、适配器/契约/Rune 测试与 ledger F-15 收口

规格见 `../r5-browser-spec.md`。
