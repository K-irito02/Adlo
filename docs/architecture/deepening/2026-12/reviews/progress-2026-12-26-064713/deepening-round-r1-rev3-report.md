## 范围

- scope：deepening-round
- phase：r1
- rev：3
- 上一轮审查点：`c786a9205`；本轮 delta：`c786a9205...HEAD`（修复提交 `53836246a`，5 个文件）；快照清单 `.review-diffs/manifest-r1-rev3.md`。
- 候选映射：C1/B-22 `bec6e922e`+`b4c516e42`；C2/B-23 `aea219d4c`；C3/B-39 `fb6af95d2`；R1 rev1 修复 `c786a9205`；R1 rev2 修复 `53836246a`；前置工具 `16e90e483` 非候选。
- 两轴来源：`standards-r1-rev3-findings.md` 与 `spec-r1-rev3-findings.md` 独立复审；本报告由主代理合并。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- Standards rev2 F1（low，批量隔离把缺失/陈旧 id 映射为 `Broken`/`SCRIPT_UNREADABLE` 与文档契约不符）：已关闭。`SkipReason` 新增 `Unavailable`（线上 `PLUGIN_UNAVAILABLE`），`handlers/plugin.rs` 对批量隔离的 `AppError::NotFound` 映射 `Unavailable`、其它错误仍 `Broken`；`content.rs` enum 文档/匹配、`plugin_content.rs` 与 `frontend/src/shared/ipc/plugin.ts` reason 列表注释同步；`tests/plugin.rs` 断言更新为 `PLUGIN_UNAVAILABLE`（修复前红灯）。`plugin.ts` 另移除两个无外部消费者的既有无用 export（`PluginStatus`/`CapabilityPurposeKey`，仅文件内部使用，pre-commit dead-code 门禁要求）。
- Spec rev3 确认：单 id 404 映射、响应形状/4MB 预算、激活闸与去重逻辑未改变；`PluginStatus`/`CapabilityPurposeKey` 导出移除无契约影响。两轴均无新增 finding。

## 新增发现

- 无。

## 记录不修

- P5：`docs/plugin-spec/SPEC.md`、`docs/operations/ui-manual/.../plugins.md` 的原因列表尚未加入 `PLUGIN_UNAVAILABLE`，留 P5 文档同步。
- 沿用前轮 optional：导航/WebView 消失文案泛化、skipped id 的 `config_of` 额外 warn、`webview2_favicon.rs` 锁措辞、`browser_event_state.rs` 重复空标题守卫、`release.mjs` 不可达预发布守卫、`handlers/plugin.rs` `ids` 未去重/限长、`search_in_files` 目录路径 warn、`GitignorePathResolver` 祖先被忽略时多读一份 `.gitignore`、人工 GUI 验证待办、P5 文档/治理同步。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
