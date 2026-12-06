//! 真实模型下载 → 校验 → 落盘 → 翻译 的端到端测试。
//!
//! 默认**跳过**：要下载 31.7 MB，不能进日常门禁。设
//! `ADL_TRANSLATE_DOWNLOAD_TEST=1` 才运行。下载目标是一个临时目录，
//! 测试结束即删除，不会污染用户缓存。
//!
//! 这个测试的价值在于它覆盖了单测覆盖不到的那段：清单里的 sha256 与真实 CDN 上
//! 的文件是否真的对得上。清单写错哈希时，单测仍会全绿，而用户装不上——只有真下载
//! 能发现。

use std::path::PathBuf;
use std::time::Instant;

use adl_translate::{ModelManifest, Translator, install_pack};

/// 一个真实的 `en → zh-Hans` 清单条目。
///
/// 注意语言码是 `zh-Hans`，不是 `zh`（Firefox 模型的命名约定）。URL 指向 Mozilla
/// 的公开 CDN —— 这是**测试**用途，正式分发必须换成我们自托管的镜像
/// （上游 README 明确要求，见 crates/fxtranslate/VENDORED.md）。
const MANIFEST: &str = r#"{
  "version": 1,
  "packs": [
    {
      "source": "en",
      "target": "zh-Hans",
      "display_name": "英语 → 简体中文",
      "architecture": "base-memory",
      "files": [
        {
          "name": "model.enzh.intgemm.alphas.bin",
          "url": "https://firefox-settings-attachments.cdn.mozilla.net/main-workspace/translations-models-v2/321191b6-2c42-4bca-84ec-b7b074b67bd6.zst",
          "size": 43849787,
          "sha256": "4e5accc141373565ddc8fa1565bceaa8d0c3482a82cab8131c719ebcc6c2157c",
          "compression": "zstd"
        },
        {
          "name": "srcvocab.enzh.spm",
          "url": "https://firefox-settings-attachments.cdn.mozilla.net/main-workspace/translations-models-v2/83278466-fec4-4944-a99d-c2372fa9de88.zst",
          "size": 806952,
          "sha256": "bd9b65504acc6d9726dd281f7defc2adb7c2c22d0688fe2f84697de25197c8c5",
          "compression": "zstd"
        },
        {
          "name": "trgvocab.enzh.spm",
          "url": "https://firefox-settings-attachments.cdn.mozilla.net/main-workspace/translations-models-v2/84236654-1b66-42fc-9ba2-74c37f27e5eb.zst",
          "size": 772004,
          "sha256": "aded6993c36e440284d11cec3f6b8aef9c0e43188a772d80be342a713adf223d",
          "compression": "zstd"
        },
        {
          "name": "lex.50.50.enzh.s2t.bin",
          "url": "https://firefox-settings-attachments.cdn.mozilla.net/main-workspace/translations-models-v2/900beaed-2dba-4a88-ad7c-852ec9e73f6a.zst",
          "size": 6506248,
          "sha256": "4a5e5827788060f1d718a8132b69440929387514a045796e9b77f935db68c055",
          "compression": "zstd"
        }
      ]
    }
  ]
}"#;

fn enabled() -> bool {
    matches!(std::env::var("ADL_TRANSLATE_DOWNLOAD_TEST").as_deref(), Ok("1"))
}

#[test]
fn downloads_verifies_and_translates() {
    if !enabled() {
        eprintln!("跳过：设 ADL_TRANSLATE_DOWNLOAD_TEST=1 以运行真实下载测试");
        return;
    }

    let cache_root = std::env::temp_dir().join("adl-translate-download-test");
    let _ = std::fs::remove_dir_all(&cache_root);

    // 1) 清单解析 + 路径解析
    let manifest = ModelManifest::from_json(MANIFEST).expect("清单应能解析");
    let pack = manifest.resolve("en", "zh-Hans").expect("应能解析出 en→zh-Hans");

    // 2) 真实下载（客户端走系统代理，与产品路径一致）
    let client = reqwest::Client::builder().build().expect("构建 HTTP 客户端");
    let rt = tokio::runtime::Runtime::new().expect("构建 runtime");
    let started = Instant::now();
    let source = adl_translate::ModelSourceConfig::default();
    let paths =
        rt.block_on(install_pack(&client, &cache_root, &pack, &source, None)).expect("下载应成功");
    eprintln!("下载并校验完成，耗时 {:?}", started.elapsed());

    // 3) 落盘检查：三个关键文件都在，且 `.part` 没有残留
    assert!(paths.all_present(), "下载后三个关键文件都应存在：{paths:?}");
    assert!(
        !std::fs::read_dir(&paths.directory)
            .expect("读目录")
            .flatten()
            .any(|e| e.file_name().to_string_lossy().ends_with(".part")),
        "不应留下 .part 中间文件"
    );

    // 4) 用下载到的模型真翻一句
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

    // 同一份清单，但把 sha256 改坏：必须报错，且不得留下最终文件。
    let bad = MANIFEST.replace(
        "4e5accc141373565ddc8fa1565bceaa8d0c3482a82cab8131c719ebcc6c2157c",
        &"00".repeat(32),
    );
    let cache_root = std::env::temp_dir().join("adl-translate-download-test-bad");
    let _ = std::fs::remove_dir_all(&cache_root);

    let manifest = ModelManifest::from_json(&bad).expect("清单应能解析");
    let pack = manifest.resolve("en", "zh-Hans").expect("应能解析");
    let client = reqwest::Client::new();
    let rt = tokio::runtime::Runtime::new().expect("构建 runtime");
    let source = adl_translate::ModelSourceConfig::default();
    let err = rt
        .block_on(install_pack(&client, &cache_root, &pack, &source, None))
        .expect_err("哈希不符必须报错");
    eprintln!("按预期拒绝：{err}");

    let target: PathBuf = cache_root.join("en-zh-Hans").join("model.enzh.intgemm.alphas.bin");
    assert!(!target.exists(), "校验失败时不应留下最终模型文件");

    let _ = std::fs::remove_dir_all(&cache_root);
}
