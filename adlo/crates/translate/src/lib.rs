//! 端侧离线翻译引擎。
//!
//! 把 Firefox Translations 的 Bergamot/Marian int8 模型包成宿主可用的翻译服务：
//! 模型清单（自托管分发 + 校验）、下载源策略、引擎生命周期、批量翻译。
//!
//! # 模型从哪来
//!
//! 模型不随安装包分发（约 49.5 MB/语言对，只有真正用到才需要）。下载地址由
//! [`ModelSourceConfig`] 决定：
//!
//! - 配置了 `mirrorBase` → 优先走自己的镜像；
//! - 否则 / 镜像失败且允许兜底 → 走清单里的 canonical URL（当前为 Mozilla CDN）。
//!
//! 上游 `fxtranslate` 的 README 明确要求下游自托管模型（那套 CDN 是给 Firefox 的
//! 流量，不构成对第三方的稳定契约），所以正式发布前必须把 `mirrorBase` 指向自有
//! 镜像并把 `allowCanonicalFallback` 关掉。见 [`ModelSourceConfig`] 与
//! `crates/fxtranslate/VENDORED.md`。
//!
//! 换源只改「从哪拿」，不改「拿到的是什么」：每个文件仍按清单 `sha256` 校验
//! 解压后的明文内容。
//!
//! # 线程模型
//!
//! 每个语言对由一个**专属线程**独占引擎：`fxtranslate` 的 SIMD 权重句柄是 C++ 原始
//! 指针，上游只实现 `Sync` 而未实现 `Send`，所以引擎不能跨线程移动。详见
//! [`translator`] 模块文档。对外暴露的 [`Translator`] 本身是 `Send + Sync`。

mod bundled;
mod download;
mod manifest;
pub mod source;
mod translator;

pub use bundled::{BUNDLED_MANIFEST_JSON, bundled_manifest};
pub use download::{
    DownloadProgress, ProgressFn, install_from_manifest_json, install_pack, is_installed,
};
pub use manifest::{ManifestError, ModelFile, ModelManifest, ModelPack, PackPaths, ResolvedPack};
pub use source::{Candidate, ModelSourceConfig, Origin};
pub use translator::{Translator, TranslatorError, models_present, pack_dir_of};

/// 当前进程实际可用的 int8 GEMM 内核。
///
/// `"avx2"` / `"i8mm+neon64"` / `"wasm-simd128"` 表示加速路径生效；`"scalar"`
/// 表示该构建没有加速内核，或当前 CPU 不支持所需指令集（引擎已自动保留标量路径）。
/// 宿主用它向界面说明「兼容模式」，不需要自己判断 CPU 特性。
pub fn simd_backend() -> &'static str {
    if fxtranslate::gemm_available() { fxtranslate::gemm_backend() } else { "scalar" }
}
