# 双端抽检探针（历史）

> **已停用**：旧方案用 `dev:preview`（Vite 浏览器预览）+ `dev:tauri`（Tauri CDP）对照同一份 `--eval-json-file` 脚本。Tauri/React/Vite 与 `dev:*` 命令已随全面 Rune 迁移删除，`ui-probe.mjs` 不再能附着 Rune 原生窗口。

当前发布态抽检方式：

1. **Rune 无头场景**：`pnpm --dir adlo run e2e:rune` 跑 7 个场景，或 `cargo run -p adlo-rune -- --scene <scene> --tree <json>` 核对渲染树与关键文案。
2. **真实桌面窗口**：由用户按编号步骤操作并回复结果（自动化不替代真实视觉/交互验收）；启动用 `pnpm --dir adlo run dev`。
3. **Web 端**：`pnpm --dir adlo run dev:web` 启动隔离 `adl-server` + 浏览器预览（需 `wasm32-unknown-unknown` 目标与匹配 `Cargo.lock` 的 `wasm-bindgen-cli`；`dev:both` 可同时开桌面与预览），用真实页面/端点验证降级路径；`cargo check -p adlo-rune --target wasm32-unknown-unknown` 仅作编译检查；不支持的能力应显示明确提示而非假成功。
4. **CEF 页面**：`adl-browser-engine --cef-smoke <url>`（需 `--features cef` 构建）+ 真实桌面窗口复现；浏览器数据在 `<data_root>/browser/rune-profile*`。

把命令、场景/步骤与结论记录到进度文件或发版记录。
