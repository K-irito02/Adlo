//! 真实下载 → 校验 → 落盘 → 翻译 的端到端测试。
//!
//! 默认**跳过**：要下载 31.7 MB，不能进日常门禁。设
//! `ADL_TRANSLATE_DOWNLOAD_TEST=1` 才运行。下载目标是临时目录，结束时删除。
//!
//! 这个测试覆盖单测覆盖不到的那段：清单里的 `sha256` 与实际分发的文件是否真的
//! 对得上。清单写错哈希时，单测仍会全绿，而用户装不上——只有真下载能发现。
//!
//! 它同时验证「Gitee → GitHub」双源在真实网络上可用。

use std::path::PathBuf;
use std::time::Instant;

use adl_translate::{ModelManifest, ModelSourceConfig, Translator, install_pack};

fn enabled() -> bool {
    matches!(std::env::var("ADL_TRANSLATE_DOWNLOAD_TEST").as_deref(), Ok("1"))
}

/// 临时目录，测试结束后删除。
fn temp_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "adl-translate-dl-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn downloads_verifies_and_translates_from_bundled_manifest() {
    if !enabled() {
        eprintln!("跳过：设 ADL_TRANSLATE_DOWNLOAD_TEST=1 以运行真实下载测试");
        return;
    }

    let cache_root = temp_root("good");
    let manifest = adl_translate::bundled_manifest().expect("内嵌清单应能解析");
    let pack = manifest.resolve("en", "zh-Hans").expect("应能解析出 en→zh-Hans");

    // 用默认源（Gitee → GitHub），与真实用户路径一致。
    let source = ModelSourceConfig::default();
    let client = reqwest::Client::builder().build().expect("构建 HTTP 客户端");
    let rt = tokio::runtime::Runtime::new().expect("构建 runtime");

    let started = Instant::now();
    let paths = rt
        .block_on(install_pack(&client, &cache_root, &pack, &source, None))
        .expect("从默认源下载应成功");
    eprintln!("下载并校验完成，耗时 {:?}", started.elapsed());

    assert!(paths.all_present(), "三个关键文件都应存在：{paths:?}");
    assert!(
        !std::fs::read_dir(&paths.directory)
            .expect("读目录")
            .flatten()
            .any(|e| e.file_name().to_string_lossy().ends_with(".part")),
        "不应留下 .part 中间文件"
    );

    // 用下载到的模型真翻一句。
    let translator = Translator::new();
    let out = translator
        .translate("en", "zh-Hans", &paths, "Click the button to save your changes.")
        .expect("翻译应成功");
    eprintln!("译文：{out}");
    assert!(!out.is_empty());
    assert!(
        out.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
        "译文应包含中文，实际：{out}"
    );

    let _ = std::fs::remove_dir_all(&cache_root);
}

#[test]
fn wrong_hash_is_rejected_before_landing() {
    if !enabled() {
        eprintln!("跳过：设 ADL_TRANSLATE_DOWNLOAD_TEST=1 以运行");
        return;
    }

    // 把第一个文件的 sha256 改坏：必须报错，且不得留下最终文件。
    let raw = adl_translate::BUNDLED_MANIFEST_JSON;
    let mut manifest = ModelManifest::from_json(raw).expect("清单应能解析");
    let original = manifest.packs[0].files[0].sha256.clone();
    manifest.packs[0].files[0].sha256 = "00".repeat(32);

    let cache_root = temp_root("bad");
    let pack = manifest.resolve("en", "zh-Hans").expect("应能解析");
    let source = ModelSourceConfig::default();
    let client = reqwest::Client::new();
    let rt = tokio::runtime::Runtime::new().expect("构建 runtime");

    let err = rt
        .block_on(install_pack(&client, &cache_root, &pack, &source, None))
        .expect_err("哈希不符必须报错");
    eprintln!("按预期拒绝：{err}");
    assert!(!original.chars().all(|c| c == '0'), "清单里的原哈希不应是全零");

    let target = cache_root.join("en-zh-Hans").join("model.enzh.intgemm.alphas.bin");
    assert!(!target.exists(), "校验失败时不应留下最终模型文件");

    let _ = std::fs::remove_dir_all(&cache_root);
}
