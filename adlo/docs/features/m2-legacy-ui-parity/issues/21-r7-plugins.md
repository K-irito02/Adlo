# 21 — R7 插件面板

- [x] R7a 插件内核与管理面板：移植旧 `plugin` crate（manifest/id/capability/资产安全/注册表/存储/内容脚本判定，重命名 adlo-plugin 或 adapter）、`/api/v1/plugin/*` 与 `/api/v1/plugin-asset`；Rune 插件列表/详情/启用停止禁用/授权/清数据/卸载/导入文件夹/图标/错误空态（无 Web 宿主时 sandbox 如实不可用）
- [x] R7b 分类/树/搜索/拖拽/恢复内置：默认与自定义嵌套分类、持久化排序/展开、搜索状态筛选、指针拖拽前后中/嵌套、分类菜单/确认、内置墓碑与恢复
- [x] R7c 沙箱面板与插件总线/内容脚本/内置翻译：同源 panel-host + CEF/OSR 沙箱 iframe + postMessage 总线（storage/grants/resize）、`/plugin/content-scripts` 与注入路由、浏览器 CDP 执行、插件就绪态打开真实面板；翻译运行时与模型下载按约定不在本轮实现并登记残差
- [ ] 旧版插件 CDP 基线、端口测试/契约测试/场景 golden/live 导入生命周期证据、ledger F-17 收口

不伪造 translate 运行时；Web 依赖能力在 R5 前显示真实不可用原因并登记。

- Round 28（2026-01-02）：插件面板宿主/总线与内容脚本注入已落地，新增 plugins-navigator 场景/golden 与服务端插件契约测试（plugin 6 项）。残差：真实第三方插件面板 live 样本与旧版插件 CDP 基线未采集；translate/fxtranslate/模型下载/AVX2 运行时不在本轮实现范围。
