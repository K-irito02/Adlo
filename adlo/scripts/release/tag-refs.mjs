/**
 * `git ls-remote` 的 tag 输出解析（纯函数，便于单测）。
 *
 * 注解 tag 在远端是两个 ref：`refs/tags/<tag>`（tag 对象）与 `refs/tags/<tag>^{}`（peeled
 * 提交）。只有 peeled 那一行是提交 SHA。`ls-remote` 只返回被 pattern 命中的 ref，
 * 所以查询必须同时显式请求 `^{}` —— 只给 `refs/tags/<tag>` 时 git 不返回 peeled 行，
 * 调用方就会把 tag 对象 SHA 当成「指向别的提交」（2026-12-02 发版实测）。
 */

/** 从 ls-remote 输出里挑出 `<tag>` 的提交 SHA 与是否为注解 tag。 */
export function resolveTagRefs(tag, output) {
  const lines = String(output ?? "")
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);
  const shaFor = (suffix) => {
    const line = lines.find((candidate) => candidate.endsWith(`refs/tags/${tag}${suffix}`));
    return line ? line.split(/\s+/)[0] : null;
  };
  const peeled = shaFor("^{}");
  return { sha: peeled ?? shaFor(""), annotated: Boolean(peeled) };
}

/** `ls-remote` 参数：显式请求 tag 本身与它的 peeled ref。 */
export function tagRefArgs(tag) {
  return [`refs/tags/${tag}`, `refs/tags/${tag}^{}`];
}
