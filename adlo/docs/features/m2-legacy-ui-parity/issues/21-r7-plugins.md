# 21 — R7 插件面板

- [x] R7a 插件内核与管理面板：移植旧 `plugin` crate（manifest/id/capability/资产安全/注册表/存储/内容脚本判定，重命名 adlo-plugin 或 adapter）、`/api/v1/plugin/*` 与 `/api/v1/plugin-asset`；Rune 插件列表/详情/启用停止禁用/授权/清数据/卸载/导入文件夹/图标/错误空态（无 Web 宿主时 sandbox 如实不可用）
- [x] R7b 分类/树/搜索/拖拽/恢复内置：默认与自定义嵌套分类、持久化排序/展开、搜索状态筛选、指针拖拽前后中/嵌套、分类菜单/确认、内置墓碑与恢复
- [x] R7c 沙箱面板与插件总线/内容脚本：同源 panel-host + CEF/OSR 沙箱 iframe + postMessage 总线（storage/grants/resize）、`/plugin/content-scripts` 与注入路由、浏览器 CDP 执行、插件就绪态打开真实面板；Round 29 确定性样例插件 live 覆盖导入/启用/授权/panel-host/资产/storage 往返/内容脚本匹配与不匹配/无活动标签注入真实跳过
- [ ] R7c 内置翻译运行时与证据边界：`translate`/`fxtranslate`/模型下载/AVX2 按 P2 约定不在本轮实现范围；活动标签真实 CEF 页面内容脚本注入 live 未补（现有路由/契约与无活动标签真实跳过证据，不伪造）
- [ ] 旧版插件 CDP 基线（可选未采集）；ledger F-17 登记为部分（翻译 P2 等残差）

不伪造 translate 运行时；Web 依赖能力在 R5 前显示真实不可用原因并登记。

- Round 28（2026-01-02）：插件面板宿主/总线与内容脚本注入已落地，新增 plugins-navigator 场景/golden 与服务端插件契约测试（plugin 6 项）。残差：真实第三方插件面板 live 样本与旧版插件 CDP 基线未采集；translate/fxtranslate/模型下载/AVX2 运行时不在本轮实现范围。

- Round 29（2026-01-02）：新增 `scripts/plugin-real-live.mjs` → `docs/parity/evidence/r7-plugin-real-api.json`，真实 server 导入确定性样例插件并验证启用/授权、panel-host 沙箱与资产、storage set/get/clear 往返、内容脚本匹配/不匹配及无活动标签注入真实跳过（checks 全 true）。残差：活动标签真实 CEF 内容脚本注入 live 未补；translate/fxtranslate/模型下载/AVX2 为 P2；旧版插件 CDP 基线可选未采集。
