# Vendored assets: libghostty-vt 1.1.0（x64 Windows GNU ABI）

来源：官方 libghostty-vt 独立发布 **1.1.0**（2026-12-10），MIT，
<https://lib.ghostty.org/vt/> 与 <https://github.com/ghostty-org/ghostty>。

官方发布目录：<https://release.files.ghostty.org/libghostty-vt/1.1.0/>

| 资产 | 来源文件 | 说明 |
| --- | --- | --- |
| `x64/ghostty-vt.dll` | `ghostty-vt-1.1.0-x86_64-windows-gnu.zip` → `bin/ghostty-vt.dll` | 运行时 DLL，随 `adl-server` 分发 |
| `x64/ghostty-vt.lib` | 同 zip → `lib/ghostty-vt.lib` | MSVC 链接用 import library |
| `x64/include/ghostty/**` | 同 zip → `include/ghostty/**` | 官方 1.1.0 C 头文件，升级/核对 ABI 用 |
| `x64/LICENSE` | 同 zip → `LICENSE` | MIT 正文 |
| `x64/README.md` | 同 zip → `README.md` | 官方 Windows 打包说明 |

## 校验（2026-12-22 下载核对）

官方 `SHA256SUMS` 中 zip 条目：

```text
60682358c929102311e06f73581359bbf2f14deeb6aa146ceb56d013755a2d7c  ghostty-vt-1.1.0-x86_64-windows-gnu.zip
```

解包后随包文件：

| 文件 | 大小 | SHA-256 |
| --- | --- | --- |
| `x64/ghostty-vt.dll` | 2 655 744 B | `ee214517b438c068ef941d7c60cba24b92df00bc61b5810118756c66bac040a1` |
| `x64/ghostty-vt.lib` | 57 796 B | `937450db3857c0aa3adb11d0fc88ac54b9c3ee48b42410c6beb85d728627c493` |

官方发布包同时提供 minisign 签名（`.minisig`）；本仓源码锁测试校验 `ghostty-vt.dll` / `ghostty-vt.lib` 哈希、资源清单、官方 LICENSE 与版本构建信息；升级时按下方步骤同步更新。

## 为什么随包分发

- Adlo 终端引擎运行在 Rust `adl-server` 中，经官方 C ABI 使用 `libghostty-vt`；WebView 只负责自建渲染与 IME/输入覆盖层（见 [ADR 0057](../../../../docs/adr/0057-terminal-engine-libghostty-vt.md)）。
- 官方 Windows 预编译为 gnu ABI：MSVC 程序经 import lib 链接 DLL；官方静态库不兼容 MSVC `link.exe`。
- 运行期 DLL 需位于 `adl-server.exe` 同目录（或 PATH）。Rune 打包脚本把 `resources/libghostty-vt/x64/ghostty-vt.dll` 复制到安装包根目录 `ghostty-vt.dll`；dev/测试构建由 crate `build.rs` 复制到 `target/<profile>/` 与 `target/<profile>/deps/`。
- 运行期不引入 Zig 0.17；只有升级/从源码重打包时才需要 Zig 工具链。

## 许可

MIT，`Copyright (c) 2024 Mitchell Hashimoto, Ghostty contributors`。许可正文见 `x64/LICENSE`，关于页声明文案见 `adlo/rune-app/i18n/catalog.json`（`aboutNoticeLibghosttyVt`）与第三方声明生成物（`libghostty-vt`）。

## 升级步骤

1. 从 <https://release.files.ghostty.org/libghostty-vt/VERSION/> 下载 `SHA256SUMS`、zip 与 `.minisig` 并核验 SHA-256 / minisign。
2. 解包后覆盖 `x64/ghostty-vt.dll`、`x64/ghostty-vt.lib`、`x64/LICENSE`、`x64/README.md` 与 `x64/include/ghostty/**`，更新本文件哈希与版本。
3. 更新 `adlo/crates/ghostty-vt/src/bindings.rs`（从对应版本头文件重新生成，或逐项核对新增 ABI 字段/函数；当前文件源自 1.1.0 头文件并标注了生成来源）。
4. 运行 `pnpm --dir adlo run cargo:test` 中的 `adl-ghostty-vt` 测试，确认 `vendor_lock` 与 `engine_contract` 全部通过，且 `ghostty_build_info` 报出目标版本。
5. 若新增/变更 API 影响终端引擎，同步更新契约测试与文档。
