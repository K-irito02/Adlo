# 全部标识改 adlo/ADLO_ 前缀；全新数据根且无旧数据导入

新体系所有标识统一使用完整前缀 `adlo` / `ADLO_`：crate（`adlo-protocol`、`adlo-domain`、`adlo-adapters`、`adlo-server`、`adlo-rune`）、桌面可执行文件 `adlo`、服务端可执行文件 `adlo-server`、环境变量 `ADLO_*`、CLI、协议字段与配置键；旧 `adl` 命名只留在备份与旧桌面 Oracle。应用使用全新数据根与 schema（系统应用数据目录下的 `Adlo/`），不读取旧数据，也不提供旧数据导入器或兼容层。

## Considered Options

- 保留 `ADL_*` 兼容：会长期保留旧命名。
- 沿用旧数据根并写迁移：增加旧格式依赖。
- 提供旧数据导入器：M0/M1 范围外且引入兼容负担。

## Consequences

- 旧数据不自动继承，旧工具与脚本不能直接复用。
- 新命名统一，便于 Agent 与文档检索。
