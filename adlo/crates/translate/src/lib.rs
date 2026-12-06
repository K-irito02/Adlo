//! 端侧离线翻译引擎。
//!
//! 把 Firefox Translations 的 Bergamot/Marian int8 模型包成宿主可用的翻译服务：
//! 模型清单（自托管分发 + 校验）、引擎生命周期、批量翻译。
//!
//! # 为什么要自己做模型分发
//!
//! 上游 `fxtranslate` 有内置的 `net` 模型下载，但从 Mozilla 的 Remote Settings / CDN
//! 拉取。上游 README 明确写了这是给 Firefox 的流量、不构成对下游的稳定契约，要求
//! 下游自托管。因此本 crate **不用** 上游 `net` feature，改为读一份自带的分发清单
//! （[`ModelManifest`]），从我们控制的地址下载并按 sha256 校验。
//!
//! # 线程模型
//!
//! 每个语言对由一个**专属线程**独占引擎：`fxtranslate` 的 SIMD 权重句柄是 C++ 原始
//! 指针，上游只实现 `Sync` 而未实现 `Send`，所以引擎不能跨线程移动。详见
//! [`translator`] 模块文档。对外暴露的 [`Translator`] 本身是 `Send + Sync`。

mod bundled;
mod download;
mod manifest;
mod translator;

pub use bundled::{BUNDLED_MANIFEST_JSON, bundled_manifest};
pub use download::{
    DownloadProgress, ProgressFn, install_from_manifest_json, install_pack, is_installed,
};
pub use manifest::{ManifestError, ModelFile, ModelManifest, ModelPack, PackPaths, ResolvedPack};
pub use translator::{Translator, TranslatorError, models_present, pack_dir_of};
