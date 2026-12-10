import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { isUpstreamModification, isUpstreamSource } from "./check-vendored-pristine.mjs";

const CRATE = "adlo/crates/fxtranslate";
const OTHER_CRATE = "adlo/crates/some-upstream";

// 这些用例锁住 check-vendored-pristine 的两条语义：
//   1. 首次引入 vendored crate（全部源码相对 base 是 A/新增）不算违规；
//   2. 之后改了上游源码的**内容**必须报违规。
//
// 2026-12-06 实测踩过坑：第一版用 `git diff --name-status`（含 A），
// 于是把 vendored crate 首次入库的全部 .hpp/.rs 当成「被改动」误报。

test("first import reports no violations (added files are not modifications)", () => {
  // 首次引入：全部是 A。
  const statuses = ["A", "A", "A", "A"];
  assert.equal(statuses.some(isUpstreamModification), false);
});

test("editing an upstream source file reports a violation", () => {
  assert.equal(isUpstreamModification("M"), true);
});

test("adding a new file next to upstream sources is not a modification", () => {
  assert.equal(isUpstreamModification("A"), false);
});

test("deleting an upstream file is not flagged as content modification", () => {
  // 删除由 review 判断（可能是清理打包残留），不属于「改了原文」。
  assert.equal(isUpstreamModification("D"), false);
});

test("upstream source extensions are recognised", () => {
  for (const file of ["src/weights.rs", "src/shim.cpp", "vendor/x.h", "vendor/y.hpp"]) {
    assert.equal(isUpstreamSource(file, CRATE), true, `${file} 应视为上游源码`);
  }
});

test("downstream adaptation files are allowed", () => {
  // 这些是我们必须改的（lints / features / 来源记录），不算改上游源码。
  for (const file of ["Cargo.toml", "VENDORED.md", "Cargo.lock", ".cargo-ok"]) {
    assert.equal(isUpstreamSource(file), false, `${file} 应被允许`);
  }
});

test("fxtranslate keeps its Cargo.toml downstream adaptations (patch 4 + auto* flags)", () => {
  // 整体覆盖上游 tarball 时最容易漏掉的就是 Cargo.toml 里的下游适配。丢掉
  // linker_messages 会让 dev 构建重新冒出 MSVC 链接噪声；丢掉 auto*=false 会让
  // cargo clippy --all-targets 拉进上游 examples/tests 而编译失败。
  const cargo = readFileSync(new URL("../crates/fxtranslate/Cargo.toml", import.meta.url), "utf8");
  assert.match(cargo, /linker_messages\s*=\s*"allow"/);
  for (const flag of ["autolib", "autobins", "autoexamples", "autotests", "autobenches"]) {
    assert.match(cargo, new RegExp(`${flag}\\s*=\\s*false`), `缺少 ${flag} = false`);
  }
});

test("patch files are only allowed in their registered crate", () => {
  // 补丁 3 的文件（见 crates/fxtranslate/VENDORED.md）只对登记过的 crate 放行；
  // 其它 vendored crate 里的同名上游文件仍必须逐字可比。
  for (const file of ["src/gemm.rs", "src/lib.rs"]) {
    assert.equal(isUpstreamSource(file, CRATE), false, `${CRATE}/${file} 应被允许`);
    assert.equal(isUpstreamSource(file, OTHER_CRATE), true, `${OTHER_CRATE}/${file} 不应被豁免`);
    assert.equal(isUpstreamSource(file), true, `${file} 不传 crate 时不应被豁免`);
  }
});
