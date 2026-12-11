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
 * 按「条目数」和「字符数」双上限切批。
 *
 * 默认按 `textContent` 计量；翻译工作项（`{ text }`）传入 `sizeOf` 即可复用同一套
 * 切批逻辑。单个条目超过字符预算时仍单独成批，否则它会卡住后续条目。
 */
export function splitIntoBatches(items, { maxNodes, maxChars, sizeOf }) {
  const measure = sizeOf || ((item) => (item.textContent ?? "").length);
  const batches = [];
  let current = [];
  let chars = 0;
  for (const item of items) {
    const size = measure(item);
    if (
      current.length >= maxNodes ||
      (chars + size > maxChars && current.length > 0)
    ) {
      batches.push(current);
      current = [];
      chars = 0;
    }
    current.push(item);
    chars += size;
  }
  if (current.length > 0) batches.push(current);
  return batches;
}

/**
 * 把一段超长文本切成不超过 `maxChars` 的连续片段；按顺序拼回等于原文。
 *
 * 先找句末标点，其次空白，最后才按字符硬切，避免把一句话拦腰截断；切片端点
 * 避开 UTF-16 代理对的一半，防止把 emoji 切成两个孤立代理码元。
 */
export function splitTextIntoChunks(text, maxChars) {
  const limit = Math.max(1, Math.floor(maxChars));
  const chunks = [];
  let start = 0;
  while (start < text.length) {
    let end = Math.min(start + limit, text.length);
    if (end < text.length) {
      const floor = start + Math.max(1, Math.floor(limit / 2));
      let cut = -1;
      for (let i = end; i > floor; i -= 1) {
        if (".!?。！？；;".includes(text[i - 1])) {
          cut = i;
          break;
        }
      }
      if (cut < 0) {
        for (let i = end; i > floor; i -= 1) {
          const ch = text[i - 1];
          if (ch === "\n" || ch === " " || ch === "\t") {
            cut = i;
            break;
          }
        }
      }
      if (cut > start) end = cut;
      const code = text.charCodeAt(end - 1);
      if (code >= 0xd800 && code <= 0xdbff) end -= 1;
      if (end <= start) end = Math.min(start + limit, text.length);
    }
    chunks.push(text.slice(start, end));
    start = end;
  }
  return chunks;
}

/** 单个文本节点的切片上限（字符数）：远低于宿主 8000 字符的单段上限。 */
export const MAX_CHUNK_CHARS = 400;

/** 已翻译标记属性（与 `content.js` 的 `MARK` 同值）。 */
const MARK = "data-adl-translated";

/** 段落是否已含汉字：含中英混排的整段原样保留，不送进单向模型。 */
export function containsHan(text) {
  // 内置模型只有 en→zh-Hans 单向：英文源词表不含汉字，已是中文的段落会被切成
  // <0xNN> byte piece，模型把它们复制到译文后就成了可见的字面量。
  return /[\u3400-\u4DBF\u4E00-\u9FFF\uF900-\uFAFF]/.test(text);
}

/**
 * 把待翻译文本节点展开成工作项：短节点整条翻译；长节点按 `MAX_CHUNK_CHARS`
 * 切片，切片按顺序送回同一个节点（流式回填）。
 *
 * `states` 只记录被切片的节点：`original` 在收集时快照，后续切片应用时用
 * `translated + original.slice(consumed)` 拼回「已译部分 + 未处理原文」。
 */
export function buildWorkItems(nodes) {
  const items = [];
  const states = new Map();
  for (const node of nodes) {
    const text = node.textContent ?? "";
    // 纯空白节点没有翻译价值；端侧 API 对空串的容错不可依赖，直接跳过。
    if (!text.trim()) continue;
    if (containsHan(text)) continue;
    if (text.length <= MAX_CHUNK_CHARS) {
      items.push({ node, text, kind: "whole" });
      continue;
    }
    states.set(node, { original: text, consumed: 0, translated: "" });
    for (const chunk of splitTextIntoChunks(text, MAX_CHUNK_CHARS)) {
      items.push({ node, text: chunk, kind: "chunk" });
    }
  }
  return { items, states };
}

/** 把一个切片的译文写回节点：已译部分 + 尚未处理的原文。 */
export function applyChunkItem(item, out, states) {
  const state = states.get(item.node);
  if (!state) return;
  // 纯空白切片的译文为空：保留原文，避免把原文吞掉。
  state.translated += typeof out === "string" && out.trim() ? out : item.text;
  state.consumed += item.text.length;
  if (item.node.__adlOriginal === undefined) {
    item.node.__adlOriginal = state.original;
  }
  // 已翻译部分 + 尚未处理的原文：边翻边替换，页面不会先空后长。
  item.node.textContent = state.translated + state.original.slice(state.consumed);
  item.node.parentElement?.setAttribute(MARK, "1");
}
