---
dep: cef
baseline: 158.0.7.77
detect: Get-ChildItem "$env:APPDATA\com.adlo.app\env-hosted\cef\installed" ; Get-Content "$env:APPDATA\com.adlo.app\env-hosted\cef\selected.txt"
---

# CEF 浏览器引擎（env-cef）

## 症状

- 「环境」设置组的 CEF 行显示「需安装」或 `effective = none`，桌面浏览器不可用。
- 首次运行准备在 CEF 项失败（下载失败、校验失败、磁盘空间不足、发布索引不可达）。
- 引擎目录不完整（缺少 `adlo-browser-engine.exe`、`libcef.dll` 或 `chrome_elf.dll`）。

## 检测命令

```powershell
Get-ChildItem "$env:APPDATA\com.adlo.app\env-hosted\cef\installed" -ErrorAction SilentlyContinue
Get-Content "$env:APPDATA\com.adlo.app\env-hosted\cef\selected.txt" -ErrorAction SilentlyContinue
```

版本应为基线 `158.0.7.77`（CEF `158.0.7`，引擎协议修订 77）。宿主托管目录位于应用数据根下的 `env-hosted/cef/installed/<版本>/Adlo Browser Engine/`。

## 安装步骤

CEF 是基础依赖，由首次运行准备自动安装（环境组未就绪时可通过「继续准备」重新打开向导），设置行不提供安装按钮：

1. 通过环境组未就绪时的「继续准备」横幅重新打开首次运行准备向导。
2. 确认网络可达（下载源与代理在「网络」组配置），并保证磁盘至少有 500 MB 可用空间。
3. 安装过程会读取 Adlo 引擎发布索引，校验归档大小、SHA-256 与 trust 规则（local / index / sha256:），失败时不会覆盖旧版本。

## 装后回填

- 安装成功后设置组会自动刷新；也可以在 CEF 行点刷新图标（只重检 CEF，不联动其它依赖）。
- 若仍显示未就绪，复制诊断信息发给智能体排查发布索引配置与信任规则。

## 回滚

- 设置行提供卸载；如需重装，请通过首次运行准备重新安装（失败不会破坏旧版本）。
- 引擎版本由 `env-baseline.json` 的 `cef` 段钉死，回滚应用版本或重新安装对应基线即可。
