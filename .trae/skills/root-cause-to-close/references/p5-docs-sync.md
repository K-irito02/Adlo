# P5：文档同步（强制检查，可「无需更新」但不可跳过）

逐项表态「需要 / 无需 + 理由」，记入进度文件；「变更小」/ 计划文档 / commit 信息不算表态。

| 类别               | 路径                                                                                                                                                                              | 检查内容                                                                            |
| ------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------- |
| 规则               | `.agents/rules/`（真源）→ `.opencode/rules/`、`.trae/rules/`                                                                                                                      | 编码、架构、工具链变化；增删规则在根 `RULES.md` 登记                                |
| 技能               | `.agents/skills/`（真源）→ `.opencode/skills/`、`.trae/skills/`                                                                                                                   | 指令 / 触发条件变化；改后按子目录递归做三目录哈希比对                               |
| 治理               | `AGENTS.md`、`adlo/AGENTS.md`、`CONTEXT.md`                                                                                                                                       | 术语、功能、架构层级；需求 / 重大改动的 spec issue、工单状态与链接               |
| 领域模型           | `GLOSSARY.md`、`docs/adr/`                                                                                                                                                        | 用户可感知行为 / 术语 / 契约变化时**调用 `domain-modeling` 技能**更新定义、补 / 改 ADR；新术语登记 `_Avoid_`，词条正文只写概念语言       |
| 根文档             | `README.md`、`adlo/README.md`、`CONTRIBUTING.md`、`adlo/CONTRIBUTING.md`、`SECURITY.md`、`docs/development/constraints.md` | 安装使用、协作流程、安全策略、工程约束                                    |
| 架构 / 开发 / 分析 | `docs/architecture/current/`、`docs/development/`（上行点名除外）、`docs/analysis/`                                                                                                       | 决策、流程、源码索引与取证结论（审查归档只更新索引）                                                                |
| 设计 / 运维        | `docs/design-system/`、`docs/operations/`（UI 交互落 `ui-manual/`）                                                                                                               | 可复用 UI 模式、运维手册                                                            |
| 沉淀               | `docs/knowledge-base/`                                                                                                                                                            | 经验教训                                                                            |
| 工程基线           | `.husky/pre-push`、`adlo/rune-app/rune.conf.json`、`adlo/resources/env-baseline.json`、`adlo/resources/cef-required-files.json`、`adlo/.cargo/config.toml`、`adlo/clippy.toml`、`adlo/rustfmt.toml`、根 `.editorconfig` | 门禁命令 / 版本与更新公钥 / 环境与 CEF 基线 / 构建基线；未触及表态无需 |
| 本技能归档         | `docs/root-cause-to-close/YYYY-MM/README.md`                                                                                                                                      | 跑 `pnpm --dir adlo run docs:index` 生成；冲突取任一侧重跑即恢复 |

**领域模型判定顺序：** 口径见 [docs/agents/domain.md](../../../../docs/agents/domain.md) 的「收尾时的词表核对」。判定「领域模型无需」前，先列出本次变更引入的新名词 / 概念（功能名、UI 概念、协议名），逐个判定是否需要 GLOSSARY 术语或 ADR；「无新术语」必须附候选清单与理由。新收的 `_Avoid_` 同义词**用反引号包裹**才会被 `check:glossary` 强制拦截（扫描 i18n、`docs/operations`、`docs/architecture`）。

**领域模型强制调用：** 涉及术语 / ADR 时，P5 必须实际调用 `domain-modeling` 技能，不能只手工编辑文件；按其要求保证 GLOSSARY 词条正文只含概念语言（不写模块级、字段名、UI 控件名等实现细节），机械检查由 `check:glossary` 的实现名词规则兜底。

UI 引入可复用模式或修正规范时，提取标准并更新 `docs/design-system/` 与对应手册。用户可感知行为 / 术语变化时同步 `GLOSSARY.md` 与 `docs/adr/`；只改代码不改领域模型，视为 P5 未完成。

**Exit criteria：** 十类文档逐项表态，更新文件已列出，三目录哈希一致，索引已登记；新建进度文档在最终 `check:repo` 前 `git add`（文档链接只认已跟踪路径）。完成后直接进 P6（结算性工作，无需再批）。
