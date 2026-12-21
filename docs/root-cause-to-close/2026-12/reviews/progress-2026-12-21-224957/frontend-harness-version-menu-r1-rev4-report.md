## 范围

- scope：frontend-harness-version-menu
- phase：r1
- rev：4

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 [medium/Standards] `keeps installed versions outside the top 25 window manageable` 未断言窗口外目录条目的原发布时间且未覆盖预览通道：已关闭。rev4 将用例参数化为 OpenCode CLI / DSH × stable / prerelease：stable 断言窗口外已安装 `2.4.0` 显示 `2026-01-01 00:00` 且被截版本 `2.3.0` 缺席；prerelease 断言 `3.0.0-rc.5` 显示 `2026-02-03 04:05` 且被截版本 `3.0.0-rc.4` 缺席；并断言窗口外已安装版本的卸载入口存在。删除性推演：把 `byVersion.get(version) ?? { version, publishedAt: null }` 改成无条件 `{ version, publishedAt: null }`，两个场景的 `toContain(expectedTime)` 均变红；把 `const visible = infos.slice(0, CHANNEL_MENU_LIMIT)` 回退为 `const visible = infos`，两条新用例的 `toHaveLength(25)` / `toHaveLength(26)` 均变红。

## 新增发现

- 无。核对 `useHarnessVersionData.ts`：`withInstalledInfos` 先截取前 25，再用全量 `infos` 的 `byVersion` 取回目录内被截条目的原 `publishedAt`，目录外条目补 `publishedAt: null`；后端目录各桶已按 semver 降序（`adlo/crates/harness-version/src/lib.rs:256-262,374-376`），截取顺序即「较新的前 25 个」。`Map`/`Set` 按键查找不受原型链污染。注释与最终实现逐句一致，未发现回归或遗漏。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
