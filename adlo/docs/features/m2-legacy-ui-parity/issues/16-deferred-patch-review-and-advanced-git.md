# 16: 延后项 — R3 补丁审阅、多工作区变更树与 Git 可视化

**What to build:** 在真实 PatchSet 生产者（R6 Harness/change engine）与多工作区状态设计就绪后，补齐 hunk 级补丁审阅和高级 Git 交互：接受/拒绝/折叠、审阅过滤与统计、应用/回滚、自动折叠；多工作区变更树、Git 可视化、分支/worktree、推送/拉取。

**Blocked by:** R6 Harness（真实 PatchSet 来源）与 R8 平台收口（高级 Git/多工作区集成）；非当前 R3 可本地验证范围

**Status:** blocked

- [ ] Patch review：hunk 接受/拒绝/折叠、审阅过滤、统计、应用/回滚与 repair patch
- [ ] 变更面板自动折叠（依赖真实 patch hunk 数据）
- [ ] 多工作区变更树与跨工作区变更状态
- [ ] Git 可视化、分支/worktree 管理、推送/拉取与网络同步

## 说明

- R3c（15）已交付真实 Git 状态/导航、差异预览、暂存/取消暂存、放弃确认、提交表单与结果回写；本票不伪造 PatchSet、分支或网络结果。
- 当前 Changes 中“自动折叠”、分支切换、推送/拉取与 Git 可视化入口保持禁用并明确标注；账本 F-13/F-18 保留残差。
