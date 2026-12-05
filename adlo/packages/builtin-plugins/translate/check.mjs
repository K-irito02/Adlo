#!/usr/bin/env node
/**
 * 内置翻译插件的目录自检：只依赖规范 + SDK，不启动宿主。
 *
 * 覆盖三点：
 * 1. 本目录的 `adlo-plugin.json` 能被 SDK 的 `validateManifest` 接受；
 * 2. 清单声明的面板、图标文件真实存在（`content.js` 由后续任务交付，这里只
 *    确认清单仍声明了它，暂不要求落盘）；
 * 3. `assets/icon.svg` 体积不超过 64 KB。
 *
 * 用法：`node adlo/packages/builtin-plugins/translate/check.mjs`
 */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";

import { validateManifest } from "../../plugin-sdk/src/index.ts";

const here = path.dirname(fileURLToPath(import.meta.url));
const read = (relative) => fs.readFileSync(path.join(here, relative), "utf8");
const exists = (relative) => fs.existsSync(path.join(here, relative));

/** 图标体积上限：64 KB。 */
const ICON_MAX_BYTES = 64 * 1024;

function main() {
  const manifest = JSON.parse(read("adlo-plugin.json"));
  const validation = validateManifest(manifest);
  assert.equal(validation.ok, true, validation.error?.message);

  // 清单声明的文件必须真实存在（宿主安装时同样会校验）。
  const declared = [manifest.entry.panel, manifest.icon].filter(Boolean);
  for (const relative of declared) {
    assert.ok(exists(relative), `清单声明的文件不存在：${relative}`);
  }

  // 内容脚本由后续任务交付；本任务只保证清单仍声明了 browser.contentScript 的 js，
  // 因此这里不校验 content.js 是否落盘。
  const contentScript = manifest.capabilities.find(
    (capability) => capability.id === "browser.contentScript",
  );
  assert.ok(contentScript?.js, "清单应声明 browser.contentScript 的 js");
  if (!exists(contentScript.js)) {
    console.log(`[translate] 提示：${contentScript.js} 尚未创建（后续任务交付）`);
  }

  const iconBytes = fs.statSync(path.join(here, manifest.icon)).size;
  assert.ok(
    iconBytes <= ICON_MAX_BYTES,
    `图标体积 ${iconBytes} 字节超过 64 KB 上限`,
  );

  console.log(
    `[translate] OK — ${manifest.id} v${manifest.version}：清单合法、${declared.length} 个声明文件存在、图标 ${iconBytes} 字节`,
  );
}

main();
