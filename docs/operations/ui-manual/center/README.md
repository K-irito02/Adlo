# 中心

> 中心为多标签宿主（`CenterPane`，`adl-center adl-center--tab-host`），经 `CenterTabStrip` 切换标签；无标签时显示统一入口页 `CenterEntryPage`（`adl-center-entry`，三入口：deepseek harness / 浏览器 / 终端）与缺 tab 提示（`adl-center__empty` + `adl-welcome__empty`）。中心终端选择器与空白新建标签页右上角提供「返回入口页」按钮（`.adl-center-return-entry`）。下文选择器均为现行实现。

## 布局结构

```
┌────────────────────────────────────────────────────────────┐
│ CenterTabStrip（标题栏标签条：切换/真关闭/移回面板/拖拽排序）  │
├────────────────────────────────────────────────────────────┤
│ CenterPane（adl-center--tab-host）                           │
│  ├─ 有标签：dsh / 浏览器 / 终端视图（location='center'）      │
│  └─ 无标签：CenterEntryPage（三入口）+ adl-center__empty 提示 │
└────────────────────────────────────────────────────────────┘
```

## 元素索引

| 名称 | 文档 | 说明 |
|------|------|------|
| 中心标签条 | [../titlebar/center-tabs.md](../titlebar/center-tabs.md) | 切换/关闭/拖拽排序 |
| dsh 视图 | `features/dsh/` | deepseek harness 宿主渲染（进程托管 + 版本管理见设置 DSH 组） |
| 浏览器视图 | [../rightpanel/tools/browser.md](../rightpanel/tools/browser.md) | 双模式浏览器（面板↔中心为同一 WebView 位置移动） |
| 终端视图 | [../rightpanel/tools/terminal.md](../rightpanel/tools/terminal.md) | libghostty-vt 终端引擎 + 自建渲染器多窗格 |

## 相关文档

- [workspace-split-button.md](./workspace-split-button.md) — 工作区操作按钮（`WorkspaceSplitButton`）
- [../titlebar/center-tabs.md](../titlebar/center-tabs.md) — 标签条操作细节

## 容器选择器

| 选择器 | 说明 |
|--------|------|
| `.adl-center.adl-center--tab-host` | 中心宿主容器（`CenterPane.tsx`） |
| `.adl-center-entry` | 统一入口页（`CenterEntryPage.tsx`） |
| `.adl-launcher-entry-row` / `.adl-launcher-restart` | 入口页 DSH 行（主入口 + 行尾「重启」图标按钮；`title="重启"`，点击先弹确认框） |
| `.adl-center-return-entry` | 右上角「返回入口页」按钮（仅中心终端选择器与空白新建标签页；`title="返回入口页"`；点击就地回入口页） |
| `.adl-center__empty` + `.adl-welcome__empty` | 缺 tab 提示 |

## 注意事项

1. dsh 标签作为普通浏览器标签承载（`location='center'` + `isDsh`）；关闭 dsh 标签即彻底退出进程，不跨重启持久化
2. 面板↔中心为同一原生 WebView 的位置移动，而非两个实例
3. 面板的破坏性操作（关闭/清空/删除）跳过 `location === 'center'` 的标签
4. 「返回入口页」按钮不可放进共享着陆页 `BrowserLandingPage`（否则右侧面板新建标签页也会出现）；launcher、已导航页面、已有终端会话与右侧面板新建标签页均不显示。点击后当前中心标签就地变回入口页，不新增中心标签；空白浏览器标签同时从 store 移除并回收共享 WebView 池
5. 入口页 DSH 行尾重启按钮与设置面板 DSH 运行状态卡、3080 本地端口卡片右键「重启」共用全局确认框：确认后才重启，执行中禁用，不自动新建 DSH 标签
