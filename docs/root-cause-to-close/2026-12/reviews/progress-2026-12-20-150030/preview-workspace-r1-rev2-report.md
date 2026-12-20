## 范围

- scope：preview-workspace
- phase：r1
- rev：2
- 核对方式：完整读取 r1 rev2 快照（files.ts / files.test.ts / search.ts / search.test.ts / workspaceWatcher.ts / workspaceWatcher.test.ts）与最终源码，对照 rev1 快照确认唯一变化为 `search.ts:71` 的排序注释措辞；核对注释与实现（`sets.sort((a, b) => a.baseDir.length - b.baseDir.length)`）：`baseDir` 为工作区相对路径，祖先目录必为后代严格前缀、长度更短，故长度排序保证根在前、后代规则后应用，同级顺序无关，注释准确且与共享层 `searchIgnore.ts` / Rust `gitignore.rs` 同步；未运行测试套件（仅静态删除性推演）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

- 无。

## 记录不修

- 沿上轮记录：`files.ts collectTextFiles` 仍不按 Rust 扩展名 deny-list 预过滤二进制扩展名（dev-preview 限定，行为等价）；`files.test.ts` 自建 `TreeNode` 形状并用 `as unknown as` 转换仅为测试风格，均非本轮引入，不要求修复。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
