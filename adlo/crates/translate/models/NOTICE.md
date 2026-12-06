# 翻译模型的来源、许可与再分发

## 许可（合规依据）

Mozilla 的 `mozilla/translations` 仓库 README 原文：

> The trained models are hosted in a public Google Cloud Storage bucket ….
> **The model files are distributed under the MPL 2.0 license.**

MPL-2.0 授予「使用、复制、公开提供、分发」等权利（§2.1(a)），因此**可以再分发**。
再分发时须遵守 §3 的责任条款，实际要求是：

1. **保留许可声明**——本文件即是。MPL §3.4 禁止移除或更改许可声明。
2. **告知接收方如何取得许可副本**——见下方链接。
3. **说明修改**（如果有）。本项目**未修改**模型权重文件，只做原样搬运。

许可全文：<https://www.mozilla.org/MPL/2.0/>
上游仓库：<https://github.com/mozilla/translations>

## 本项目分发了什么

`adlo/crates/translate/models/manifest.json` 里登记的文件，是从 Mozilla 公开发布的
Firefox Translations 模型中原样复制的 `.zst` 压缩包，未作任何修改。

| 文件 | 解压后 | 说明 |
| --- | --- | --- |
| `model.enzh.intgemm.alphas.bin` | 43.8 MB | Marian int8 模型本体 |
| `srcvocab.enzh.spm` | 0.8 MB | 源语言 SentencePiece 词表 |
| `trgvocab.enzh.spm` | 0.8 MB | 目标语言 SentencePiece 词表 |
| `lex.50.50.enzh.s2t.bin` | 6.5 MB | 词法短表（解码候选） |

## 分发位置

模型不随安装包分发，放在两个 Release 的 `models-v1` 标签下：

- Gitee：`https://gitee.com/K_irito/Adlo/releases/download/models-v1/`
- GitHub：`https://github.com/K-irito02/Adlo/releases/download/models-v1/`

客户端按「Gitee → GitHub」顺序尝试（与 `adl-update` 的更新源策略一致）。
自建镜像可通过 `model-source.json` 的 `mirrorBase` 覆盖。

### ⚠️ `models-v1` 不要删、不要原地覆盖

**这个 Release 是已发布用户获取模型的唯一来源。** 删掉它 = 所有用户点「下载模型」
都会失败；而这些用户端上的版本里，`models-v1` 的地址是**写死在代码里的**
（`crates/translate/src/source.rs` 的 `DEFAULT_SOURCES`），不会自己变。

同理，也**不要往 `models-v1` 里覆盖上传新版文件**：

- 已发布客户端的清单里记着旧文件的 `sha256`；覆盖后新文件哈希不同，这些客户端
  会下载成功但**校验失败**，表现为「模型坏了」而无法自愈；
- Release 资产在 CDN 上还有缓存窗口，覆盖后短时间内不同用户可能拿到新旧混杂的文件。

**更新模型时建新的 tag（`models-v2`、`models-v3`……），不要覆盖旧 tag。**
老版本客户端继续从 `models-v1` 取它认识的文件，新版本客户端改指新 tag，两者互不影响。


## 体积与平台限制

单个文件最大是模型本体的 **31.4 MB**（zstd 压缩后），低于 Gitee Release
单文件 100 MB 的上限，因此双源都能承载，不需要分片。

## 更新模型时

**先建新 tag（如 `models-v2`），不要覆盖 `models-v1`**（原因见上节）。

1. 从 Mozilla 取新版本文件，解压算出明文的 `sha256` 与字节数（清单校验的是解压后内容）；
2. 在 **Gitee 与 GitHub 各建一个新 Release**（tag 递增，如 `models-v2`），上传 4 个文件；
3. 更新 `crates/translate/src/source.rs` 的 `DEFAULT_SOURCES` 基址指向新 tag；
4. 更新 `models/manifest.json` 的 `size` / `sha256`；
5. 跑一遍真实下载测试（`ADL_TRANSLATE_DOWNLOAD_TEST=1`）确认哈希对得上；
6. **保留旧 Release**：仍在用老版本的客户端要继续能从旧 tag 下载。

> 只加语言对、不换现有模型文件时，同样走新 tag，保持「一个 tag = 一份不变量」。

## 校验本次改动是否守住了这些约束

```powershell
# 两个源、每个文件都真的能下载且哈希匹配（不是 HEAD，是真下载 + 解压 + 算哈希）
$env:ADL_TRANSLATE_DOWNLOAD_TEST = "1"
cargo test -p adl-translate --test real_download -- --nocapture
```
