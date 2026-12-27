# 剪贴板历史

系统“剪贴板”左面板、捕获服务和放大查看器属于桌面域；终端 OSC 52/Kitty 桥在 [终端](terminal.md#生命周期与交互)单独规定。实现的组件入口见 [Rust 源码](../../analysis/adlo/rust-references.md#系统与基础设施) 和 [Renderer 源码](../../analysis/adlo/frontend.md#功能簇)。

## 捕获、去重和保留

- `adl-clipboard` 监听 Windows 剪贴板格式变化，按 `image > html > rtf > text` 优先取内容；图片、缩略图与富文本 sidecar 存 `clipboard/`，正文索引在 `data.db`。sidecar 与行一起回收。
- 相同 kind 且内容摘要一致、3 秒内的重复复制更新旧行并保留旧 id；条目同时按创建时间裁剪。`MAX_HISTORY_ITEMS = 500` 供清理、列表上限和 GUI 共用；裁剪失败告警，不回滚新条目。
- 常驻服务端线程持有监听句柄；被虚假唤醒时不能意外释放。捕获后经 `/ws/workspace` 的 `clipboard-changed` 通知，前端 10 秒轮询兜底并在页面隐藏时暂停。
- `/clipboard/*` 处理搜索、清理、更新、写回和图片/富文本资源。用户可见操作是产品约定；不把历史记录当作秘密存储。

## 查看器与可编辑草稿

- 首屏 30 条，滚近底部续页；保留手动“加载更多”处理键盘/无滚动情况。文本、富文本、图片走相应查看器，正文与资源不出查看器边界。标题用原生 tooltip，供读屏的名称单独提供。
- 文本/富文本编辑与预览互斥；换行和预览偏好由持久化中心注册。Markdown 共用右面板预览样式与容器 token，不复制另一套渲染器；不换行不能误用 `<pre>` 改变段落间距。
- 图片采用固定视区，100% 是实际像素；以视区为准等比缩小，fit 上限为 100%，极小超图可放宽下限。滚轮以指针锚定缩放、拖拽平移并夹边界、双击回适应窗口；数学模型复用 `zoomPanMath.ts`，参见 [ADR 0050](../../adr/0050-clipboard-viewer-actual-pixel-baseline.md)。中心媒体预览的 fit 基准不放这里，见 [ADR 0041](../../adr/0041-image-zoom-baseline-is-fit-to-window.md)。
- 前后导航只在当前筛选结果中移动并禁端，离开前静默保草稿。保存失败或空白草稿不阻断导航，草稿留在弹层；无效版本不写回。`Escape` 和关闭按钮才关闭弹层，点击遮罩不会关闭。
- 组件职责见 [剪贴板面板源码](../../analysis/adlo/frontend.md#功能簇)，视觉行为由 [设计系统](../../design-system/README.md) 持有。集成改动至少运行 `cargo test -p adl-clipboard --lib` 与剪贴板特性/缩放相关的前端定向测试；具体定位以 [测试入口](../../analysis/adlo/operations.md#验证入口) 为准。
