/**
 * 中英文 README 文案对齐守卫。
 *
 * 动机（2026-11-30 retro）：根 README.md 的「Windows 桌面工作台 → 桌面应用」「本地桌面应用 →
 * 桌面应用」两次调整均未同步到 README.en.md，两次都需要用户指出。应用内 i18n 已有 2199 键
 * 对等检查，但根目录两份 README 没有任何门禁覆盖：只改中文版的提交在 pre-commit / check:changed
 * 下全绿。
 *
 * 只做机械检查：首段与「它是什么 / What it is」段的 descriptor token 必须成对出现或成对缺失，
 * 且标题层级序列一致。语言特定的内容（截图文件名、英文表述风格）不受约束。
 */
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

export const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");

const DESCRIPTOR_PAIRS = [
  { zh: /桌面应用/, en: /\bdesktop app\b/i, label: "桌面应用 / desktop app" },
  { zh: /桌面工作台/, en: /\bdesktop workbench\b/i, label: "桌面工作台 / desktop workbench" },
  { zh: /\bWindows\b/, en: /\bWindows\b/, label: "Windows" },
  { zh: /本地桌面/, en: /\blocal desktop\b/i, label: "本地桌面 / local desktop" },
  { zh: /Adlo · 安洛/, en: /Adlo · 安洛/, label: "Adlo · 安洛（品牌写法）" },
  { zh: /Adlo（安洛）/, en: /Adlo \(安洛\)/, label: "Adlo（安洛）/ Adlo (安洛)" },
];

const HEADING = /^(#{1,6})\s+/;
const SKIP_INTRO =
  /^(?:!\[|中文[\s|]|\[中文\]|English[\s|]|\[English\]|GitHub：|GitHub:|Gitee：|Gitee:)/;

/** 首个正文段落行：跳过标题、语言切换、徽标链接与图片。 */
export function extractIntro(text) {
  for (const line of text.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed || HEADING.test(trimmed) || SKIP_INTRO.test(trimmed)) {
      continue;
    }
    return trimmed;
  }
  return "";
}

/** 指定标题之后的第一个非空正文行。 */
export function paragraphAfterHeading(text, headingPattern) {
  const lines = text.split(/\r?\n/);
  const index = lines.findIndex((line) => HEADING.test(line.trim()) && headingPattern.test(line));
  if (index < 0) {
    return "";
  }
  return (
    lines
      .slice(index + 1)
      .find((line) => line.trim() !== "")
      ?.trim() ?? ""
  );
}

/** 标题层级序列，用于检测一侧增删了章节。 */
export function headingLevels(text) {
  return text
    .split(/\r?\n/)
    .map((line) => HEADING.exec(line.trim())?.[1].length)
    .filter((level) => level !== undefined);
}

/**
 * 返回漂移问题列表。空数组表示对齐。
 * @param {{introZh: string, introEn: string, whatZh: string, whatEn: string, levelsZh: number[], levelsEn: number[]}} parts
 */
export function checkReadmeParityParts(parts) {
  const problems = [];
  const regions = [
    { name: "首段", zh: parts.introZh, en: parts.introEn },
    { name: "「它是什么 / What it is」段", zh: parts.whatZh, en: parts.whatEn },
  ];
  for (const region of regions) {
    for (const pair of DESCRIPTOR_PAIRS) {
      const zhHas = pair.zh.test(region.zh);
      const enHas = pair.en.test(region.en);
      if (zhHas !== enHas) {
        problems.push(
          `${region.name}：${pair.label} 仅出现在${zhHas ? "中文" : "英文"}版（${zhHas ? "中文" : "英文"}有、另一侧无）`,
        );
      }
    }
  }
  if (parts.levelsZh.join(",") !== parts.levelsEn.join(",")) {
    problems.push(
      `标题层级序列不一致：中文 [${parts.levelsZh.join(",")}] / 英文 [${parts.levelsEn.join(",")}]`,
    );
  }
  return problems;
}

export function checkReadmeParity(zhText, enText) {
  return checkReadmeParityParts({
    introZh: extractIntro(zhText),
    introEn: extractIntro(enText),
    whatZh: paragraphAfterHeading(zhText, /它是什么/),
    whatEn: paragraphAfterHeading(enText, /What it is/),
    levelsZh: headingLevels(zhText),
    levelsEn: headingLevels(enText),
  });
}

if (
  process.argv[1] &&
  path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url))
) {
  const zh = readFileSync(path.join(repoRoot, "README.md"), "utf8");
  const en = readFileSync(path.join(repoRoot, "README.en.md"), "utf8");
  const problems = checkReadmeParity(zh, en);
  if (problems.length > 0) {
    console.error("[readme-parity] 中英文 README 文案漂移：");
    for (const problem of problems) {
      console.error(`  ${problem}`);
    }
    process.exit(1);
  }
  console.log("[readme-parity] OK (首段 / What it is 段 descriptor 对齐，标题层级一致)");
}
