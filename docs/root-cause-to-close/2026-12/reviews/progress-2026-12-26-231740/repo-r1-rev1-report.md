## 范围

- scope：repo
- phase：r1
- rev：1
- 归属文件：`adlo/Cargo.lock`（快照 `.review-diffs/adlo_Cargo.lock-r1-rev1.diff`）

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

- 无。

### 核对记录（Spec + Standards）

- **Spec**：需求真源（`progress-2026-12-26-231740.md` 事项 2）要求 `update_stage.rs` 做 sha256 与 minisign 签名校验。`adlo/src-tauri/src/update_stage.rs:14,16` 直接使用 `minisign_verify::{PublicKey, Signature}` 与 `sha2::{Digest, Sha256}`，因此 `adlo` 包直接声明这两个依赖是必要且与实现一致的，非不必要依赖。
- **Cargo.toml 一致性**：`adlo/src-tauri/Cargo.toml:39` 声明 `minisign-verify = "0.2"`，对应 lock 中 `minisign-verify 0.2.5`；`:40` 声明 `sha2.workspace = true`，根 `adlo/Cargo.toml:69` 为 `sha2 = "0.10"`，对应 lock 中 `sha2 0.10.9`。版本约束均满足。
- **来源 / 校验**：diff 仅在 `[[package]] name = "adlo"` 的 `dependencies` 列表新增 `"minisign-verify"` 与 `"sha2"` 两行；两个包条目在 base 中已存在（`minisign-verify 0.2.5` 原为 `tauri-plugin-updater` 的传递依赖，`sha2 0.10.9` 已被多个 crate 使用），未新增/修改任何 `source`、`checksum`、版本或包条目，无重复版本、无 git/path 非 registry 来源、无校验和异常。
- **Standards**：lockfile 变更最小且与 Cargo.toml 声明逐项对应，无多余条目、无残留旧依赖；未发现本 scope 内的规约违规。

## 记录不修

- 观察（非本 scope 归属）：`adlo/src-tauri/Cargo.toml:39` 的 `minisign-verify = "0.2"` 为成员 crate 内联版本声明，未走根 `[workspace.dependencies]` + `.workspace = true`（`.agents/rules/rust-cargo-workspace-central-config.md`）；该文件归 `rust` scope，由 `rust` 审查代理判断，本 scope 不重复产出 finding。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
