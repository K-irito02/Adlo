#!/usr/bin/env node
/**
 * 第三方接入演练的自检（08b）：只依赖规范 + SDK，不启动宿主。
 *
 * 覆盖三点：
 * 1. 本目录的 `adlo-plugin.json` 能被 SDK 的 `validateManifest` 接受；
 * 2. 面板脚本只通过总线 API 取宿主能力，不手写 postMessage 协议、不越权
 *    （`fetch`/`eval`/`localStorage`/`indexedDB`/`chrome.*`）；
 * 3. 清单声明的文件都存在，内容脚本只操作页面 DOM。
 *
 * 用法：`node packages/plugin-sdk/examples/local-page-notes/check.mjs`
 */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";

import { validateManifest } from "../../src/index.ts";

const here = path.dirname(fileURLToPath(import.meta.url));
const read = (relative) => fs.readFileSync(path.join(here, relative), "utf8");

/** 面板脚本禁用的越权面：宿主能力只能经总线，不直连存储/网络/宿主对象。 */
const FORBIDDEN_IN_PANEL = [
  { pattern: /localStorage/, why: "插件读不到宿主 localStorage" },
  { pattern: /indexedDB/, why: "插件读不到宿主 IndexedDB" },
  { pattern: /\bfetch\s*\(/, why: "沙箱文档禁止 connect，能力只能走总线" },
  { pattern: /\beval\s*\(/, why: "插件不能在运行时执行动态代码" },
  { pattern: /window\.__TAURI_INTERNALS__/, why: "子 WebView 没有 Tauri IPC" },
  { pattern: /document\.cookie/, why: "插件拿不到宿主 Cookie" },
  { pattern: /postMessage\s*\(/, why: "总线协议应由 SDK 封装，不手写" },
];

function main() {
  const manifest = JSON.parse(read("adlo-plugin.json"));
  const validation = validateManifest(manifest);
  assert.equal(validation.ok, true, validation.error?.message);

  // 清单声明的文件必须真实存在（宿主安装时同样会校验）。
  const declared = [
    manifest.entry.panel,
    ...manifest.capabilities.flatMap((capability) =>
      capability.id === "browser.contentScript"
        ? [capability.js, capability.css].filter(Boolean)
        : [],
    ),
    manifest.icon,
  ].filter(Boolean);
  for (const relative of declared) {
    assert.ok(
      fs.existsSync(path.join(here, relative)),
      `清单声明的文件不存在：${relative}`,
    );
  }

  const panel = read("panel/panel.js");
  for (const { pattern, why } of FORBIDDEN_IN_PANEL) {
    assert.ok(!pattern.test(panel), `面板脚本不应出现 ${pattern}（${why}）`);
  }
  assert.match(
    panel,
    /plugin\.storage\.(get|set|delete)/,
    "面板应通过总线读写插件存储",
  );
  assert.match(panel, /hostInfo\(/, "面板应能读宿主信息");

  const content = read("content.js");
  assert.match(content, /document\./, "内容脚本只应操作页面 DOM");
  for (const { pattern, why } of FORBIDDEN_IN_PANEL) {
    assert.ok(!pattern.test(content), `内容脚本不应出现 ${pattern}（${why}）`);
  }

  console.log(
    `[example] OK — ${manifest.id} v${manifest.version}：清单合法、${declared.length} 个声明文件存在、面板与内容脚本无越权面`,
  );
}

main();
