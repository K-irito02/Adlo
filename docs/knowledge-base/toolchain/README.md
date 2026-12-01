# Toolchain

Lessons learned from toolchain configuration and troubleshooting.

## Files

- [git-schannel-revocation-check-fix-2026-07-21.md](./git-schannel-revocation-check-fix-2026-07-21.md) — Fix for Git SChannel revocation check issue
- [git-proxy-port-mismatch-fix-2026-07-30.md](./git-proxy-port-mismatch-fix-2026-07-30.md) — Git proxy port mismatch fix
- [tauri-dev-stale-exe-lock-2026-08-16.md](./tauri-dev-stale-exe-lock-2026-08-16.md) — Tauri dev 模式 Windows 残留进程锁定 exe 导致 Rust 修改不生效（根因、路径精确 kill、waitForUnlock、红绿测试方法）
- [skill-system-retirement-2026-10-24.md](./skill-system-retirement-2026-10-24.md) — 技能系统精简与文档真源化：三个技能退役并入 `root-cause-to-close`、产物目录归档、技能说明集中到根 `SKILLS.md`
- [wdio-tauri-desktop-e2e-eval-2026-10-28.md](./wdio-tauri-desktop-e2e-eval-2026-10-28.md) — 桌面端 E2E 实测评估：`@wdio/tauri-service` 跑通 5 条真机冒烟（3 连跑全绿、整轮 ~15s），集成成本中等，结论可行但按需启用（不进默认门禁）
- [tauri-frontend-dist-dev-bootstrap-2026-10-30.md](./tauri-frontend-dist-dev-bootstrap-2026-10-30.md) — `cargo tauri dev` 编译期要求 `frontend/dist` 存在；启动器补 dev 占位页，release 的 beforeBuildCommand 覆盖
- [cargo-build-requires-staged-sidecar-2026-10-31.md](./cargo-build-requires-staged-sidecar-2026-10-31.md) — 裸 `cargo build` 报 externalBin 缺失：tauri-build 编译期校验 sidecar，裸 cargo 不触发 staging；补 `cargo:build` 并统一文档入口
- [project-rename-and-hosted-path-detection-2026-11-05.md](./project-rename-and-hosted-path-detection-2026-11-05.md) — 全仓改名的三坑：PS 5.1 读无 BOM UTF-8 脚本把 CJK 读成 GBK、`target/` 残留旧绝对路径、「系统安装」探测不能看应用自己注入过的 PATH