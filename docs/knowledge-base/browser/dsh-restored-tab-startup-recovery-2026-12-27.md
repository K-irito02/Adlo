# DSH 恢复标签在重启后停在 401：启动期刷新认证入口（2026-12-27）

> 状态：**已修复并实测**（用户确认测试无问题）。决策见 [ADR 0035](../../../adr/0035-dsh-port-conflict-confirm-and-recovery-toast.md) 与 [builtin-browser.md](../../../architecture/features/builtin-browser.md#2026-12-27-增量dsh-恢复标签启动刷新)。

## 症状

Adlo 重启后，持久化恢复的 DeepSeek Harness（DSH）浏览器标签仍停在 `http://127.0.0.1:3080/`，页面显示 401 `unauthorized`。清掉站点 Cookie 或 DSH 尚未完整就绪时重启可稳定复现。

## 根因

- `pre_start` 在后台拉起 DSH，但带 `?token=` 的真实认证入口 URL 只留在后端，`/dsh/open` 也只在用户主动打开/提交地址时才被前端调用；
- 前端水合后，WebView 生命周期只等 loopback 端口可达就以持久化裸根 URL 创建 WebView；端口可达可能早于 DSH 完整就绪（实测早约 0.76 s），裸根首帧在无有效 Cookie 时命中 401 并停在认证失败页；
- 旧 token 的持久化标签同样存在认证入口过期问题；而进入 SPA 子路径的标签已有可用路由，不应被拽回根路由。

## 修复

- store action `recoverDshTabsOnStartup`：仅在存在命中 DSH 端口分发表的标签时调用后端 `/dsh/open(false)`（不 force 杀进程）；存在待生效版本来源时先兑现；把裸根或旧 token 的 DSH 标签更新并导航到新认证入口，同时更新 `dshLastUrl` 为去 query 的根地址；端口占用、无来源、错误响应或空 URL 静默跳过，不弹确认框、不记错误卡片；SPA 子路径标签保留；并发调用复用同一 promise。
- `dshStartupRecovery` 共享入口：缓存启动恢复 promise，供 App 启动自检与 WebView 生命周期共用；异常降级返回 `false` 并记录 warn，不阻断恢复。
- `useWebViewLifecycle`：重启恢复（非当次新建）的 DSH 标签在创建 WebView 前等待启动恢复；恢复更新 store URL 后由新 effect 用认证入口创建 WebView，若恢复被静默跳过或失败导致 URL 未变，则按原 URL 继续原流程。
- `App` 启动自检：在版本来源兑现后并行触发启动恢复，不阻塞环境准备与首启向导；完成后记录不含 token/URL 的 debug 日志。

## 边界与教训

- **启动期不弹确认框**：端口被用户外部 DSH 占用时静默跳过，沿用 ADR 0035「`pre_start` / 启动期不弹确认框」；用户主动打开时才走确认流程。
- **恢复后 URL 竞态**：恢复动作同步更新 store 后 effect 还未重跑时，旧 effect 必须检查 `latestUrl !== tabUrl` 再决定是否创建 WebView，否则会抢先用旧裸根 URL 建 WebView；回归用例用不订阅 store 的静态 prop + 手动 `rerender` 模拟这一竞态。
- **测试不能只测假字段**：生命周期/`dshActions`/启动恢复三个接缝分别锁定门控、静默跳过与 promise 复用；DSH 实际页面加载由桌面 dev 实例 CDP 取证（修复前 title `127.0.0.1:3080`，修复后 `DeepSeek Harness`，日志 `[dsh] startup recovery: completed {"refreshed":1}`）。

## 2026-12-28 补充：DSH 标签识别排除同端口 API/插件页

- **症状**：浏览器里已打开同源 `http://127.0.0.1:3080/api/relay/panel` 插件面板标签时，点击「打开 DeepSeek Harness」会把该插件标签移入中心/聚焦或改写为 DSH 入口，无法正常打开 DSH 主界面；卸载 DSH 还可能误关插件标签。
- **根因**：DSH 识别只按 loopback 端口 3080 / origin 判定，不看路径归属。`routeLocalUrl` 把 `/api/...` 重写成 DSH 入口；`sameServiceOrigin` 让 `openDsh`、重启重建、启动恢复与 `closeDshTabsByUrl` 把插件 API 标签当成 DSH 标签。
- **修复**：区分 DSH 应用页与非应用路径：`/api` 与 `/api/...` 不属于 DSH 应用页，`routeLocalUrl` 对它们返回 null（调用方裸开原 URL）；`sameServiceOrigin` 要求同 origin 且双方都是 DSH 应用页 URL。DSH 根与 SPA 子路径（如 `/chat/123`）仍按原逻辑复用/保留，插件 API 标签不再被复用、移动、关闭或重写。
- **教训**：同端口/同 origin 只是服务归属的必要条件，不是页面语义身份；标签复用与清理前要用路径语义区分应用页与接口/插件页，避免把插件面板当 harness 入口。

## 相关

- 架构：[builtin-browser.md](../../../architecture/current/builtin-browser.md)
- 决策：[ADR 0035](../../../adr/0035-dsh-port-conflict-confirm-and-recovery-toast.md)
- 进度记录：[progress-2026-12-27-220848.md](../../../root-cause-to-close/2026-12/progress-2026-12-27-220848.md)、[progress-2026-12-28-072333.md](../../../root-cause-to-close/2026-12/progress-2026-12-28-072333.md)
