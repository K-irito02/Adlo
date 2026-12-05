/**
 * 翻译内容脚本的纯函数部分。
 *
 * 内容脚本（`content.js`）不能 `import`，所以这三个函数在 `content.js` 的 IIFE 里
 * 逐字复制了一份；两处一致性由 `content.test.mjs` 的文本断言锁住，改一处必须改另一处。
 */

/**
 * 该标签的文本是否值得翻译。
 *
 * 只排除「不该动的标签」而不是白名单：正文常用标签太多，白名单会漏掉 `<article>`、
 * `<dd>` 等；脚本 / 样式 / 代码块 / 输入控件 / 矢量图则必须整体跳过。
 */
export function isTranslatableTag(tag) {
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
  ].includes(tag);
}

/**
 * 从候选文本节点里筛掉不该翻译的。
 *
 * 依赖节点的 `parentElement`：空白节点没有翻译价值；已标记翻译过的祖先、可编辑区域、
 * `translate="no"` 的子树都必须是原样。
 */
export function chunkNodes(nodes) {
  return nodes.filter((node) => {
    const text = (node.textContent ?? "").trim();
    if (!text) return false;
    if (node.parentElement?.hasAttribute("data-adl-translated")) return false;
    if (node.parentElement?.hasAttribute("contenteditable")) return false;
    if (node.parentElement?.getAttribute("translate") === "no") return false;
    return true;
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
