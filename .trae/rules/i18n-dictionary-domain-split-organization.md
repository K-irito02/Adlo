---
description: Rune i18n 词表组织：catalog.json 中英成对、key 语义稳定、生成物与运行时翻译约束
globs: adlo/rune-app/**
alwaysApply: false
---

# i18n 词表与运行时翻译

## 词表真源

- `adlo/rune-app/i18n/catalog.json` 是 zh-CN / en-US 的唯一词表：结构为 `{ "zh": { key: text }, "en": { key: text } }`，两侧 key 必须完全一致。
- `adlo/scripts/gen-rune-i18n.mjs` 从该 JSON 生成 `adlo/rune-app/src/i18n_catalog.rs`（`--check` 校验漂移；`check:fast` / `check:repo` / pre-commit 自动执行）。**不要手改生成物**。
- 新增/修改词条后先跑 `node scripts/gen-rune-i18n.mjs`，再跑 `pnpm run check:fast`。

## key 与文案规则

- key 使用语义稳定的 camelCase 或 `域.动作` 形式，不把 key 绑定到具体控件位置/计数；新增 UI 域时按前缀或分组集中登记并在两侧同时补齐。
- 中英文必须同时修改且语义对等；占位符（`{}` / `{name}`）两侧保持同集合同顺序。
- 技术标识、用户数据（路径、文件名、标题、补丁、剪贴板、编辑器行等）不作翻译 key；动态内容走 `dynamic_text`，不翻译。
- 文案遵循大小写、句首与 `…` 的统一约定；空状态提示不以句号结尾。

## 运行时翻译

- `rune-app/src/i18n.rs` 的 `tr_live` / `translate` 按当前语言查词表（`set_current_lang` 每帧由 `State.lang` 同步）；未命中时可走受控前缀/替换表，但不得改写动态用户数据。
- 静态界面文案用 `text` / `raw_text`（会经 `translate`）；只有确定要保留原样的动态数据才用 `dynamic_text`。
- `rune-app/src/lib.rs` 的 `text(...)` 参数必须是静态可翻译字符串；动态字符串需要 `raw_text` 或 `dynamic_text` 并在必要时加 `i18n-allow: <理由>`。

## 检查与例外

- `check-rune-i18n.mjs` 检查新增的动态 `text(...)`；`gen-rune-i18n.mjs --check` 检查词表漂移；测试覆盖 en-US 无 CJK 与动态名称原样。
- 历史 UI 文案/用户明确指定文案在出现行加 `glossary-allow` / `i18n-allow:` 并说明理由，不为个别文案放宽检查器。

## 适用场景

所有面向用户的 Rune 壳 UI 文本（按钮、标签、tooltip、aria、placeholder、空/加载/错误态、设置组与搜索索引）。
