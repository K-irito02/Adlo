# Vendored: fxtranslate 0.5.0 (本地补丁分支)

上游：<https://github.com/gregtatum/translations>（crate: <https://crates.io/crates/fxtranslate>）
许可证：**MPL-2.0**（见 `LICENSE`；未改动许可声明）。

## 为什么 fork

上游 0.5.0 在 **Windows / MSVC** 上有两个真实的 SIMD 缺陷，两者都会让 SIMD 内核
**静默失效**退回标量路径——没有报错，只是慢 6.5 倍（实测 17.8 ms/句 → 115.3 ms/句）。
另有两处下游适配（运行时 CPU 门禁、链接噪声），见补丁 3–4。

### 补丁 1 — `build.rs`：GCC 语法传给 MSVC

上游把 GCC 的 `-mavx2` 直接交给 `cl.exe`。`cl` 只回一句
`warning D9002: 未知选项 "-mavx2"`，然后**继续按默认 SSE2 目标编译**。

改动：按 `CARGO_CFG_TARGET_ENV` 选择标志，MSVC 用 `/arch:AVX2`：

```rust
let flag = if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
    "/arch:AVX2"
} else {
    "-mavx2"
};
```

### 补丁 2 — `src/gemmology_shim.cpp`：`std::aligned_alloc` 在 MSVC 不存在

`std::aligned_alloc` 是 C11 可选设施，MS STL 不提供，编译直接失败：

```
error C2039: "aligned_alloc": 不是 "std" 的成员
```

`build.rs` 的 `try_compile` 会**吞掉**这个失败并退回标量内核。

改动：MSVC 下改用 `_aligned_malloc` / `_aligned_free`，其余平台保持
`std::aligned_alloc` / `std::free`。新增 `aligned_free()` 与分配函数配对，
5 处 `std::free` 改为 `aligned_free`。

### 补丁 3 — `src/gemm.rs` + `src/lib.rs`：运行时 CPU 门禁

SIMD 内核以 `/arch:AVX2`（x86_64）/ `-march=armv8.4-a+i8mm`（aarch64）编译，
上游没有运行时 CPUID 分发。在没有 AVX2（或 i8mm）的 CPU 上执行 shim 是非法
指令，会直接杀死宿主进程。

改动：`gemm::cpu_supports_kernel()` 用 `std::is_x86_feature_detected!("avx2")` /
`is_aarch64_feature_detected!("i8mm")` 做运行时判断；`PreparedB::new` 不支持时
返回 `None`，`weights::affine` 因而保留原始权重走纯 Rust 标量内核。`backend()` /
`prepared_bytes()` / `gemm_threads()` 同样先过门禁，避免在旧 CPU 上触碰 shim；
`backend()` 在旧 CPU 上仍返回编译进二进制的内核名（不执行 shim），供构建期门禁
识别。`lib.rs` 新增 `gemm_backend()`（编译内核）与 `gemm_available()`（运行期
可用性），宿主用后者决定 `/translate/status` 的 `simdBackend`（`"scalar"` 即兼容模式）。

### 补丁 4 — `Cargo.toml`：MSVC cdylib 链接噪声

`crate-type = ["rlib", "cdylib"]` 的 DLL 在 MSVC 下链接时，`link.exe` 会把
「正在创建库 `fxtranslate.dll.lib` 和对象 `fxtranslate.dll.exp`」写到 stdout，
rustc 的 `linker_messages` lint 默认 warn，于是在全量重编/重链接该 cdylib 的构建里
会出现一条 `warning: linker stdout: …`。这是纯噪声，不影响产物。改动：`[lints.rust]` 增加
`linker_messages = "allow"`（与仓库 `src-tauri` / `adl-server` 的同名 allow 一致），
只在 Cargo.toml 豁免、不动上游 `src/`。

复核方法：`cargo build -p fxtranslate -v` 查看 rustc 命令行含 `--allow=linker_messages`；
或跑一次 `dev:tauri` 确认构建日志不再出现该 warning。

### 补丁 5 — `Cargo.toml`：删除上游显式 `[[test]]` / `[[example]]` 目标

crates.io 发布的清单除了 `autotests = false` 之外，还**显式列出**了 10 个 `[[test]]`
与 4 个 `[[example]]`。`autotests` 只关掉自动发现，对这些显式目标无效，于是
`cargo clippy --workspace --all-targets` 仍会编译上游 tests/examples：`tests/packaging.rs`
依赖未启用的 `net` / `download` feature（`E0432: unresolved import fxtranslate::cache`），
examples 又触发 clippy 1.97 的新 lint（`disallowed_names`）。这正是本文件「只编译 lib」
意图的反例。

改动：删除全部 `[[test]]` / `[[example]]` 块，让 `--all-targets` 只覆盖 lib 与 cdylib。
正确性仍由 `crates/translate` 的 parity / 基准门禁保证（见文末）。

复核：`cargo clippy -p fxtranslate --all-targets -- -D warnings` 应通过，且
`cargo test -p fxtranslate` 报告 0 个测试目标。

## 同步上游的做法

1. 从 crates.io 下载新版 tarball，解包后整体覆盖本目录
2. **重新应用上面五处补丁**（用 `grep -n "arch:AVX2" build.rs`、
   `grep -n "_aligned_malloc" src/gemmology_shim.cpp`、
   `grep -n "cpu_supports_kernel" src/gemm.rs`、
   `grep -n "gemm_available" src/lib.rs`、
   `grep -n "linker_messages" Cargo.toml` 确认）
3. 确认 `Cargo.toml` 仍保留 `autolib = false` / `autobins = false` / `autoexamples = false` /
   `autotests = false` / `autobenches = false`，**并删除全部 `[[test]]` / `[[example]]` 块**
   （`autotests` 管不住显式目标；保留它们会让下游 `cargo clippy --all-targets` 编译失败）
4. 跑 `cargo test -p adl-translate`（含 parity / 基准门禁）
5. 升级前先看上游是否已修复这些问题——已修则删除对应补丁并在本文件记录版本

## 门禁

CI / 本地发布构建**必须**设 `FXTRANSLATE_REQUIRE_SIMD=1`。该变量让 `build.rs`
在 SIMD 内核编译失败时**硬报错**，而不是静默退回标量。这是唯一能防止
「又悄悄变慢 6.5 倍」的机制。

`crates/translate` 里有一条基准断言（en→zh 单句 < 50 ms）作为第二道防线。

## 模型分发

上游 README 明确要求**不要**把 Mozilla 的 CDN 当作下游依赖：

> That hosting is provisioned for Firefox, not for third-party traffic, and neither
> the endpoints nor the availability of any particular model are a stable contract
> for downstream projects.

本仓库的模型下载走自己的 `crates/translate` 分发层（见该 crate 文档），
不复用上游的 `net` feature 去抓 Mozilla 的 Remote Settings。
