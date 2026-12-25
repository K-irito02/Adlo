import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  collectScanFiles,
  parseCliArgs,
  SCAN_FILES,
  scanPattern,
  scanText,
  STALE_TERMS,
} from "./check-stale-terms.mjs";

describe("check-stale-terms", () => {
  it("flags every removed identifier in the denylist", () => {
    for (const { term } of STALE_TERMS) {
      const violations = scanText(`const x = ${term};`, "sample.ts");
      assert.ok(
        violations.some((violation) => violation.term === term),
        `${term} should be flagged`,
      );
    }
  });

  it("flags string keys as well as identifiers", () => {
    const violations = scanText(`persist("adl:browser.tabFolders", []);`, "sample.ts");
    assert.equal(violations[0].term, "adl:browser.tabFolders");
    assert.match(violations[0].hint, /bookmarkFolders/);
  });

  it("passes clean code through", () => {
    const violations = scanText(
      `const folders = state.browserBookmarkFolders; const entry: BookmarkEntry = { id, url, title };`,
      "sample.ts",
    );
    assert.deepEqual(violations, []);
  });

  it("honours the per-line opt-out", () => {
    const violations = scanText(`// old name was TabFolderState (stale-term-allow)`, "sample.ts");
    assert.deepEqual(violations, []);
  });

  it("reports the 1-based line number", () => {
    const violations = scanText(`line1\nline2\nconst y = BookmarkTabItem;`, "sample.ts");
    assert.equal(violations[0].line, 3);
  });

  it("catches removed open-method identifiers and old-flow copy", () => {
    assert.equal(scanText(`const x = "fileOpenMethod";`, "sample.ts")[0].term, "fileOpenMethod");
    assert.equal(
      scanText(`// follow the File open method` + ``, "sample.ts")[0].term,
      "File open method",
    );
    assert.equal(
      scanText(`- action=file：按「文件打开方式」处理`, "zh-CN/settings.ts")[0].term,
      "文件打开方式",
    );
    assert.equal(
      scanText(`expect(patch.file_open_method).toBeUndefined();`, "sample.ts")[0].term,
      "file_open_method",
    );
  });

  it("honours the per-line opt-out for negative assertions", () => {
    const violations = scanText(
      `expect(patch.fileOpenMethod).toBeUndefined(); // stale-term-allow: negative assertion`,
      "sample.ts",
    );
    assert.deepEqual(violations, []);
  });

  it("catches the retired divider-strip identifiers and stale state", () => {
    for (const sample of [
      "adl-divider-strip",
      "divider_strip_show",
      "useDividerStrip",
      "store.setState({ siblingWebviewNonce: bumpSiblingWebviewNonce() })",
      "sanitize_strip_bounds(&bounds)",
      "// removed divider strip builder",
    ]) {
      const violations = scanText(sample, "sample.rs");
      assert.ok(violations.length > 0, `${sample} should be flagged`);
    }
  });

  it("catches retired terminal host visibility identifiers and old copy", () => {
    for (const sample of [
      "import { setTerminalHostVisibility } from './terminalHostVisibility';",
      "// getTerminalHostVisibility is gone",
      "// 残留不可见键",
      "// 残留键",
    ]) {
      const violations = scanText(sample, "sample.ts");
      assert.ok(violations.length > 0, `${sample} should be flagged`);
    }
  });

  it("catches retired telemetry wording from the local default-on change", () => {
    for (const sample of [
      "// 本地测试构建按需开启自动遥测",
      "// 本地测试构建默认关闭自动遥测",
      "// local test builds allow opt-in",
      "// 本地测试构建 / dev 也默认不启动",
    ]) {
      const violations = scanText(sample, "sample.ts");
      assert.ok(violations.length > 0, `${sample} should be flagged`);
      assert.match(violations[0].hint, /ADR 0060/);
    }
  });

  it("catches retired terminal layout model identifiers and wording", () => {
    for (const sample of [
      "terminalReorderPanes(tabId, order)",
      "reorderPaneIds(panes, from, to)",
      "handleReorderPanes(from, to)",
      "const rect = layout.rects[pane.id];",
      "el.style.setProperty('--adl-term-col-0', '0.5')",
      "// 默认布局：equal + 旧式自动网格树",
      "// 恢复自动布局时按此顺序行主序排布",
    ]) {
      const violations = scanText(sample, "sample.ts");
      assert.ok(violations.length > 0, `${sample} should be flagged`);
    }
  });

  it("supports --grep for semantic-flip old phrasing sweeps", () => {
    const local = new RegExp("未列入.*追加");
    assert.equal(scanPattern("// 未列入的插件按登记表顺序追加。", "sample.ts", local).length, 1);
    assert.deepEqual(scanPattern("// 未列入的按默认顺序插入", "sample.ts", local), []);
    assert.deepEqual(
      scanPattern("// 未列入的插件按登记表顺序追加 (stale-term-allow)", "sample.ts", local),
      [],
    );
    assert.deepEqual(parseCliArgs(["--grep", "未列入.*追加"]), { grep: "未列入.*追加" });
    assert.deepEqual(parseCliArgs([]), { grep: null });
    assert.throws(() => parseCliArgs(["--grep"]), /requires a regex/);
    assert.throws(() => parseCliArgs(["--grep", "("]), /invalid --grep regex/);
    assert.throws(() => parseCliArgs(["--bogus"]), /unknown argument/);
  });

  it("scans root manifests and configs in addition to source trees", () => {
    assert.ok(SCAN_FILES.includes("adlo/src-tauri/Cargo.toml"));
    const relative = collectScanFiles().map((file) => file.relative);
    assert.ok(relative.includes("adlo/src-tauri/Cargo.toml"));
    assert.ok(relative.includes("adlo/frontend/vite.config.ts"));
    assert.ok(relative.includes("adlo/frontend/src/styles/index.css"));
    assert.ok(relative.includes("adlo/scripts/cdp-target.mjs"));
    assert.ok(!relative.some((file) => file.startsWith("docs/")));
  });
});
