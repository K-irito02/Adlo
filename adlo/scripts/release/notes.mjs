/**
 * 发布说明的结构规则（单一真源，CLI 与 `release:publish` 共用）。
 *
 * 客户端通知卡按界面语言只展示一半：中文取 `## English` 之前，英文取之后；超过 4000
 * 字符会被截断。结构写错在发布时看不出来，只在用户端静默降级，所以在 upload 前拦住。
 * 规则说明见 .agents/skills/adlo-release/references/release-notes.md。
 */

/** 每种语言的字符上限 = 总上限的一半（见 references/release-notes.md §4）。 */
export const NOTES_LIMITS = {
  perLanguage: 4000,
  total: 8000,
};

const EN_MARKER = /^##[ \t]+English[ \t]*$/gm;

/** 按 `## English` 分界切出两种语言；`markerCount` 让调用方区分「没有」与「重复」。 */
export function splitNotes(text) {
  const normalized = String(text ?? "").replace(/\r\n?/g, "\n");
  const markers = [...normalized.matchAll(EN_MARKER)];
  if (markers.length !== 1) {
    return {
      markerCount: markers.length,
      zh: markers.length === 0 ? normalized.trim() : "",
      en: "",
    };
  }
  const index = markers[0].index;
  const markerLength = markers[0][0].length;
  return {
    markerCount: 1,
    zh: normalized.slice(0, index).trim(),
    en: normalized.slice(index + markerLength).trim(),
  };
}

/** 客户端按字符计数（一个 emoji 算一个），因此按码点而不是 UTF-16 单元统计。 */
export function countChars(text) {
  return [...String(text ?? "")].length;
}

/**
 * 校验中英双语发布说明。返回结构化结果，调用方决定是打印还是 fail。
 * @param {string} text 发布说明正文
 * @param {{prerelease?: boolean}} options prerelease 时两种语言都要写明测试版本
 */
export function validateNotes(text, { prerelease = false } = {}) {
  const { markerCount, zh, en } = splitNotes(text);
  const errors = [];

  if (markerCount === 0) {
    errors.push("missing `## English` separator line");
  } else if (markerCount > 1) {
    errors.push(`expected one \`## English\` separator, found ${markerCount}`);
  }
  if (!zh) errors.push("Chinese section (before `## English`) is empty");
  if (!en) errors.push("English section (after `## English`) is empty");

  const zhChars = countChars(zh);
  const enChars = countChars(en);
  if (zhChars > NOTES_LIMITS.perLanguage) {
    errors.push(`Chinese section is ${zhChars} chars (limit ${NOTES_LIMITS.perLanguage})`);
  }
  if (enChars > NOTES_LIMITS.perLanguage) {
    errors.push(`English section is ${enChars} chars (limit ${NOTES_LIMITS.perLanguage})`);
  }
  if (zhChars + enChars > NOTES_LIMITS.total) {
    errors.push(`notes total ${zhChars + enChars} chars (limit ${NOTES_LIMITS.total})`);
  }

  if (prerelease) {
    if (!zh.includes("测试版本")) {
      errors.push("prerelease notes must say 测试版本 in the Chinese section");
    }
    if (!/test build/i.test(en)) {
      errors.push('prerelease notes must say "test build" in the English section');
    }
  }

  return { ok: errors.length === 0, errors, zh, en, chars: { zh: zhChars, en: enChars } };
}
