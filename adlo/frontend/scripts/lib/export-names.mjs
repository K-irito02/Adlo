/**
 * 供 check-dead-code 使用的导出声明解析（纯函数，可单测）。
 * 只收集直接声明导出（function / const / let / var / class / interface / type / enum）；
 * 默认导出与 barrel 的 `export { ... } from` 不在本 helper 范围。
 */
const EXPORT_DECL_RE =
  /^[ \t]*export\s+(?:declare\s+)?(?:async\s+)?(?:abstract\s+)?(?:function\*?|const|let|var|class|interface|type|enum)\s+([A-Za-z_$][\w$]*)/gm;

export function collectExportedDeclarationNames(text) {
  const names = new Set();
  for (const match of text.matchAll(EXPORT_DECL_RE)) {
    names.add(match[1]);
  }
  return names;
}

/** 去掉 re-export 语句，避免仅被 barrel 转出、无人实际消费的名字被误算成外部引用。 */
export function stripReExportBlocks(text) {
  return text.replace(/export\s+(?:type\s+)?\{[\s\S]*?\}\s+from\s+['"][^'"]+['"]\s*;?/g, '');
}

export function hasExternalReference(name, texts) {
  const pattern = new RegExp(`\\b${name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\b`);
  return texts.some((text) => pattern.test(text));
}

/**
 * 返回本次 diff 中“新死掉”的导出声明：
 * - `new`：base 中不存在，当前没有任何外部消费方；
 * - `became-dead`：base 中存在且曾有外部消费方，当前失去最后的外部消费方。
 * base 中就已经无外部引用的历史债不报告。
 */
export function findNewlyDeadExports({ currentText, baseText, otherCurrentTexts, otherBaseTexts }) {
  const currentNames = collectExportedDeclarationNames(currentText);
  const baseNames = collectExportedDeclarationNames(baseText);
  const found = [];
  for (const name of currentNames) {
    if (hasExternalReference(name, otherCurrentTexts)) continue;
    if (baseNames.has(name) && !hasExternalReference(name, otherBaseTexts)) continue;
    found.push({ name, kind: baseNames.has(name) ? 'became-dead' : 'new' });
  }
  return found;
}
