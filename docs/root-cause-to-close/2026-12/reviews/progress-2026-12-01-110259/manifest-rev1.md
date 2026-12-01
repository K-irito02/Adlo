# Review manifest — rev1

- base: `a06bb4a8af092d8430901ef74c81d6d06ed8adeb`
- commits: 5
- files: 32

## 快照命名

仓库相对路径中的 `/` 和 `.` 换成 `_`，后缀 `-rev1.diff`。只看本轮 rev，不要复用旧快照。

## 子代理共享简报

`.agents/skills/root-cause-to-close/references/review-brief.md`（规约、气味基线、强制检查项、报告契约）。

## 文件分组

### other (14)
- .agents/.skill-lock.json
- AGENTS.md
- SKILLS.md
- adlo/pnpm-lock.yaml
- adlo/scripts/setup-worktree.mjs
- branding/en/Kora-vector.svg
- branding/en/Kora.jpg
- branding/en/Kora.png
- branding/en/Kora.svg
- branding/trace-logos.py
- "branding/zh/\345\217\257\347\207\203-vector.svg"
- "branding/zh/\345\217\257\347\207\203.jpg"
- "branding/zh/\345\217\257\347\207\203.png"
- "branding/zh/\345\217\257\347\207\203.svg"

### frontend (10)
- adlo/frontend/package.json
- adlo/frontend/src/app/components/terminal/XtermTerminal.tsx
- adlo/frontend/src/app/components/terminal/__tests__/XtermTerminal.resizeGuard.test.tsx
- adlo/frontend/src/app/features/about/thirdPartyNoticeNames.generated.ts
- adlo/frontend/src/app/features/about/thirdPartyNotices.generated.ts
- adlo/frontend/src/app/features/terminal/__tests__/terminalPtyRuntimeSingleton.test.ts
- adlo/frontend/src/app/features/terminal/__tests__/terminalXtermPool.test.ts
- adlo/frontend/src/app/features/terminal/terminalPtyRuntime.ts
- adlo/frontend/src/app/features/terminal/terminalXtermPool.ts
- adlo/frontend/src/test-setup.ts

### docs (8)
- docs/knowledge-base/README.md
- docs/knowledge-base/interaction/terminal/README.md
- docs/knowledge-base/interaction/terminal/terminal-xterm-tui-hardening-2026-12-01.md
- docs/root-cause-to-close/2026-12/progress-2026-12-01-110259.md
- docs/root-cause-to-close/2026-12/reviews/progress-2026-12-01-110259/manifest-rev2.md
- docs/root-cause-to-close/2026-12/reviews/progress-2026-12-01-110259/terminal-hardening-r1-rev1-report.md
- docs/root-cause-to-close/2026-12/reviews/progress-2026-12-01-110259/terminal-hardening-r1-rev2-report.md
- docs/root-cause-to-close/2026-12/reviews/progress-2026-12-01-110259/terminal-hardening-r2-rev2-report.md

## 文档（未写 diff，P5 同步）

P4 只审代码与代码内注释；以下文档/治理文件的事实与措辞留给 P5 统一同步，不要作为 R1/R2 的需修复项：
- .agents/.skill-lock.json
- AGENTS.md
- SKILLS.md
- docs/knowledge-base/README.md
- docs/knowledge-base/interaction/terminal/README.md
- docs/knowledge-base/interaction/terminal/terminal-xterm-tui-hardening-2026-12-01.md
- docs/root-cause-to-close/2026-12/progress-2026-12-01-110259.md
- docs/root-cause-to-close/2026-12/reviews/progress-2026-12-01-110259/manifest-rev2.md
- docs/root-cause-to-close/2026-12/reviews/progress-2026-12-01-110259/terminal-hardening-r1-rev1-report.md
- docs/root-cause-to-close/2026-12/reviews/progress-2026-12-01-110259/terminal-hardening-r1-rev2-report.md
- docs/root-cause-to-close/2026-12/reviews/progress-2026-12-01-110259/terminal-hardening-r2-rev2-report.md
