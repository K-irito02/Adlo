# rune-kit 打底 + Adlo 主题与组件 facade

使用钉版 Rune 的 `rune-kit` / `rune-kit-core` 作为基础组件库，按需启用 feature，避免默认全量 `studio` 造成编译膨胀。`design` 层定义 Adlo 的 `Kit` 主题与 `KitExt` 扩展 token，以旧版亮暗中性灰与品牌色为初始值并允许迭代；`kit` 层作为应用级组件 facade，隔离上游 pre-1.0 API 变化。编辑器增强、CEF 画面、终端、Git 可视化等专有复杂组件在自有 feature 或 kit 内自研；需要修改上游时先上游 issue / PR，fork 必须新开 ADR。

## Considered Options

- 完全自研基础原语：成本高、速度慢。
- fork `rune-kit`：长期维护负担。
- 直接散落调用上游 API：升级冲击大。

## Consequences

- 重写速度显著提高，但需要组件与主题验收以及视觉差异记录。
- 上游升级集中到 `kit` / `design` 的适配处。
