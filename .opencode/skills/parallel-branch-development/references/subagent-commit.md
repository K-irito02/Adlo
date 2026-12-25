# 子代理提交与会话归属（worktree:session）

主代理派发会执行 `git commit` 的实现 / 审查子代理时，子代理进程的会话 id 与父会话不同；pre-commit 的 `worktree:session check` 会把登记表中的 active claim 当成 foreign claim 拒绝提交（`adlo/scripts/worktree-session.mjs:275` 比较 `OPENCODE_SESSION_ID` 与 `record.owner`）。

做法二选一：

1. 提示词里给出本工作树登记条目 `.sessions/<session>.json` 的 `owner`；子代理仅在 `git commit` 那一条命令上临时设置 `OPENCODE_SESSION_ID=<owner>`（不改登记表、不传 `--no-verify`），其余命令保持原环境。
2. 或规定子代理只改文件、跑定向测试，由主代理统一 `git add` / `git commit`。

守卫拒绝时会在原有 claim/close 提示后打印 `delegatedCommitHint`（带 `OPENCODE_SESSION_ID=<owner>` 可复制行）；不要为此修改或删除他人的注册表条目。

提交成功后 `post-commit` 会自动收口当前工作树分支的活动会话（`done`）；若子代理提交后父会话还要在同一 slot 分支继续提交代码，重新 `worktree:session -- claim <name>` 后再继续。
