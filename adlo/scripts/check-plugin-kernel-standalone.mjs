#!/usr/bin/env node
/**
 * 内核独立构建校验（08b）。
 *
 * 目的：验证 `adl-plugin`（连同它的本地依赖 `adl-errors`）能**脱离 Adlo
 * workspace** 独立构建，第三方宿主复用内核时不必拉入 Adlo 应用代码。
 *
 * 做法：把两个 crate 复制到临时目录，写一个最小 `Cargo.toml`（只保留 path 依赖与
 * 外部 crate），然后 `cargo check` 一个只 `use adl_plugin::...` 的示例库。
 *
 * 两种模式：
 * - `--static`（默认，秒级）：只读 Cargo.toml，断言两个 crate 没有 `.workspace = true`
 *   继承、没有逃出 `adlo/crates/` 的 path 依赖。这一条足以拦住最常见的回归。
 * - `--build`：真正在空 workspace 里编译一次（冷构建，几十秒），用于发布前验收。
 *
 * 之所以不用 `cargo publish --dry-run`：本仓未发布阶段不引入发布配置，
 * 而「能否独立构建」的核心风险正是 workspace 继承（`.workspace = true`）与
 * 隐藏的应用内依赖，本脚本正好只验这两点。
 *
 * 用法：`node adlo/scripts/check-plugin-kernel-standalone.mjs [--static|--build]`
 * （`--static` 已挂入 check:repo；`--build` 见 `pnpm run check:plugin-kernel:build`）
 */
import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, "..", "..");
const pluginDir = path.join(repoRoot, "adlo/crates/plugin");
const errorsDir = path.join(repoRoot, "adlo/crates/errors");

function hasCargo() {
  const probe = spawnSync("cargo", ["--version"], { encoding: "utf8" });
  return probe.status === 0;
}

/** 静态检查：没有 workspace 继承、path 依赖不越出 `adlo/crates/`、关键元数据齐全。 */
export function checkStatic(crateDirs = { plugin: pluginDir, errors: errorsDir }) {
  const problems = [];
  for (const [label, dir] of [
    ["adl-plugin", crateDirs.plugin],
    ["adl-errors", crateDirs.errors],
  ]) {
    const manifestPath = path.join(dir, "Cargo.toml");
    const text = fs.readFileSync(manifestPath, "utf8");
    // 只看配置行：注释里解释「为什么不用 .workspace」不应被当成违规。
    const graph = text
      .split(/\r?\n/)
      .filter((line) => !line.trim().startsWith("#"))
      .join("\n");

    if (/\.workspace\s*=\s*true/.test(graph)) {
      problems.push(
        `${label}: Cargo.toml 仍使用 \`.workspace = true\` —— 脱离 Adlo workspace 后无法解析`,
      );
    }
    if (!/^\s*license\s*=/m.test(graph) || !/^\s*description\s*=/m.test(graph)) {
      problems.push(`${label}: Cargo.toml 缺少 license / description（独立分发所需的元数据）`);
    }

    // 依赖区里的 path 依赖只能落在 adlo/crates/ 内；出现别处说明内核混入了应用代码。
    // （`[lib] path` 是 crate 自身源码路径，与依赖无关，必须在切段之后再看。）
    const dependencyBlock = graph.split(/^\[dependencies\]\s*$/m)[1]?.split(/^\[/m)[0] ?? "";
    for (const match of dependencyBlock.matchAll(/path\s*=\s*"([^"]+)"/g)) {
      const resolved = path.resolve(dir, match[1]);
      const relative = path.relative(path.join(repoRoot, "adlo/crates"), resolved);
      if (relative.startsWith("..") || path.isAbsolute(relative)) {
        problems.push(`${label}: path 依赖 ${match[1]} 落在 adlo/crates 之外`);
      }
    }

    // 每个依赖都要显式版本（独立构建时没有 workspace 清单兜底）。
    // 形式一：`name = "1"`；形式二：`name = { version = "...", ... }`。
    for (const line of dependencyBlock.split(/\r?\n/)) {
      const trimmed = line.trim();
      if (!trimmed || trimmed.startsWith("#")) {
        continue;
      }
      const declaresVersion =
        /^[A-Za-z0-9_-]+\s*=\s*"[^"]*"/.test(trimmed) || /\bversion\s*=/.test(trimmed);
      if (!declaresVersion) {
        problems.push(`${label}: 依赖 "${trimmed}" 未声明版本（独立构建不可继承 workspace）`);
      }
    }
  }
  return problems;
}

