# 环境依赖固定六项，CEF 支持四种来源

M1 的环境依赖集合固定为 `node`、`git`、`bash`、`cef`、`dsh`、`opencode`。CEF 与 Node.js、Git 同构，来源模式支持 `auto`、`system`、`host`、`custom`：`system` 探测环境变量（`ADLO_CEF_PATH` / `CEF_PATH`）与各平台常见 CEF 分发目录，校验可执行文件、必需文件与版本基线（当前 158.1.0），找不到即显示未安装且不静默回退；`host` 使用新数据根下的托管目录；`custom` 校验用户选择的 CEF 目录后生效；不把系统 Chrome、Chromium 或 Edge 当作 CEF 引擎来源。

## Considered Options

- 沿用旧版只支持 `host`：无法与 Node.js、Git 的来源能力对等。
- 把系统浏览器当作 CEF 回退来源：引擎语义错误，并掩盖依赖缺失。

## Consequences

- 需要新增 CEF 探测、校验、配置代码与 fixture 测试。
- CEF 行与其他依赖共享来源选择 UI 与状态模型；不静默回退会增加可见错误状态。
