## 范围

- scope：rune-app
- phase：r2
- rev：4
- 审查文件：只核对本轮增量（与 rev3 对比仅 `adlo/rune-app/i18n/catalog.json` 与 `adlo/rune-app/src/i18n_catalog.rs` 的 `environmentDepCefHint` 及其镜像变化）；其余 40 个 rune-app 文件与 rev3 相同，沿用 rev3 零问题结论。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（rev3 结论为零问题）。

## 新增发现

- 无。

### 增量核对依据

- `catalog.json` 的 `environmentDepCefHint`（zh-CN / en-US）与 `i18n_catalog.rs:928` 逐字一致；`node scripts/gen-rune-i18n.mjs --check` 返回 `[gen-rune-i18n] OK`，生成文件未漂移。
- 文案与 Rune 实际行为核对：`settings_ui.rs:322` 中 CEF 的 `sourceModes` 只有 `host`、无安装按钮、安装行显示刷新与卸载按钮；自定义路径行只保存 node/git/bash（无 CEF）；首启向导（`model.rs:133-135`、`lib.rs:1052-1061`）在 CEF 未就绪时提供安装按钮并调用 `Op::Install { dep: "cef" }`。新文案“这里不能切换来源或指定路径或安装；缺失或版本过低时请重新运行首次运行准备，已安装版本可在设置行卸载”与实现一致，修正了 rev3 中“缺失或版本过低时可安装”的失效描述，未引入新回归。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。

<!-- 返回前运行：pnpm --dir adlo run review:report -- check <本文件>（退出码 0 才算完成） -->
