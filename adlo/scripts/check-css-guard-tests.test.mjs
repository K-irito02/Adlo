import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { isCssGuardTest, scanCssGuardTest } from "./check-css-guard-tests.mjs";

const VALID = `// @vitest-environment node
import { describe, it } from "vitest";
import { readFileSync } from "node:fs";
import { ruleBody } from "./testing/cssRules";
const css = readFileSync(new URL("./x.css", import.meta.url), "utf-8");
describe("x", () => { it("has rule", () => { expect(ruleBody(css, ".x")).toContain("color"); }); });
`;

describe("check-css-guard-tests", () => {
  it("accepts a CSS guard test with environment and canonical extractor", () => {
    assert.equal(isCssGuardTest("adlo/frontend/src/styles/foo.test.ts"), true);
    assert.equal(
      isCssGuardTest("adlo/frontend/src/app/components/__tests__/Foo.css.test.ts"),
      true,
    );
    assert.deepEqual(scanCssGuardTest("adlo/frontend/src/styles/foo.test.ts", VALID), []);
  });

  it("flags a CSS-reading test missing the Vitest environment directive", () => {
    const text = VALID.replace(/^\/\/ @vitest-environment node\n/, "");
    const issues = scanCssGuardTest("adlo/frontend/src/styles/foo.test.ts", text);
    assert.ok(issues.some((issue) => /@vitest-environment/.test(issue.message)));
  });

  it("flags a CSS-reading test that does not import cssRules", () => {
    const text = VALID.replace(/import \{ ruleBody \} from "\.\/testing\/cssRules";\n/, "");
    const issues = scanCssGuardTest("adlo/frontend/src/styles/foo.test.ts", text);
    assert.ok(issues.some((issue) => /cssRules/.test(issue.message)));
  });

  it("flags local copies of canonical rule extractor helpers", () => {
    const text = VALID + `\nfunction findRuleGroups(css: string) { return []; }\n`;
    const issues = scanCssGuardTest("adlo/frontend/src/styles/foo.test.ts", text);
    assert.ok(issues.some((issue) => /duplicates canonical helper/.test(issue.message)));
  });

  it("flags local copies of the class-selector guard helper", () => {
    const text =
      VALID + `\nfunction listRulesUsingClass(css: string, cls: string) { return []; }\n`;
    const issues = scanCssGuardTest("adlo/frontend/src/styles/foo.test.ts", text);
    assert.ok(issues.some((issue) => /duplicates canonical helper/.test(issue.message)));
  });

  it("rejects vacuous raw attribute-selector negative assertions", () => {
    const text = VALID.replace(
      `expect(ruleBody(css, ".x")).toContain("color");`,
      `expect(css).not.toContain("[data-axis='horizontal']");`,
    );
    const issues = scanCssGuardTest("adlo/frontend/src/styles/foo.test.ts", text);
    assert.ok(issues.some((issue) => /negative selector assertion/.test(issue.message)));
  });

  it("accepts negative selector guards delegated to listRulesUsingClass", () => {
    const text = VALID.replace(
      `import { ruleBody } from "./testing/cssRules";`,
      `import { listRulesUsingClass, ruleBody } from "./testing/cssRules";`,
    ).replace(
      `expect(ruleBody(css, ".x")).toContain("color");`,
      `expect(listRulesUsingClass(css, "x")).toHaveLength(0);`,
    );
    assert.deepEqual(scanCssGuardTest("adlo/frontend/src/styles/foo.test.ts", text), []);
  });

  it("ignores non-CSS-reading tests and non-style tests", () => {
    assert.deepEqual(
      scanCssGuardTest(
        "adlo/frontend/src/styles/foo.test.ts",
        `// @vitest-environment node\nimport { it } from "vitest";`,
      ),
      [],
    );
    assert.deepEqual(
      scanCssGuardTest("adlo/frontend/src/app/foo.test.ts", `const css = readFileSync("x.css");`),
      [],
    );
  });
});
