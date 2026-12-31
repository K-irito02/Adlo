# 大型组件优先复用 Rune 官方实现，小型 UI 按旧版基线对齐

> 2026-12-31

Adlo 的 Rune 重写同时有两类约束：大型核心组件（Markdown 渲染、Diff 审阅、代码编辑器、Tree/Table、Dialog/Menu 等）包含大量边界条件，从零重写会持续产生维护负担与行为漂移；而旧版 `slot-2` 的 UI/UX 仍是硬基线（[ADR 0011](./0011-legacy-ui-ux-hard-baseline.md)）。因此明确分工：**大型核心组件优先评估并复用 Rune 官方/rune-kit 已提供的组件与示例；小型 UI（搜索条、标签行、工具条、按钮、标签、菜单等）继续以旧版实测基线对齐。**

## Decision

- 采用大型组件前先查钉版 `references/rune` 源码、编译示例与 `docs/api-index.md` / `docs/kit-api-index.md`，不凭 prose 猜测 API。当前官方已有 `rune_kit_core::markdown::Markdown` / `MarkdownStyle`、`rune_kit_core::diff::DiffView` / `DiffState` / `DiffLook` 等实现（具体导出与 feature 以钉版源码为准）。
- 官方组件优先作为渲染/状态内核，通过 `adlo/rune-app/src/kit/` 或 feature 边界适配使用；不在业务代码里散落上游 builder，不因复用官方组件而绕过 Adlo 主题与可访问性验收。大型组件的可见外壳（工具栏、标题、导航、状态文案）仍按旧版基线对齐，内部以官方组件承接。
- 小型 UI 先运行 `slot-2` dev 实例并用 CDP 采集截图、computed style、DOM 几何、文案与键位，再在 Rune 中实现并补充场景/golden；不能用“官方默认皮肤”替代旧版硬基线。若官方组件的默认视觉与旧版冲突，优先通过 Adlo `Kit`/token、渲染器扩展或轻量包装适配；只有无法在不 fork 上游的情况下适配时，才保留局部自研实现并在 `adlo/docs/parity/feature-ledger.md` 登记差异。
- Rune 上游处于 pre-1.0，API 变化集中在 `kit/` 与适配层处理；更新 `references/rune` pin 仍需用户确认，并同步 `adlo/Cargo.lock` 与测试。`slot-2` 只读，仅用于 dev + CDP Oracle，不修改其源码。
- 现有 Markdown/Diff 等自研组件按官方能力逐项审计、优先迁移可复用部分；迁移前保留当前基线测试，迁移后以旧版对齐的 golden、场景与真实端到端证据验收。调研与采用边界见 `adlo/docs/research/rune-react-migration.md`。

## Considered Options

- 所有 UI 全部自研：小型组件忠实但重复造轮子，大型组件边界成本高。
- 全部直接使用官方默认组件：开发快，但会偏离旧版硬基线且难以通过 CDP 对照。
- 当前方案：按组件规模分工，大型组件复用官方内核、外围按旧版对齐；小型 UI 以旧版实测为准，差异显式登记。

## Consequences

- 需要维护 Rune pin、官方 API 索引与 React→Rune 迁移调研，并在每次采用官方组件前核对版本。
- 旧版 slot-2 dev + CDP 的活 Oracle 流程继续适用于小型 UI 与大型组件外壳。
- 官方组件与旧版视觉的冲突通过主题/适配/登记解决，不静默改成新设计；未经登记的用户可感知差异不视为完成。
