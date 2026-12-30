# WDIO Tauri E2E 配置（历史存档）

> **已停用**：Tauri 2.x、`adlo/src-tauri`、`adlo/frontend`、`adlo/e2e/` 与 `@wdio/tauri-service` 已随全面 Rune 迁移删除。当前桌面 E2E 入口是 `pnpm --dir adlo run e2e:rune`（见 [../SKILL.md](../SKILL.md)）。

旧套件通过 `src-tauri/Cargo.toml` 的 `e2e` feature、独立 `e2e/tauri.e2e.conf.json` 与 `frontend/.env.e2e` guest 插件启动真实 Tauri 窗口，并使用 `e2e/run-e2e.mjs` 清理 `adl-server.exe` 孤儿。上述文件与命令均已不存在，仅保留本说明避免历史链接误用当前命令。
