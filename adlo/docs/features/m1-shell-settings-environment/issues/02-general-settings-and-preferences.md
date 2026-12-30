# 02: 设置导航、General 与偏好持久化垂直切片

**What to build:** 交付设置面板的 12 组导航框架与真实可用的 General 页：主题三态、语言两态与重置偏好立即生效，并通过 `adlo-server` 的偏好接口持久化、重启恢复与推送变更事件；其余 10 组显示本地化占位页，不伪造功能。

**Blocked by:** 01: 壳区域框架态垂直切片

**Status:** ready-for-agent

- [ ] 设置面板提供 12 组导航（general、workspace、storage、shortcuts、terminal、browser、openMethod、dsh、opencode、network、environment、about），可点击切换，显示名随 `zh-CN` / `en-US` 本地化
- [ ] General 页主题 System / Light / Dark 切换立即生效并持久化，重启恢复
- [ ] General 页语言 `zh-CN` / `en-US` 切换立即生效并持久化，设置导航、环境页与向导文本随之本地化
- [ ] 重置偏好按钮恢复默认主题 System、语言与环境来源 `auto` 等默认值，并给出操作反馈
- [ ] 其余 10 组显示占位页（组标题与后续切片实现占位/空态），不伪造功能
- [ ] `GET /api/v1/preferences` 与 `PATCH /api/v1/preferences`（含 themeMode、language 等，返回更新后偏好）及 `preferences.changed` WebSocket 事件落地；非法值与未找到返回结构化错误
- [ ] 真实 `adlo-server` 临时数据根契约测试覆盖读写、重启恢复、非法值错误与重置默认
- [ ] 页面加载与错误状态可见且可重试；`--scene settings-general` 的 key 断言、交互脚本与亮暗截图通过
