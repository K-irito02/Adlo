---
description: 门禁脚本棘轮策略——diff-only 断言拦新增 + baseline 兜底存量 + 内联 opt-out
globs: adlo/scripts/**
alwaysApply: false
---

# 治理门禁脚本棘轮：diff-only 断言 + baseline 兜底 + 内联 opt-out

## 规则描述

`adlo/scripts/check-*.mjs` 系列门禁（`check:repo` / pre-commit 的脚本层）统一采用“**只拦新增、宽容存量**”的棘轮（ratchet）策略，避免历史债务阻塞增量开发，又保证债务单调不增：

1. **Diff-only 断言**：读取 `git diff --cached -U0` 或 `--base <ref>` 的改动行，只检查新增/修改行；旧代码存量违规不触碰。例：`check-comment-claims.mjs --base`、`check-rune-i18n.mjs --base`、`check-rust-dead-code.mjs --base`、`check-rust-pub-docs.mjs --base`。
2. **Baseline 兜底**：确需保留存量白名单时，把已知违规写入随仓库存放的 baseline JSON 或内置集合，以稳定键区分 fresh（报错）与 baselined（静默）；提供 `--update-baseline` 时用于“确认修复后同步收缩白名单”。
3. **内联 opt-out**：极少数确需豁免的新增行在行尾加标记（如 `claim-allow:`、`i18n-allow:`、`dead-code-allow:`、`doc-path-allow:`、`glossary-allow`、`stale-term-allow`），且必须在 review 中说明理由。
4. 新门禁优先用 `lib/git-scope.mjs` 的 `changedFiles` / 行解析，不各自重写 git 解析；未知参数/缺基线要失败退出 2。

与 `quality-gates.md` 互补：本规则约束的是**门禁脚本内部如何判断违规**。

## 正确示例

```powershell
# 提交时：只拦本次新增的注释绝对断言
node scripts/check-comment-claims.mjs --base "$env:BASE"
# 新增的合法豁免（review 说明理由）
# i18n-allow: 动态路径已由调用方格式化
```

## 错误示例

```js
// ❌ 全量扫描源码然后要求零违规——存量问题会让门禁永远红，逼人绕过 pre-commit
if (BANNED.test(wholeFileContent)) process.exit(1);
```

## 适用场景

- 为某条规则（lint 覆盖不到的语义/文案/注释/路径约束）新增门禁脚本时，默认采用 diff-only 或 baseline 棘轮，不要全量零容忍；
- 存量债务清理：修复一批后跑 `--update-baseline` 收缩白名单，形成单调递减；
- 存量文件无法立即修复时：把违规键加入 baseline 并在 PR 描述中登记理由，而不是注释掉检查。
