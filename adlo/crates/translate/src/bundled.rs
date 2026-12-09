//! 随包分发的模型清单：编译期内嵌。
//!
//! 不用运行时读文件的原因：清单缺失会让「翻译不可用」变成一个只能靠翻日志解释的
//! 故障。内嵌之后，清单与二进制出自同一次构建，不存在版本错配。
//!
//! 清单里的下载地址目前指向 Mozilla 的公开 CDN。**正式分发前必须改为自托管镜像**
//! （上游 README 明确要求；见 crates/fxtranslate/VENDORED.md）。改地址只需换
//! `models/manifest.json`，不需要动代码。

/// 内嵌的清单 JSON。
pub const BUNDLED_MANIFEST_JSON: &str = include_str!("../models/manifest.json");

/// 解析内嵌清单；失败说明打包的 JSON 坏了（属于构建缺陷，由测试兜住）。
pub fn bundled_manifest() -> Result<crate::manifest::ModelManifest, crate::manifest::ManifestError>
{
    crate::manifest::ModelManifest::from_json(BUNDLED_MANIFEST_JSON)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_manifest_parses() {
        let manifest = bundled_manifest().expect("内嵌清单必须能解析");
        assert_eq!(manifest.version, 1, "清单版本应为 1");
        assert!(!manifest.packs.is_empty(), "内嵌清单应至少有一个语言对");
    }

    #[test]
    fn bundled_manifest_has_en_zh_hans() {
        let manifest = bundled_manifest().expect("内嵌清单必须能解析");
        let pack = manifest.pack("en", "zh-Hans").expect("必须提供 en→zh-Hans");
        // 四个文件：模型 + 双词表 + 词法短表。`resolve` 要求前三类齐全，
        // 因此这里断言条数：清单编辑漏掉文件时本用例会失败。
        assert_eq!(pack.files.len(), 4);
        let resolved = manifest.resolve("en", "zh-Hans").expect("应能解析出三个关键文件");
        assert!(resolved.model.starts_with("model."));
        assert!(resolved.src_vocab.starts_with("srcvocab."));
        assert!(resolved.trg_vocab.starts_with("trgvocab."));
        assert!(
            resolved.shortlist.as_deref().is_some_and(|name| name.starts_with("lex.")),
            "内嵌清单应带词法短表（解码加速 + 与 Firefox 参考实现对齐）"
        );
    }

    #[test]
    fn bundled_manifest_hashes_are_well_formed() {
        let manifest = bundled_manifest().expect("内嵌清单必须能解析");
        for pack in &manifest.packs {
            for file in &pack.files {
                assert_eq!(file.sha256.len(), 64, "{} 的 sha256 应为 64 位十六进制", file.name);
                assert!(
                    file.sha256.chars().all(|c| c.is_ascii_hexdigit()),
                    "{} 的 sha256 含非十六进制字符",
                    file.name
                );
                assert!(file.size > 0, "{} 的体积应为正数", file.name);
                // 默认源（Gitee/GitHub Release）由代码推导，清单只需 path。
                assert!(!file.path.is_empty(), "{} 应有 path", file.name);
                assert!(!file.path.contains(".."), "{} 的 path 不应包含路径跳跃", file.name);
                if let Some(url) = file.url.as_deref() {
                    assert!(url.starts_with("https://"), "{} 的直链应使用 https", file.name);
                }
            }
        }
    }

    #[test]
    fn bundled_manifest_has_no_third_party_cdn_urls() {
        // 回归护栏：模型已改为从本项目自己的 Release 分发，清单里不应再出现
        // 第三方 CDN 的直链（Mozilla 那套托管不构成对下游的稳定契约）。
        let manifest = bundled_manifest().expect("内嵌清单必须能解析");
        for pack in &manifest.packs {
            for file in &pack.files {
                if let Some(url) = file.url.as_deref() {
                    assert!(!url.contains("mozilla.net"), "{} 仍指向第三方 CDN：{url}", file.name);
                }
            }
        }
    }

    #[test]
    fn bundled_manifest_declares_compression_for_every_file() {
        // 当前清单里每个文件都是 zstd 分发。若将来有文件改直传，这条会提醒
        // 同步检查清单说明，而不是让 compression 字段悄悄变成 None。
        let manifest = bundled_manifest().expect("内嵌清单必须能解析");
        for pack in &manifest.packs {
            for file in &pack.files {
                assert!(
                    file.compression.is_some(),
                    "{} 应声明 compression（当前清单全部为 zstd）",
                    file.name
                );
            }
        }
    }
}
