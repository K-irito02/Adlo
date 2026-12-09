//! fxtranslate: a Rust reimplementation of the Firefox Translations inference
//! engine, validated against the reference C++ engine.
//!
//! - [`trace`] reads the oracle produced by the C++ `TraceRecorder`.
//! - [`model`] reads the marian binary model, giving the logical int8 weights
//!   the packed trace can't.
//! - [`ops`] holds the CPU ops — float, structural, gather, batched matmul, and
//!   the shifted int8 affine.
//! - [`weights`] resolves model parameters; [`spm`] tokenizes; [`shortlist`]
//!   reads the lexical shortlist; [`engine`] runs the transformer and greedy decode.
//!
//! Model management (feature `download`, and `net` for the built-in HTTP client)
//! is the batteries-included, Firefox-independent half: [`remote`] discovers
//! models in Remote Settings, [`cache`] downloads + verifies them into a local
//! cache over a pluggable [`fetch::Fetch`] client, [`lang`] maps language tags to
//! display names, [`route`] resolves a language pair to a direct model or a
//! two-leg pivot, and [`loader`] wires discovery → cache → [`engine`] into a
//! single `src→trg`→[`engine::Engine`] call. All off by default so the plain
//! engine dependency (and wasm) stays lean; an embedder that brings its own HTTP
//! client enables `download` and implements [`fetch::Fetch`].
//!
//! The trace-comparison harness (tolerance comparator, graph-replay bisector) and
//! the diagnostic binary live in the separate `fxtranslate-oracle` dev crate.
//!
//! # Example
//!
//! The batteries-included path (feature `net`): discover the `en`→`es` model in
//! Remote Settings, download+verify it into the local cache (a no-op on a cache
//! hit), build the [`engine::Engine`], and translate.
//!
//! ```no_run
//! # #[cfg(feature = "net")] {
//! use fxtranslate::{cache::Cache, fetch::NetworkFetch, loader::load_engine};
//!
//! let engine = load_engine(&NetworkFetch::new(), &Cache::locate(), "en", "es")?;
//! assert_eq!(engine.translate("The weather is nice today."), "El clima es agradable hoy.");
//! # }
//! # Ok::<(), String>(())
//! ```
//!
//! With your own HTTP client, enable just `download` and implement
//! [`fetch::Fetch`] over your stack; with model files already on disk, skip
//! discovery entirely and call [`engine::Engine::load`] directly.

// Tolerance comparator, built only for `cargo test` so the ops unit tests can
// assert against it. The public comparison harness lives in `fxtranslate-oracle`.
#[cfg(test)]
mod compare;
pub mod engine;
/// Accelerated int8 GEMM (`gemm::PreparedB`): the vendored gemmology SIMD kernel
/// via FFI (`gemmology` feature, native) or the pure-Rust wasm SIMD128 kernel
/// (wasm32 + `simd128`). Present under either so the engine has one fast-path
/// surface; when neither is live it is a scalar-returning stub.
#[cfg(any(feature = "gemmology", fast_gemm))]
pub mod gemm;
pub mod model;
pub mod ops;
pub mod segment;
pub mod shortlist;
pub mod spm;
pub mod trace;
pub mod weights;

/// The int8 GEMM kernel compiled into this build (`"avx2"`, `"i8mm+neon64"`,
/// `"wasm-simd128"`, or `"scalar"`).
///
/// This reports the build artifact, not whether the current CPU can run it — use
/// [`gemm_available`] for the runtime answer. Keeping them separate lets build
/// gates assert which kernel was compiled while the host reports whether the fast
/// path is actually usable.
pub fn gemm_backend() -> &'static str {
    #[cfg(any(feature = "gemmology", fast_gemm))]
    {
        crate::gemm::backend()
    }
    #[cfg(not(any(feature = "gemmology", fast_gemm)))]
    {
        "scalar"
    }
}

/// Whether the compiled int8 GEMM kernel can run on this CPU.
///
/// `false` means the engine keeps the scalar path (translation still works, but is
/// slower). The check is runtime-only: the kernel is compiled with `-mavx2` /
/// `-march=...i8mm` and would trap on a CPU without that feature.
pub fn gemm_available() -> bool {
    #[cfg(any(feature = "gemmology", fast_gemm))]
    {
        crate::gemm::cpu_supports_kernel()
    }
    #[cfg(not(any(feature = "gemmology", fast_gemm)))]
    {
        false
    }
}

// Portable model discovery (feature `discovery`; `download` implies it): record
// parsing, pivot/catalog routing, and the pure verify+decompress. All wasm-safe.
#[cfg(feature = "discovery")]
pub mod cache;
#[cfg(feature = "discovery")]
pub mod remote;
#[cfg(feature = "discovery")]
pub mod route;

// Native model management (feature `download`; `net` adds the built-in HTTP
// client). The `std::fs`/`dirs` cache storage lives inside `cache` behind
// `download`; these modules are native-only.
#[cfg(feature = "download")]
pub mod fetch;
#[cfg(feature = "download")]
pub mod lang;
#[cfg(feature = "download")]
pub mod loader;
