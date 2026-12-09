//! 端到端翻译测试：用**真模型**跑一遍，兼作 SIMD 内核的运行时门禁。
//!
//! 这是 `FXTRANSLATE_REQUIRE_SIMD` 之外的第二道防线。编译期的门禁只能证明
//! 「SIMD 内核编出来了」，这条测试证明「它真的在按 SIMD 速度跑」——上游那两个
//! Windows 缺陷的表现正是「编译成功但静默退回标量」，只看编译结果发现不了。
//!
//! # 为什么不是无条件运行
//!
//! 模型有 49.5 MB，不能塞进仓库。测试从 `ADL_TRANSLATE_TEST_MODEL_DIR` 指向的目录
//! 读取已下载的模型（布局：`<dir>/en-zh-Hans/model.enzh.*` 等）；变量未设置或文件
//! 不全时**跳过**而不是失败——否则没有模型的开发机 / CI 会红。
//!
//! 下载一次即可：
//!
//! ```text
//! fxtranslate-cli translate en zh-Hans "hello"   # 会落盘到 %LOCALAPPDATA%\fxtranslate\models
//! ```
//!
//! 然后把该目录设为 `ADL_TRANSLATE_TEST_MODEL_DIR`。

use std::path::PathBuf;
use std::time::Instant;

use adl_translate::{PackPaths, ResolvedPack, Translator};

/// 单句延迟上限（毫秒）。
///
/// 实测 AVX2 约 18 ms、标量约 115 ms。取 50 ms 作为分界：既容忍 CI 慢机的抖动，
/// 又能在退化到标量时**稳定触发**失败。这道断言的意义就在于此。
const MAX_MS_PER_SENTENCE: f64 = 50.0;

fn model_dir() -> Option<PathBuf> {
    let raw = std::env::var("ADL_TRANSLATE_TEST_MODEL_DIR").ok()?;
    if raw.trim().is_empty() {
        return None;
    }
    Some(PathBuf::from(raw))
}

fn en_zh_paths(dir: &std::path::Path) -> PackPaths {
    let pack_dir = dir.join("en-zh-Hans");
    // 文件名随上游命名约定；按实际存在的那个找，避免硬编码版本号。
    let pick = |prefixes: &[&str], fallback: &str| -> PathBuf {
        if let Ok(entries) = std::fs::read_dir(&pack_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if prefixes.iter().any(|p| name.starts_with(p)) {
                    return entry.path();
                }
            }
        }
        pack_dir.join(fallback)
    };
    let shortlist = pick(&["lex."], "lex.bin");
    PackPaths {
        directory: pack_dir.clone(),
        model: pick(&["model."], "model.bin"),
        src_vocab: pick(&["srcvocab."], "srcvocab.spm"),
        trg_vocab: pick(&["trgvocab."], "trgvocab.spm"),
        shortlist: shortlist.exists().then_some(shortlist),
    }
}

#[test]
fn translates_english_to_chinese_with_real_model() {
    let Some(dir) = model_dir() else {
        eprintln!("跳过：未设置 ADL_TRANSLATE_TEST_MODEL_DIR（见本文件文档头）");
        return;
    };
    let paths = en_zh_paths(&dir);
    if !paths.all_present() {
        eprintln!("跳过：{dir:?} 下没有完整的 en→zh-Hans 模型");
        return;
    }

    let translator = Translator::new();

    // 1) 加载 + 单句翻译：内容正确性
    let started = Instant::now();
    let out = translator
        .translate("en", "zh-Hans", &paths, "Hello world, this is a translation test.")
        .expect("翻译应成功");
    let first_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert!(!out.is_empty(), "译文不应为空");
    // 只断言「确实译成了中文」这个稳健事实，不锁死具体措辞——模型可能随版本微调。
    assert!(
        out.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
        "译文应包含中日韩统一表意文字，实际得到：{out}"
    );
    eprintln!("首次（含加载 {first_ms:.0} ms）：{out}");

    // 2) 热身后测速度：SIMD 门禁
    let sentences = [
        "Click the button to save your changes.",
        "This document describes how to install the application on Windows.",
        "Please restart your computer after the update is complete.",
        "Settings",
        "Sign in",
    ];
    // 预热一轮，排除首次加载与缓存效应
    for s in &sentences {
        let _ = translator.translate("en", "zh-Hans", &paths, s);
    }

    let mut total_ms = 0.0;
    for s in &sentences {
        let t = Instant::now();
        let _ = translator.translate("en", "zh-Hans", &paths, s);
        total_ms += t.elapsed().as_secs_f64() * 1000.0;
    }
    let avg_ms = total_ms / sentences.len() as f64;
    eprintln!("平均单句 {avg_ms:.1} ms（上限 {MAX_MS_PER_SENTENCE} ms）");

    // 3) 批量路径：与单条路径结果一致
    let batch: Vec<String> = sentences.iter().map(|s| s.to_string()).collect();
    let batched =
        translator.translate_batch("en", "zh-Hans", &paths, &batch).expect("批量翻译应成功");
    assert_eq!(batched.len(), batch.len(), "批量结果条数应与输入一致");
    for (i, item) in batched.iter().enumerate() {
        assert_eq!(
            *item,
            translator.translate("en", "zh-Hans", &paths, &batch[i]).expect("单条应成功"),
            "第 {i} 条：批量与单条结果必须一致"
        );
    }

    // 4) 空白条目不进模型
    let with_blanks = translator
        .translate_batch("en", "zh-Hans", &paths, &["".to_string(), "Settings".to_string()])
        .expect("含空白的批量应成功");
    assert_eq!(with_blanks[0], "", "空字符串应原样返回");
    assert!(!with_blanks[1].is_empty(), "非空条目应被翻译");

    assert!(
        avg_ms < MAX_MS_PER_SENTENCE,
        "单句 {avg_ms:.1} ms 超过 {MAX_MS_PER_SENTENCE} ms 上限——\
         很可能 SIMD 内核未生效、退化到了标量路径（实测标量约 115 ms/句）。\
         检查 fxtranslate 的 build.rs 是否真的按目标平台传了正确的 SIMD 标志。"
    );
}

#[test]
fn uninstalled_pack_reports_clean_error() {
    // 不需要模型：验证「未安装」是明确的错误，而不是 panic 或空串。
    let translator = Translator::new();
    let paths = PackPaths {
        directory: PathBuf::from("/nonexistent/en-zh-Hans"),
        model: PathBuf::from("/nonexistent/en-zh-Hans/model.bin"),
        src_vocab: PathBuf::from("/nonexistent/en-zh-Hans/src.spm"),
        trg_vocab: PathBuf::from("/nonexistent/en-zh-Hans/trg.spm"),
        shortlist: None,
    };
    let err = translator.translate("en", "zh-Hans", &paths, "hello").expect_err("模型不存在应报错");
    assert!(matches!(err, adl_translate::TranslatorError::ModelNotInstalled { .. }));
}

#[test]
fn resolved_pack_is_constructible() {
    // 编译期契约：ResolvedPack 的字段与 manifest 模块保持可用。
    let pack = ResolvedPack {
        directory: PathBuf::from("en-zh-Hans"),
        pack: adl_translate::ModelPack {
            source: "en".into(),
            target: "zh-Hans".into(),
            display_name: "英语 → 简体中文".into(),
            architecture: "base-memory".into(),
            files: Vec::new(),
        },
        model: "model.bin".into(),
        src_vocab: "srcvocab.spm".into(),
        trg_vocab: "trgvocab.spm".into(),
        shortlist: None,
    };
    assert_eq!(pack.pack.directory_name(), "en-zh-Hans");
}
