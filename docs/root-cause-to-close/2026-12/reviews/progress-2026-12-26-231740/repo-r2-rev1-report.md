## 范围

- scope：repo
- phase：r2
- rev：1

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

- 无。

### 核查记录

- 本轮 `adlo/Cargo.lock` 仅在 `[[package]] name = "adlo"` 的 `dependencies` 中新增 `minisign-verify` 与 `sha2` 两条边；两条均与 `adlo/src-tauri/Cargo.toml` 声明（`minisign-verify = "0.2"`、`sha2.workspace = true` → 工作区 `sha2 = "0.10"`）一一对应。
- 两个包本体已存在于锁文件（`minisign-verify 0.2.5`、`sha2 0.10.9`，均为既有传递依赖），未新增多余包条目、未出现重复版本或过期锁定；解析版本满足声明范围。
- 两个依赖均有真实消费：`adlo/src-tauri/src/update_stage.rs` 使用 `minisign_verify::{PublicKey, Signature}` 与 `sha2::{Digest, Sha256}`。
- 未发现无用包、多余依赖或需清理的锁条目。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。

<!-- 返回前运行：pnpm --dir adlo run review:report -- check <本文件>（退出码 0 才算完成） -->
