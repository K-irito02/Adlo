## 范围

- scope：rune-app
- phase：r1
- rev：6
- 审查文件：`adlo/rune-app/**`；本轮仅 `adlo/rune-app/src/i18n.rs` 相对 rev5 有变化，定向复核 rev5 F1 的测试样例与删除性保护，并核对 `settings_ui.rs:276` 的真实格式化输入与 `tr_live`/`translate_exact`/`match_template`/`render_template` 匹配链路。
- 只读审查：未修改源码/配置、未运行测试套件/门禁。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- rev5 F1 已关闭：`i18n.rs:898` 的样例已改为真实中文输入 `"环境任务 install · download · 失败：boom"`，与 `settings_ui.rs:276` 的 `format!("环境任务 {} · {} · 失败：{error}", task.kind, task.phase)` 输出形状一致；`i18n.rs:975-978` 另加 `tr_live("环境任务 install · download · 失败：boom") == "Environment task install · download · failed: boom"`。`tr_live` 经 `translate_exact(text, true)` 按 `UI_TEMPLATES` 顺序匹配，专用模板 `i18n.rs:543` 先命中；删掉该模板后落到 `i18n.rs:544` 通用模板 `环境任务 {} · {} · {}`，第三个 capture 为 `失败：boom` 且 `render_template` 原样保留 captures，输出含 CJK 且不等于期望英文，`has_cjk` 断言与新增 `assert_eq!` 均会变红，保护成立；`set_current_lang(Lang::EnUs)` 在测试开头已设置（`i18n.rs:851`）。
- 本轮 `i18n.rs` 的改动仅为测试样例与上述断言，未见回归或契约错误。

## 新增发现

- 无。

## 记录不修

- 无新增记录项；未运行测试套件/门禁，结论由源码与删除性推演核对。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0
