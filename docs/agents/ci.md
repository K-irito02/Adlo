# 远程 CI

本仓的全量门禁此前只靠人记得在本地敲 `check:all`：`.husky/pre-push` 只跑受影响范围，`scripts/release.mjs` 也不跑全量。2026-12-10 一个 vendored crate 的 `cargo clippy --all-targets` 坏了很久才被发现，就是因为受影响门禁对它按设计跳过。现在由 `.github/workflows/ci.yml` 在远程兜底。

> 历史：仓库 2026-10 有过 `quality-gates.yml`，但那套 workflow 引用了不存在的 action 版本（`actions/checkout@v7`、`actions/setup-node@v7`、`pnpm/action-setup@v6`），每次 push 的 5 个 job 都在 2–4 秒内失败且没有步骤日志，随后被整体删除。改 workflow 时先用 `actionlint` 或至少确认 action 的 tag 真实存在；`pnpm --dir adlo run ci:status` 能看到最近运行结论。

## 跑什么、多久跑

| 触发 | job | 内容 | 大致耗时 |
| --- | --- | --- | --- |
| push 到 `main`、任意 PR | `repo` | `cargo fetch --locked` + `pnpm run notices:check` + `pnpm run check:repo` | ~2–3 分钟 |
| nightly（02:00 CST）、`v*` tag、手动触发 | `full` | `pnpm run check:all`（含 Rust 全量、脚本测试与插件测试） | ~25–40 分钟 |

`slot-1` / `slot-2` 不单独触发 push 运行：它们是 `main` 的对齐镜像，一次推送三树会得到三份同提交的报告。未合入 `main` 的分支需要远程验证时，开 PR 或在 Actions 页面手动触发并选择该分支。

`full` 不挂在每次 push 上：全量要编译整个 Rust workspace 并跑全量测试，成本放在夜间与发版前更合适。需要立刻验证时在 Actions 页面点 **Run workflow**（`workflow_dispatch`）。

Gitee 只是代码镜像，CI 以 GitHub Actions 为唯一真源。

## 通知：失败不会被埋掉

1. **失败自动开 issue**：`report` job 在非 PR 的失败运行上创建/更新带 `ci-failure` 标签的 issue，标题为 `CI 失败：<分支>`。issue 正文包含分支、提交、失败的 job 与 step、运行链接，以及本地复现命令。同一提交（SHA）只保留一条：重跑或从别的分支手动跑时评论到已有 issue。
2. **恢复后自动关**：只有 `full` 真正跑过且成功时才收口——`main` 的全量绿跑关闭所有 issue；只跑 `repo` gate 的 main push 只关 `CI 失败：main`；tag / 分支的绿跑只关同一提交的 issue。避免把未验证的失败误标成已恢复。
3. **GitHub 原生通知**：推送触发者默认会收到失败运行的邮件与网页铃铛（Settings → Notifications → Actions 保持默认即可）。
4. **PR**：失败直接显示在 PR 的 checks 里，不额外开 issue。

第一次接入时 issue 标签由 workflow 自动创建；如果仓库关了 Issues，需要先打开，否则 `report` job 会在创建 issue 那一步失败（运行日志里能看到 410/403）。

## 查看与修复

```powershell
# adlo/ 下
pnpm run ci:status                 # 最近 10 次运行（conclusion / 分支 / SHA / 链接提示）
pnpm run ci:status -- --branch main
pnpm run ci:watch                  # 等当前 HEAD 的运行结束（轮询；读不到状态时重试）
pnpm run push:both -- main slot-1 slot-2 --watch-ci   # 推送后直接等 GitHub CI 结束
pnpm run ci:logs                   # 最近一次失败运行的失败步骤 + 日志尾部（120 行）
pnpm run ci:logs -- --run 1234567  # 指定运行
pnpm run ci:logs -- --all          # 连成功步骤的日志一起取
```

需要从失败步骤续跑时，在 Actions 页面 **Run workflow** 填 `from`（如 `cargo:test`），等价于 `node scripts/check-all.mjs --from`。

前置：`gh auth login -h github.com`，scope 勾 `repo`；要推送 `.github/workflows/*` 还需要 `workflow` scope。`gh` 走 `HTTPS_PROXY` / `HTTP_PROXY`，**不读** git 的 `http.proxy`——登录超时先查代理；`release:preflight` 已检查登录与 `GITEE_TOKEN`。未登录时 `ci:status` 仍能列出运行（公开仓库匿名 REST），`ci:logs` 会打印失败的 job → step 与运行页，只有日志正文需要登录。拿到 step 名之后本地复现：

```powershell
pnpm run check:repo
node scripts/check-all.mjs --from <失败的那一步>   # 断点续跑，不必重头
```

修好 push 后，如果 `ci-failure` issue 描述的就是同一个问题，直接关掉；下一次失败会重新开。

## 与本地门禁的关系

- CI 不替代本地 `check:all`：`check:all` 仍是合并/发布前的主门禁，CI 只是「有人忘了跑」时的兜底与证据留存。
- `repo` job 也跑 `notices:check`：锁文件变更最容易漏生成第三方声明，pre-commit 虽会拦，但 push 阶段就需要远端证据。该检查离线运行，前置 `cargo fetch --locked` 保证全平台 crate 源码齐全，缓存由 `Swatinem/rust-cache@v2` 复用。
- `check:local-docs`、`check:skills-worktrees` 在 CI 的单工作树检出里自动跳过（本地多工作树才需要对齐）。
- 桌面 E2E 不在 CI 里：`pnpm --dir adlo run e2e:rune` 需要构建并运行 `adlo-rune` 二进制，按技能 `desktop-e2e-wdio` 在本地按需跑。
