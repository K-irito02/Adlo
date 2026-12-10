# 0049 远程 CI 只兜底质量门禁

- 状态：已采纳（2026-12-11）
- 相关：ADR-0028（发布只走本地脚本，不受本决策影响）

## 背景

质量门禁此前**只在本地**执行：`check:changed` 覆盖受影响范围，`check:all` 靠人记得敲。2026-12-10 的收尾里，一个 vendored crate（`fxtranslate`）的 `cargo clippy --workspace --all-targets` 坏了很久才被发现——受影响门禁对它按设计跳过（打印 "clippy skipped"），而全量门禁没有人在跑。

仓库更早有过远程 CI（`.github/workflows/quality-gates.yml`），但它从未真正运行过：`187542150` 提交留下的运行记录显示 5 个 job 全部在 2–4 秒内失败、`steps: []`，原因是 workflow 里引用了不存在的 action 版本（`actions/checkout@v7`、`actions/setup-node@v7`、`pnpm/action-setup@v6`）。这些失败没有日志、没有通知，于是它被当作"CI 不可靠"直接删掉了。

## 决策

恢复 GitHub Actions，但**只做兜底**，不接管发布：

| 触发 | 内容 |
| --- | --- |
| push 到 `main`、任意 PR | `pnpm run check:repo`（仓库不变量 + 脚本测试，约 2 分钟） |
| nightly、`v*` tag、手动触发 | `pnpm run check:all`（全量 Rust + 前端 6000+ 用例） |

- 失败在非 PR 场景自动开/更新 `ci-failure` issue，正文带失败 job → step 与运行链接；同一提交只保留一条 issue（按 SHA 匹配），绿跑后自动关闭。`gh` 可用时用 `pnpm run ci:status` / `ci:logs` 在终端取日志尾部。
- `slot-1` / `slot-2` 不单独触发 push 运行：三树对齐时只有 `main` 触发，避免同提交三份报告；未合入 `main` 的分支用 PR 或手动触发。
- 运行列表在公开仓库上可匿名读取，不依赖 `gh` 登录；日志下载才需要 `gh auth login`。
- 发布（签名、上传 Gitee/GitHub Release）仍只在本机执行，见 ADR-0028；CI 里不存任何签名私钥或发布令牌。
- Gitee 是代码镜像，不在 Gitee 上另建 CI。

## 后果

- 全量门禁的失败会留下公开证据，不再依赖"记得跑"；崩溃的 vendored 目标这类只会在 `--all-targets` 暴露的问题有固定出口。
- 公开仓库的 Actions 分钟数免费；nightly 大约 30–40 分钟，不影响本地体验。
- Rust toolchain 由 `adlo/rust-toolchain.toml` 钉在 1.97.1，CI 不在 workflow 里另写一份版本，避免两处漂移。
- Windows runner 磁盘偏紧：全量 job 关闭 debug 信息（`CARGO_PROFILE_DEV_DEBUG=0`）并打印磁盘余量，用于夜间失败时判断是否空间不足。
