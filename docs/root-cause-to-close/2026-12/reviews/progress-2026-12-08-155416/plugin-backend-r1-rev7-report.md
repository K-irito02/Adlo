## 范围

- scope：plugin-backend
- phase：r1
- rev：7
- 只读审查 rev7 快照，且只核验本轮唯一改动：`adlo/crates/plugin/src/registry.rs` 中 `ensure_builtin` 的 rustdoc 首句（`:375`）。未运行测试套件/门禁，未执行 `git diff/log/show`，未启动 dev server / 浏览器 / headless Chrome，未占用任何端口，未留下后台进程。测试有效性只用删除性推演判断（未实跑）。
- 变更面核对：`adlo_crates_plugin_src_registry.rs-rev7.diff` 与 rev6 快照对照，本轮实体改动只有一行——`:375` 由「登记内置插件（宿主启动 / 恢复时调用）；被用户卸载过（有墓碑）→ 跳过。」改为「登记内置插件；被用户卸载过（有墓碑）→ 跳过（恢复入口走 `restore_builtin`）。」。rev7 diff 中其余 hunk 与 rev6 逐字相同（仅行号/hash 偏移），未夹带实现改动，故本轮不存在「注释改了、行为没改」的错位风险。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 [low] `ensure_builtin` doc 首句括注「（宿主启动 / 恢复时调用）」与实现不符（rev6）—— **已关闭**。
  - 依据一：括注已整段删除，现文不再把「恢复」列为 `ensure_builtin` 的调用场景，原先「同一句里既说恢复会调用、又说有墓碑就跳过」的自相矛盾消失。
  - 依据二：新增括注「恢复入口走 `restore_builtin`」与实现一致。`restore_builtin`（`:403-444`）直接调 `register_builtin`（`:419`），不经过 `ensure_builtin`；生产恢复入口是 `crates/server/src/handlers/plugin.rs:303`（`POST /plugin/restore` → `registry.restore_builtin`）。全仓 `restore_builtin` 的非测试引用只有该端点，故「恢复入口走 `restore_builtin`」没有遗漏或夸大。
  - 依据三：前半句「被用户卸载过（有墓碑）→ 跳过」可证：`ensure_builtin` 首条分支 `if self.builtin_dismissed(&id)? { return Ok(None); }`（`:393-395`），`builtin_dismissed` 读 `builtin_plugins.dismissed != 0`（`:276-287`）。删除性推演：删掉 `:393-395` 后，`ensure_builtin_skips_a_dismissed_plugin`（`:1227-1236`）的 `is_none()` 与 `list().is_empty()`（「跳过时不得偷偷重建登记项」）会变红。
- 本轮未引入新实现代码，故不存在修复引入的回归项。

## 新增发现

- 无。

### 复核结论（逐句对照，不重挑措辞）

1. **首句**：`登记内置插件；被用户卸载过（有墓碑）→ 跳过（恢复入口走 restore_builtin）。` 与实现相符（墓碑早退 `Ok(None)`、恢复走 `restore_builtin`），无相反陈述。
2. **其余各句是否仍有与实现相反的陈述**：无。逐句取证——
   - `:377-378`「内置行出厂即授权全部声明能力（普通导入是零授权）」：`:488`（`grants = installed.capabilities`）+ `:490-494`（首次登记 `record_consent(id, &grants)` → `set_status(Enabled)`）对比 `:305`（普通导入 `record_consent(id, &[])`）。
   - `:378`「首次登记直接置为 `enabled`」：`:494`。
   - `:378-379`「已登记的内置行刷新后回填原 `status`」：`:527-529`（`previous.status != Disabled` 时回填；原为 `Disabled` 时 `upsert` 重置值即原值，结论不变）。
   - `:379`「占用同一 id 的普通行不在这里接管，只补『已确认 + 零授权』」：`:530-534`（`record_consent(id, &[])`）+ `:540-546`（`should_mark` 对普通行恒假）。
   - `:380`「清单校验与副本复制仍走同一条路径」：`ensure_builtin` → `register_builtin` → `install_from_dir_inner`（`:487`），与 `install_from_dir`（`:301`）同一条实现。
   - `:382-383`「同版本检测按『版本 + 副本指纹』，指纹一致才早退，否则刷新副本」：`:467-471`（`existing.version == manifest.version && self.install_matches_source(...)` → `Ok(existing)`）。
3. **新的绝对措辞 / 格式问题**：无。新增句只有「→ 跳过」这一动作箭头，不含「必然 / 总是 / 永远 / 唯一 / 都会 / 一律」类断言（`check:comment-claims` 的 `CLAIM_PATTERN` 均未命中）；行宽与同文件既有 rustdoc 风格（`；`、`→`、全角括号、反引号包 code）一致，`（` 前无空格、句末单句号，符合 `rustfmt.toml` 未启用 `wrap_comments` 的现状。
4. **已关闭项不重提**：rev1–rev6 已关闭/记录不修项（`ok` 门弱覆盖、`:503`「永久」措辞、`content.rs` 上下文对象歧义与冗余断言、`push_config` 无生产调用方、`:380`「不放松任何校验」、`:382-383`「副本指纹」口径、`register_builtin:452` 的「调用方」措辞、`:379`「接管」口径）本轮无变化，不重复展开；本次未新增任何分支细节要求。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0

## 记录不修

- `registry.rs:393`：`ensure_builtin` 先 `read_manifest_file` + `Manifest::parse`（`:389-391`）再做墓碑判定（`:393-395`），因此「有墓碑 → 跳过」以清单可读为前提。这是 rev5 起既有的行为与既有措辞，本轮未改动该顺序、也未新增该表述；doc 描述的是功能结果（跳过登记）而非执行顺序，判为不需修，仅记录。
