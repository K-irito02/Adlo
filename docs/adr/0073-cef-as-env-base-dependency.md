# CEF 作为环境基础依赖：首启运行准备安装，设置中只读展示

CEF 浏览器引擎是应用运行的基础依赖，而不是首次打开浏览器时才按需下载的组件。首启运行准备固定顺序 `node → git → bash → cef → dsh → opencode`，CEF 与 Node/Git 同语义始终安装宿主托管（首次 + 3 次重试，失败跳过不阻塞，环境组续接横幅可重试）；右侧设置「环境 → 基础依赖」的 CEF 行为只读状态行：展示状态/版本/路径，保留刷新（`/env/recheck`）、复制诊断与 runbook，不提供来源下拉、自定义路径、安装/卸载/重装；缺失时的安装入口只在首启向导与续接横幅。

**Considered Options**: 按需下载（OpenCode 现状：首次打开浏览器才下载）——用户明确否决，首启未准备会导致首开浏览器才付出 130–190 MB 下载与失败风险；与 Node/Git 一样支持 `auto/system/host/custom` 四来源与完整管理操作——现实没有通用“系统 CEF”可探测，自定义路径/卸载对宿主托管引擎无必要；失败阻塞首启——与现有 Node/Git 失败不阻塞产品语义冲突。

**Consequences**: 环境描述符 manifest（`env-deps.json`）新增 `cef` 条目，`EnvStatus.cef`、`EnvSourcesConfig.cef`、`/env/recheck` 可重检集合与首启向导都必须同步扩展；设置行形态与其它依赖行不同（只读），由 descriptor 能力与组件条件渲染表达；即使浏览器暂不需要/开关关闭也会准备 CEF；只读行保留诊断与刷新，保证首启失败后仍可排查与续接。
