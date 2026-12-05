/**
 * 翻译内容脚本的纯函数部分。
 *
 * 内容脚本（`content.js`）不能 `import`，所以这几个函数在 `content.js` 的 IIFE 里
 * 逐字复制了一份；两处一致性由 `content.test.mjs` 的文本断言锁住，改一处必须改另一处。
 */

/**
 * 该标签的文本是否值得翻译。
 *
 * 只排除「不该动的标签」而不是白名单：正文常用标签太多，白名单会漏掉 `<article>`、
 * `<dd>` 等；脚本 / 样式 / 代码块 / 输入控件 / 矢量图则必须整体跳过。
 *
 * 先统一转大写再比对：HTML 元素的 `tagName` 是大写，但 SVG / MathML 元素（`svg`、
 * `text`、`foreignObject`）的 `tagName` 是小写，不归一化会让它们的排除逻辑失效。
 */
export function isTranslatableTag(tag) {
  const upper = String(tag).toUpperCase();
  return ![
    "SCRIPT",
    "STYLE",
    "NOSCRIPT",
    "CODE",
    "PRE",
    "TEXTAREA",
    "INPUT",
    "SVG",
    "CANVAS",
  ].includes(upper);
}

/**
 * 从 `el` 自身开始沿 `parentElement` 向上走（到 `document.body` 为止，不含 body），
 * 判断是否落在不该翻译的区域里。
 *
 * 必须走整条祖先链：`<div contenteditable><p>text</p></div>` 里文本节点的直接父元素
 * 只是 `<p>`，只看父元素会把用户正在输入的内容翻译掉，还原时还会覆盖用户的输入。
 *
 * 文本节点用它的父元素调用即可（父元素本身也在链上，行为与只看父元素兼容）。
 */
export function hasSkippedAncestor(el) {
  const stop = el.ownerDocument ? el.ownerDocument.body : null;
  let current = el;
  while (current && current !== stop) {
    if (!isTranslatableTag(current.tagName)) return true;
    if (current.hasAttribute("data-adl-translated")) return true;
    // contenteditable="false" 是显式关闭，其余取值（空串 / "true" / "plaintext-only"）都可编辑。
    const editable = current.getAttribute("contenteditable");
    if (editable !== null && editable !== "false") return true;
    if (current.getAttribute("translate") === "no") return true;
    current = current.parentElement;
  }
  return false;
}

/**
 * 从候选文本节点里筛掉不该翻译的。
 *
 * 依赖节点的 `parentElement`：空白节点没有翻译价值；已标记翻译过的节点、可编辑区域、
 * `translate="no"` 的子树、代码 / 脚本 / SVG 标签都必须是原样。
 */
export function chunkNodes(nodes) {
  return nodes.filter((node) => {
    const text = (node.textContent ?? "").trim();
    if (!text) return false;
    const parent = node.parentElement;
    if (!parent) return false;
    return !hasSkippedAncestor(parent);
  });
}

/**
 * 按「节点数」和「字符数」双上限切批。
 *
 * 单个节点超过字符预算时仍单独成批，否则它会卡住后续节点。
 */
export function splitIntoBatches(nodes, { maxNodes, maxChars }) {
  const batches = [];
  let current = [];
  let chars = 0;
  for (const node of nodes) {
    const size = (node.textContent ?? "").length;
    if (
      current.length >= maxNodes ||
      (chars + size > maxChars && current.length > 0)
    ) {
      batches.push(current);
      current = [];
      chars = 0;
    }
    current.push(node);
    chars += size;
  }
  if (current.length > 0) batches.push(current);
  return batches;
}
