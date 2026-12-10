import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("../..", import.meta.url));
const FRONTEND = fileURLToPath(new URL("../frontend/", import.meta.url));

/** 已安装的 Prettier 版本；未安装时返回 null（CI 只装 adlo，不装仓库根的钩子依赖）。 */
function installedVersion(baseDir) {
  const pkgPath = `${baseDir}node_modules/prettier/package.json`;
  if (!existsSync(pkgPath)) return null;
  return JSON.parse(readFileSync(pkgPath, "utf8")).version;
}

/** 根 package.json 声明的版本，作为根目录未安装时的比对基准。 */
function declaredRootVersion() {
  const pkg = JSON.parse(readFileSync(`${ROOT}package.json`, "utf8"));
  return pkg.devDependencies?.prettier ?? null;
}

const normalize = (value) => String(value).replace(/^[\^~=]/, "");

test("root and frontend resolve the same Prettier version", () => {
  // pre-commit 的 lint-staged 用根 Prettier，check:changed / eslint 用前端 Prettier。
  // 两个版本一旦漂移，hook 与门禁会互相改写同一文件（2026-11-23 实测）。
  const frontend = installedVersion(FRONTEND);
  assert.ok(frontend, `prettier is not installed at ${FRONTEND}node_modules/prettier`);
  const root = installedVersion(ROOT) ?? declaredRootVersion();
  assert.ok(root, "root package.json does not declare prettier");
  assert.equal(
    normalize(root),
    normalize(frontend),
    "align package.json prettier versions (root vs adlo/frontend)",
  );
});
