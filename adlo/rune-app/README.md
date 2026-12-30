# adlo-rune

Adlo 的单一 Rune UI crate（包名 `adlo-rune`，可执行文件 `adlo`）。桌面与 wasm32 共用同一套视图、根 State 与纯更新函数。

## 模块入口

- `src/lib.rs`：`start()`、`view()`、`setup_state()`、`poll_state()`；启动时解析 `ADLO_SERVER_URL` / `ADLO_SERVER_PORT` / `ADLO_THEME` 与自定义 `--theme`。
- `src/app/`：唯一根状态（`state.rs`）、纯 Reducer/Action/Effect（`update.rs`）、Effect 执行器（`ops.rs`）、场景 fixture（`scenes.rs`）、组件画廊（`gallery.rs`）。
- `src/shell/`：标题栏、左栏、中间区、右侧面板五区与 overlay 宿主。
- `src/features/settings/`、`src/features/environment/`：设置导航/General 与六项环境依赖/任务/首启向导；每个工单的 model/state/ops/view 文件齐备。
- `src/design/`：Adlo 亮暗 token、`Kit` 主题与 `KitExt` 布局/颜色扩展；`src/kit/` 是既有组件 facade 与 token-only widgets。
- `src/transport/`：HTTP/JSON（阻塞客户端在工作线程）与 `/api/v1/events` WebSocket 重连；wasm 只编译基础壳并显式降级，不引入桌面原生依赖。
- `src/i18n/`：`zh-CN` / `en-US` 文案表；`src/platform/`：窗口尺寸常量与后续平台端口占位。

## 不做什么

不直接读写数据根或调用系统探测/进程能力（后端在 `adlo-server`）；不在 `view` 中做 I/O；不导入其它 feature 私有模块。

## 测试与场景

```powershell
cd adlo
cargo test -p adlo-rune --lib
cargo build -p adlo-rune
.\target\debug\adlo.exe --scene gallery --tree gallery.json
.\target\debug\adlo.exe --scene shell --theme light --scale 1 --snap shell.png
node scripts/golden.mjs
node scripts/scene-smoke.mjs
```

无头场景：`base`、`gallery`、`shell`、`settings-general`、`settings-environment`、`wizard`。支持 Rune 的 `--size` / `--scale` / `--tree` / `--snap` / `--script` 与 Adlo 的 `--theme light|dark|system`。未设置服务地址时场景使用确定性 fixture；设置 `ADLO_SERVER_URL` 或 `ADLO_SERVER_PORT` 时 setup 会在首帧前通过 Effect 同步加载真实服务健康、偏好、环境状态并探测事件流。
