# Runbooks（运行手册真源）

本目录存放环境基础依赖的 7 份排障手册，随打包资源发布并由 Rune 壳内联进诊断报告：

| 依赖 | 文件 |
| --- | --- |
| `node` | [`env-node.md`](./env-node.md) |
| `git` / `bash` | [`env-git-bash.md`](./env-git-bash.md) |
| `cef` | [`env-cef.md`](./env-cef.md) |
| `webview2` | [`env-webview2.md`](./env-webview2.md) |
| `adlserver` | [`env-adlserver.md`](./env-adlserver.md) |
| `net` | [`env-net-download.md`](./env-net-download.md) |
| `model`（凭据引导） | [`env-model-credential.md`](./env-model-credential.md) |

每份 runbook 固定五段：`症状` / `检测命令` / `安装步骤` / `装后回填` / `回滚`，
YAML frontmatter 声明 `dep` / `baseline` / `detect`。索引与载荷说明见 [docs/runbooks/README.md](../../../docs/runbooks/README.md)。
