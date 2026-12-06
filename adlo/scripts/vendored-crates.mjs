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
const VENDORED_CRATES = ["adlo/crates/fxtranslate"];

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
