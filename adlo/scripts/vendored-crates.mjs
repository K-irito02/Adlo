/**
 * Vendored 第三方源码边界（仓库检查共用）。
 *
 * `crates/` 下有两类 crate：我们自己写的第一方代码，和为了打补丁而整体
 * 拷进来的上游源码。后者必须保持与上游「逐字可比」——否则升级时无法
 * 直接用新版覆盖，diff 里也分不清哪是我们的改动、哪是上游原文。
 *
 * 因此**面向第一方代码的写作规范不适用于 vendored crate**：
 *
 * - `check-comment-claims`（注释里不许有无法证明的绝对断言）——上游英文注释把
 *   绝对化措辞当常规用语，逐条改写会让 fork 不可同步。 claim-allow: 说明豁免理由，非代码行为断言
 * - 未来其它「校验我们自己怎么写代码」的门禁同理。
 *
 * 这不等于免除审查：vendored 代码的许可与来源由各自的 `VENDORED.md` 记录，
 * 它引入的改动（补丁）本身仍走正常评审。边界只回答「这条规则是否针对我们写的代码」。
 *
 * 新增 vendored crate 时在这里登记，并在该目录写 `VENDORED.md` 说明来源与补丁。
 */

/** 仓库内 vendored crate 的目录（相对仓库根，正斜杠）。 */
const VENDORED_CRATES = ["adlo/crates/fxtranslate", "adlo/crates/rust-pty"];

/**
 * vendored crate 对应的 Cargo 包名（供 `cargo clippy --exclude` 使用）。
 *
 * 这些 crate 是**整体拷贝进来的上游源码**：它们自带的 `examples/` 与 `tests/`
 * 依赖上游仓库布局和未默认启用的 feature，作为下游依赖时 `--all-targets`
 * 编译不过。我们不能改它们（否则无法再用新版整体覆盖），因此
 * 质量门禁在 workspace 级运行时把它们的 target 排除在外。
 *
 * 覆盖它们正确性的是本仓库自己写的测试（如 `crates/translate/tests/real_model.rs`）。
 */
const VENDORED_PACKAGES = ["fxtranslate"];

// `crates/rust-pty` 也是 vendored（见其 VENDORED.md），但它是 `[patch.crates-io]`
// 的**非 workspace 成员**路径依赖（`cargo metadata` 的 `workspace_members` 不含它）：
// 非成员本来就不会被 `--workspace --all-targets` 选中。登记成 vendored 包后，
// workspace 级 clippy 只会多一条 `excluded package(s) … not found in workspace` 告警，
// 而按 crate 运行时 `clippyArgs` 会把 `-p rust-pty` 一并跳过（丢掉当下可用的 lint），
// 故不登记。

/**
 * True for a path inside a vendored third-party crate.
 *
 * 匹配目录本身及其下任意文件；用 `/` 前缀比较，避免 `fxtranslate-foo`
 * 这类同前缀兄弟目录被误判。
 */
export function isVendoredCratePath(relativePath) {
  const normalized = String(relativePath).replace(/\\/g, "/");
  return VENDORED_CRATES.some(
    (crate) => normalized === crate || normalized.startsWith(`${crate}/`),
  );
}

/** 供测试与其它脚本读取当前登记的 vendored crate 列表。 */
export function vendoredCrates() {
  return [...VENDORED_CRATES];
}

/** 供质量门禁 `cargo clippy --exclude` 使用的包名列表。 */
export function vendoredPackages() {
  return [...VENDORED_PACKAGES];
}
