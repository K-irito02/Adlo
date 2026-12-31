# 壳 UI 状态由服务端持久化并按 revision 排序

R0 起，Rune 壳需要把标题栏/右面板几何、左右栏折叠与宽度、活动工具、工具栏折叠、中心标签顺序/活动项等状态跨重启保存。状态由 `adlo-server` 拥有：`GET/PUT /api/v1/ui-state` 读写 `<data-root>/ui-state.json`；协议 DTO `UiState { revision, shell }` 中 `shell` 是客户端 `ShellSnapshot` 的 JSON，服务端不解释标签类型或宽度细节。客户端在 bootstrap 首次加载时还原并在第一个画面之前应用；之后的壳动作通过异步 Effect PUT 新快照。每次本地修改递增 `revision`，服务端只接受更大的 revision，忽略迟到/乱序的旧写入。Preferences 的 `reset` 不触碰 UI 状态；菜单是否展开、拖拽中间值、搜索文本、toast、badge 等瞬态不持久化。

浏览器/终端标签的 `ref_id` 在还原时交给共享 PTY/CEF 运行时校验，悬空引用和重复 id 被剪枝，且始终至少保留一个 launcher；R4/R5 接入真实运行时前客户端传入“全部资源不存在”的校验器，因此不会恢复无法挂载的标签。

## Considered Options

- 客户端 localStorage / 本地文件：Rune 的桌面与 wasm 需要两套存储适配，且与“UI 不直接接触磁盘、服务端拥有状态”的既有架构冲突。
- 并入 `Preferences`：重置偏好会误清壳布局，且偏好更新的部分字段语义不适合整份布局快照。
- 独立 UI state 资源 + revision：一次 PUT 整份快照，写入简单，乱序写入由服务端 revision 保护；重置偏好不影响布局。

## Consequences

- 新增 `ui-state.json` 配置文件与协议路由；服务端需要为并发保存保持单调 revision。
- 客户端在无服务端（无头 fixture、wasm 降级）时仍使用内存状态，不产生持久化 Effect；真实桌面由 bootstrap 恢复。
- 新增标签类型或资源引用规则时，只需扩展 `ShellSnapshot` 与共享运行时的资源校验，不改变服务端持久化实现。
