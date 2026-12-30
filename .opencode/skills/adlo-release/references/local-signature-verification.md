# 本地签名与离线验签

Rune 安装包的签名使用 minisign 兼容 Ed25519：`rune-sign.mjs` 用 32 字节种子（或 64 字节 minisign secret key 的前 32 字节）签名，生成 `<installer>.sig`（base64 包裹 minisign 文本）；公钥来自

```powershell
$pubKey = (Get-Content adlo/rune-app/rune.conf.json | ConvertFrom-Json).updater.pubkey
```

## 签名

```powershell
# adlo/ 下；--seed 可以是 b64 字符串或 @文件路径
pnpm run rune:sign -- --installer rune-app/package/Adlo-<ver>-setup.exe --seed @%USERPROFILE%\.adlo\release.seed --version <ver>
```

签名会校验派生公钥与 `rune.conf.json` 的 `updater.pubkey` 匹配；不匹配直接失败（不要临时改公钥）。

## 离线验签

```powershell
pnpm run rune:verify-signature -- --installer rune-app/package/Adlo-<ver>-setup.exe --signature rune-app/package/Adlo-<ver>-setup.exe.sig
```

期望返回 `OK` / `verified: true`。`rune:release` 在写出清单前会自动执行同样的公钥回验；`--skip-verify` 只用于排查，不得用于正式发布。

核对 `.sig` 的 `trusted comment` 包含 `timestamp:`、`file:<安装包名>` 与 `version:<ver>`；时间/文件名/版本不符说明用了旧包或错误种子。`.sha256` 是 `sha256sum` 兼容的一行校验和。

## 边界

- 此验签只验证安装包与 `rune.conf.json` 公钥匹配，不证明 Release 上传完整或清单 URL 可达；发布后仍需核对两个更新源的清单与附件。
- 客户端更新器（`rune-app/src/update.rs`）在下载完成后用同一公钥校验签名；清单中的 `signature` 字段应为 base64 的 minisign 文本。
