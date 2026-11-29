# harness-backend — R1 rev2 复审报告

## 范围

- 归属文件（仅这两个文件核对）：`adlo/crates/harness-version/src/lib.rs`、`adlo/crates/harness-version/src/spec.rs`。
- 依据：`.review-diffs/manifest-rev2.md`（base `09ebec6`）与 `*.diff-rev2` 快照；rev1 报告（F1–F3）。
- 只读复审：未改源码、未跑测试/门禁、未启动服务。
- 复审内容：3 项修复的逐条关闭确认；`CatalogPolicy` 删除后的构造点/引用面；rev2 新增注释与实现一致性；是否引入编译/格式/契约回归。
- 逐点核对结果：
  - `CatalogPolicy` 构造点全仓仅 `spec.rs` 三处（DSH/OPENCODE/OPENCODE_V2），均已同步删除该字段；`lib.rs` 仅以 `&spec::CatalogPolicy` 读取 `prerelease_prefix`/`stable_limit`/`prerelease_limit`，无残引用。
  - `prerelease_tags` 全仓代码零命中（仅 `docs/root-cause-to-close/...progress-2026-11-29-213146.md` 的历史根因描述残留，P5 范围）；`CatalogPolicy` 无 `Serialize`，不进入 IPC，无序列化契约影响。
  - `rustfmt.toml` 为 `use_small_heuristics = "Max"`（`struct_lit_width = max_width = 100`），`spec.rs:78` 单行 `CatalogPolicy { … }` 计 99 列（≤100）且剩余宽度足够容纳字面量，不会被 fmt 展开，格式门禁无风险。
  - rev2 新增注释不含 `comment-claims` 模式词（`恒取` 不在 `check-comment-claims` 的 `CLAIM_PATTERN` 内），无门禁冲突。

## 上轮问题关闭情况

- F1（[low][文档] `fetch_catalog_for_lines` / `merge_catalog` 仍称预发布保留 dist-tags 指向）：**已关闭**。`lib.rs:315-317` 改为「单腿 `latest_stable` 保留 `dist-tags.latest` 指向、`latest_prerelease` 取预发布桶首；多腿合并取各腿较新者」；`lib.rs:371-374` 改为「`latest_stable` 保留 `dist-tags.latest` 指向，`latest_prerelease` 已是各腿桶首，取较新者即可」，并保留跨包线标识无跨线语义的提醒。与实现（`parse_catalog` 的 `prerelease_infos.first()`、`merge_catalog` 的 `max_semver`）逐句相符。
- F2（[low][死代码] `CatalogPolicy::prerelease_tags` 无消费方且「仅诊断参考」失实）：**已关闭**。字段声明、三处初始化与 `spec.rs` 两条断言均已删除，全仓无残留引用；`CatalogPolicy` 剩余三个字段均有生产读取方。
- F3（[low][文档] 测试注释「无 next/alpha 标签时回退预发布桶首」失效）：**已关闭**。`lib.rs:1314` 改为「预发布恒取桶首（与本 fixture 是否含 next/alpha 标签无关）」，与实现（无条件取桶首）一致，断言仍有效。

## 新增发现

无。本次修复未引入新的回归、编译/格式问题或契约错误。

## 记录不修

- `lib.rs:315`、`lib.rs:371` 的「`latest_stable` 保留 `dist-tags.latest` 的指向」是压缩表述：`parse_catalog` 仅在标签落在正式版桶时采用、否则回退桶首（`lib.rs:249-250` 紧邻文档已给出该限定，真实 DSH 的 rc-tag 场景即回退桶首）。同文件详述清晰，不阻塞；如后续再动此二函数可顺手补「须落在正式版桶」半句。
- `catalog_fixture`（`lib.rs` 测试夹具）仍带 `next`/`alpha` dist-tags，已无代码读取；作为通用 packument 夹具无害，不修。
- `docs/root-cause-to-close/2026-11/progress-2026-11-29-213146.md:35` 仍提到已删除的 `prerelease_tags`（描述修复前根因，历史事实），由 P5 统一同步，不在 R1/R2 范围。

## 结论

- 需修复项：0
- 明细：critical/high/medium/low 各 0/0/0/0；rev1 F1/F2/F3 均关闭。
