/**
 * 供 check-dead-code 使用的导出解析（纯函数，可单测）。
 * 收集直接声明导出（function / const / let / var / class / interface / type / enum）
 * 与具名导出列表（`export { a, type B as C }` / `export type { X } from '...'`）。
 * 默认导出与 `export *` 不在本 helper 范围。
 */
const EXPORT_DECL_RE =
  /^[ \t]*export\s+(?:declare\s+)?(?:async\s+)?(?:abstract\s+)?(?:function\*?|const|let|var|class|interface|type|enum)\s+([A-Za-z_$][\w$]*)/gm;
const EXPORT_LIST_RE = /^[ \t]*export\s+(?:type\s+)?\{([^}]*)\}(?:\s+from\s+['"][^'"]+['"])?/gm;

function parseExportListNames(listText) {
  const names = [];
  for (const rawEntry of listText.split(',')) {
    const entry = rawEntry.replace(/\/\/.*$/gm, '').trim();
    if (!entry) continue;
    const withoutType = entry.replace(/^type\s+/, '');
    const exported =
      withoutType
        .split(/\s+as\s+/)
        .pop()
        ?.trim() ?? '';
    if (/^[A-Za-z_$][\w$]*$/.test(exported)) {
      names.push(exported);
    }
  }
  return names;
}

export function collectExportedDeclarationNames(text) {
  const names = new Set();
  for (const match of text.matchAll(EXPORT_DECL_RE)) {
    names.add(match[1]);
  }
  for (const match of text.matchAll(EXPORT_LIST_RE)) {
    for (const name of parseExportListNames(match[1])) {
      names.add(name);
    }
  }
  return names;
}

/** 去掉 re-export 语句，避免仅被 barrel 转出、无人实际消费的名字被误算成外部引用。 */
export function stripReExportBlocks(text) {
  return text.replace(EXPORT_LIST_RE, '');
}

export function hasExternalReference(name, texts) {
  const pattern = new RegExp(`\\b${name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\b`);
  return texts.some((text) => pattern.test(text));
}

/**
 * 返回本次 diff 中“新死掉”的导出声明：
 * - `new`：base 中不存在，当前没有任何外部消费方；
 * - `became-dead`：base 中存在且曾有外部消费方，当前失去最后的外部消费方；
 * - `existing`：base 中就已无外部引用，仅当调用方要求 `includeExistingDead` 时报告
 *   （用于修改过的文件：碰了文件就顺手清掉历史死导出）。
 */
export function findNewlyDeadExports({
  currentText,
  baseText,
  otherCurrentTexts,
  otherBaseTexts,
  includeExistingDead = false,
}) {
  const currentNames = collectExportedDeclarationNames(currentText);
  const baseNames = collectExportedDeclarationNames(baseText);
  const found = [];
  for (const name of currentNames) {
    if (hasExternalReference(name, otherCurrentTexts)) continue;
    if (!baseNames.has(name)) {
      found.push({ name, kind: 'new' });
    } else if (hasExternalReference(name, otherBaseTexts)) {
      found.push({ name, kind: 'became-dead' });
    } else if (includeExistingDead) {
      found.push({ name, kind: 'existing' });
    }
  }
  return found;
}

/**
 * 修改文件的死导出集合：已有历史死导出只在本次新增行本身触及该导出声明时报告，
 * 避免仅改注释/无关代码时被迫顺手清理不相关历史债。
 */
export function findDeadExportsForChangedFile({
  currentText,
  baseText,
  otherCurrentTexts,
  otherBaseTexts,
  addedText = '',
}) {
  const found = findNewlyDeadExports({
    currentText,
    baseText,
    otherCurrentTexts,
    otherBaseTexts,
    includeExistingDead: true,
  });
  if (!found.some((entry) => entry.kind === 'existing')) return found;
  const touched = collectExportedDeclarationNames(addedText ?? '');
  return found.filter((entry) => entry.kind !== 'existing' || touched.has(entry.name));
}
