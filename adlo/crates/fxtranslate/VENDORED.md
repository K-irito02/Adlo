# Vendored: fxtranslate 0.5.0 (本地补丁分支)

上游：<https://github.com/gregtatum/translations>（crate: <https://crates.io/crates/fxtranslate>）
许可证：**MPL-2.0**（见 `LICENSE`；未改动许可声明）。

## 为什么 fork

上游 0.5.0 在 **Windows / MSVC** 上有两个真实缺陷，两者都会让 SIMD 内核**静默失效**
退回标量路径——没有报错，只是慢 6.5 倍（实测 17.8 ms/句 → 115.3 ms/句）。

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

## 同步上游的做法

1. 从 crates.io 下载新版 tarball，解包后整体覆盖本目录
2. **重新应用上面两处补丁**（用 `grep -n "arch:AVX2" build.rs` 与
   `grep -n "_aligned_malloc" src/gemmology_shim.cpp` 确认）
3. 跑 `cargo test -p adl-translate`（含 parity / 基准门禁）
4. 升级前先看上游是否已修复这两个问题——已修则删除对应补丁并在本文件记录版本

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
