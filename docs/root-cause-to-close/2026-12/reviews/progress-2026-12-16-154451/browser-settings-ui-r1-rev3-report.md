## 范围

- scope：browser-settings-ui
- phase：r1
- rev：3

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- rev2 F1（删除 `registered` 字段后，部分生效文案仍称「已注册 / Registered」）：已关闭。`zh-CN/browser.ts:269` 已改为「部分类型已指向 Adlo，其余仍指向其他应用」，`en-US/browser.ts:281` 已改为「Some types point to Adlo; others still point to another app」；两条文案只陈述 `partial = httpDefault || httpsDefault || htmlDefault` 可证明的事实，不再声称已注册；两 locale 的 key 集合未变，未改动其他文案。
- rev1 F1-F5 保持已关闭；本轮 scope 内 diff 仅涉及上述两个 i18n 文件（纯文案 L1 变更），未触碰逻辑、样式或其它键名。

## 新增发现

- 无。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0/0/0/0。
