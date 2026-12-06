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

## 体积与平台限制

单个文件最大是模型本体的 **31.4 MB**（zstd 压缩后），低于 Gitee Release
单文件 100 MB 的上限，因此双源都能承载，不需要分片。

## 更新模型时

1. 从 Mozilla 取新版本文件，解压算出明文的 `sha256` 与字节数（清单校验的是解压后内容）；
2. 更新 `manifest.json` 的 `size` / `sha256`；
3. 把文件传到两个 Release 的同一路径；
4. 跑一遍真实下载测试（`ADL_TRANSLATE_DOWNLOAD_TEST=1`）确认哈希对得上。
