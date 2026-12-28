# WSL 会话中宿主托管 CLI 经受管启动脚本生效

**Status**: accepted（2026-12-26）

## 背景

宿主机通过 Windows PATH 注入宿主托管 OpenCode CLI（ADR-0005、ADR-0010），但 WSL 发行版内是独立 Linux 环境，无法继承 Windows PATH；因此即使版本来源解析为宿主托管，WSL 终端里直接运行 `opencode` 仍可能命中原有 Linux 版本或找不到。曾尝试把初始化脚本内联为 `wsl.exe ... /bin/sh -c <script>` 参数，但 WSL 在 Windows 侧对命令行做了外层 shell 展开，含 `$` 的脚本被提前展开，实测出现 `exec "" -l` 失败。

## 决定

1. 当 OpenCode 版本来源解析为宿主托管且已安装时，后端在受管数据目录生成 WSL 启动文件：`opencode` 包装脚本（相对路径执行托管可执行文件，2.x 追加 `--standalone`，按需导出托管环境变量并登记 `WSLENV` 透传给 Windows 进程）、Bash 初始化脚本（依次读取 `/etc/profile`、用户 profile/bashrc，再把受管目录前置到会话 PATH）与启动脚本（检测默认 shell；bash 用 `--init-file` 加载上述 rc 并交互启动，其它 shell 退化为 `exec shell -l`）。
2. 非强制托管环境变量只在发行版内当前值为空或未设置时导出，保留用户已有 Linux 值；强制覆盖的 XDG 隔离变量仍优先注入；所有托管键写入 `WSLENV`，保证传给从 WSL 拉起的 Windows 可执行文件。
3. WSL Shell 解析在登记了启动脚本时把 `/bin/sh <转换后的 Linux 路径>` 作为 `wsl.exe --distribution <发行版>` 的启动参数；未登记或路径无法转换为 Linux 路径时保持原有 `--distribution` 参数，不覆盖 WSL 自身解析顺序。内置 Bash 解析到 `wsl.exe` 的路径同样走该启动参数。
4. 宿主托管生效时才生成/登记这些启动文件；托管未生效（如来源为系统安装）时不改动 WSL 发行版 PATH 与既有文件，也不修改用户 `~/.opencode`、profile 或 rc。
5. 只在受管数据目录写入启动文件，由 `wsl.exe` 读取加载，不在发行版文件系统写入配置。

## Considered Options

- **把初始化脚本内联进 `wsl.exe -- /bin/sh -c` 参数**：被 Windows 侧外层 shell 展开破坏（实测 `$shell` 提前变空导致 `Permission denied`）；改为预生成脚本文件，只传纯路径参数。
- **直接修改发行版内 `~/.bashrc` / `/etc/profile` 或全局 PATH**：污染用户环境、跨版本难回滚且可能覆盖用户配置；改为受管启动脚本只影响新会话。
- **在 WSL 里强制覆盖所有环境变量**：会丢掉用户在 Linux 中已有的配置；非强制键改为仅在未设置/空时导出，强制隔离键仍覆盖。
- **托管未生效时仍注入包装**：会产生指向不存在版本或与系统版本冲突的命令；仅在宿主托管实际生效时生成并登记。
- **WSL 中始终经互操作执行托管 Windows 可执行文件**：WSL 互操作把 Windows 控制台程序接到隐藏的旧 conhost，终端能力查询由该 conhost 应答（不支持 grapheme clustering 等能力），输出也会经它重渲染，导致全屏 TUI 宽度/emoji 错位与残影；改为发行版原生程序优先，找不到原生程序时才回退托管 Windows 可执行文件。

## 后果

- 发行版内已有可执行的原生 Linux `opencode` 时，WSL 终端里的 `opencode` 优先执行原生版本；否则才解析到 Adlo 受托管的版本（2.x 强制 `--standalone` 并维持独立数据根）。用户 Linux 已有的非强制环境变量保留。
- 宿主托管未生效或用户切换来源后，WSL 保持原有 PATH 与系统/发行版解析，不出现悬空包装。
- 用户 WSL 既有文件（`~/.opencode`、profile 等）无需改动，应用卸载/回滚不残留发行版内配置。

## 修订（2026-12-28，WSL 原生程序优先）

- `opencode` 包装脚本先按 `PATH` 与 `$HOME/.opencode/bin` 查找发行版内可执行的 ELF 原生 `opencode`（排除包装自身目录）；命中时直接 `exec`，不导出托管环境变量；找不到原生 Linux 版本时才回退上述经 WSL 互操作执行托管可执行文件的分支。
- 原因：WSL 互操作启动的 Windows 控制台程序由隐藏的旧 conhost 应答终端查询与重渲染输出，Adlo 的终端引擎能力与宽度语义无法到达 TUI；优先原生程序避免这层中间宿主。该优先级只在宿主托管生效且包装脚本被加载时适用。
- 相关 ADR：[0005 宿主托管 CLI 通过终端 PATH 注入生效](./0005-terminal-path-injection-for-hosted-cli.md)、[0010 宿主托管 OpenCode CLI 使用独立会话数据库](./0010-hosted-opencode-database-isolation.md)、[0066 WSL 发行版手动检测与注入终端 Shell 类型菜单](./0066-wsl-detection-and-injection.md)；架构见 [终端](../architecture/features/terminal.md)；进度记录见 [progress-2026-12-26-081456.md](../root-cause-to-close/2026-12/progress-2026-12-26-081456.md)。