/** 递归复制目录（跳过构建产物）。 */
function copyTree(from, to) {
  fs.mkdirSync(to, { recursive: true });
  for (const entry of fs.readdirSync(from, { withFileTypes: true })) {
    if (entry.name === "target" || entry.name === "node_modules") {
      continue;
    }
    const source = path.join(from, entry.name);
    const target = path.join(to, entry.name);
    if (entry.isDirectory()) {
      copyTree(source, target);
    } else {
      fs.copyFileSync(source, target);
    }
  }
}

export function main(argv = process.argv.slice(2)) {
  const problems = checkStatic();
  if (problems.length > 0) {
    console.error("[kernel-standalone] FAILED (static):");
    for (const problem of problems) {
      console.error(`  - ${problem}`);
    }
    process.exit(1);
  }

  if (!argv.includes("--build")) {
    console.log(
      "[kernel-standalone] OK (static) — 两个 crate 无 workspace 继承、无跨出 adlo/crates 的 path 依赖、依赖均带显式版本",
    );
    return;
  }

  if (!hasCargo()) {
    console.log("[kernel-standalone] SKIP build — cargo 不可用");
    return;
  }

  const temp = fs.mkdtempSync(path.join(os.tmpdir(), "adl-kernel-standalone-"));
  try {
    copyTree(pluginDir, path.join(temp, "crates/plugin"));
    copyTree(errorsDir, path.join(temp, "crates/errors"));

    // 独立 workspace：没有 [workspace.dependencies]，所以 crate 内的每个依赖都必须
    // 自带版本——这正是要验证的点。
    fs.writeFileSync(
      path.join(temp, "Cargo.toml"),
      [
        "[workspace]",
        'resolver = "2"',
        'members = ["crates/errors", "crates/plugin", "consumer"]',
        "",
      ].join("\n"),
    );

    // 最小消费者：只依赖内核，不依赖 Adlo 应用。
    const consumer = path.join(temp, "consumer");
    fs.mkdirSync(path.join(consumer, "src"), { recursive: true });
    fs.writeFileSync(
      path.join(consumer, "Cargo.toml"),
      [
        "[package]",
        'name = "consumer"',
        'version = "0.0.0"',
        'edition = "2024"',
        "",
        "[dependencies]",
        'adl-plugin = { path = "../crates/plugin" }',
        "",
      ].join("\n"),
    );
    fs.writeFileSync(
      path.join(consumer, "src/lib.rs"),
      [
        "//! 第三方宿主视角：只用内核的公开 API。",
        "use adl_plugin::{CapabilityId, DomainId, DomainRegistry, Manifest, PluginId, PluginStatus};",
        "",
        "pub fn probe(status: PluginStatus) -> (&'static str, bool) {",
        '    (status.as_str(), CapabilityId::PanelUi.as_str() == "panel.ui")',
        "}",
        "",
        "pub fn domain_available(domains: &DomainRegistry) -> bool {",
        "    DomainId::parse(DomainId::BROWSER)",
        "        .map(|id| domains.is_enabled(&id))",
        "        .unwrap_or(false)",
        "}",
        "",
        "pub fn manifest_spec() -> &'static str {",
        "    adl_plugin::SUPPORTED_SPEC",
        "}",
        "",
        "pub fn _unused(_: Option<PluginId>, _: Option<Manifest>) {}",
        "",
      ].join("\n"),
    );

    execFileSync("cargo", ["check", "--manifest-path", path.join(temp, "Cargo.toml")], {
      stdio: "pipe",
      encoding: "utf8",
    });

    console.log(
      "[kernel-standalone] OK — adl-plugin + adl-errors 在空 workspace 中独立构建，且第三方消费者只依赖内核即可编译",
    );
  } catch (error) {
    const stdout = error?.stdout?.toString?.() ?? "";
    const stderr = error?.stderr?.toString?.() ?? "";
    console.error("[kernel-standalone] FAILED");
    if (stdout) console.error(stdout);
    if (stderr) console.error(stderr);
    process.exit(1);
  } finally {
    fs.rmSync(temp, { recursive: true, force: true });
  }
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}
