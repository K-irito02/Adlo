## 范围

- scope：frontend-harness-version-menu
- phase：r2
- rev：3
- 文件：`HarnessVersionCard.tsx`、`HarnessVersionCard.test.tsx`、`useHarnessVersionData.ts`、`ChannelRow.tsx`、`zh-CN/dsh.ts`、`zh-CN/opencode.ts`、`en-US/dsh.ts`、`en-US/opencode.ts`
- 说明：本轮相对 rev2 仅 4 个 i18n 文件有字节变化；其余前端文件与 rev2 快照一致，按 R2 收敛口径只核对上轮 finding 关闭情况与本次修复是否引入回归。`rust-opencode-env` 未变化，沿用 rev2 零问题报告。未启动任何 dev server / 浏览器 / 后台进程，未占用端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 [low/Standards] i18n 帮助文案仍写下拉框「展开本通道全部正式版本 / 全部预发布版本」，与 25 条展示窗口不符：已关闭。
  - `zh-CN/dsh.ts:153`（正式）与 `:155`（预发布）均改为「点一下展开本通道较新的前 25 个正式版本 / 预发布版本，以及已安装但不在其中的版本」。
  - `zh-CN/opencode.ts:36`（正式）改为「较新的前 25 个正式版本，以及已安装但不在其中的版本」；`:40`（预发布）以「用法和正式版本完全一致」引用正式版口径，无残留「全部版本」表述。
  - `en-US/dsh.ts:164`（stable）与 `:166`（prerelease）改为「click to expand the newest 25 stable versions / newest 25 prereleases in this channel, plus installed versions outside that window」。
  - `en-US/opencode.ts:36`（stable）改为「lists the newest 25 stable releases in this channel, plus installed releases outside that window」；`:40`（prerelease）以「work exactly like the stable channel」引用正式版口径，无残留。
  - 语义与实现核对：`useHarnessVersionData.ts:42-51` 先取 `infos.slice(0, CHANNEL_MENU_LIMIT=25)`，再补入已安装、按 semver 归入当前通道且不在可见集的版本（含目录内被截条目与目录外条目）；中英文均准确表述「本通道较新前 25 个 + 窗口外（不在其中）已安装版本」，两语言语义一致，未新增绝对断言或改写其它规则。
  - 横向回扫：四个 i18n 文件及 `features/harness/**` 内无其它「全部正式版本 / 全部预发布版本 / 本通道可用 / all available versions」等旧口径文案；仅剩的「完整版本列表（Full version list）」指官方站点链接说明（`zh-CN/dsh.ts:163`、`en-US/dsh.ts:174`、`zh-CN/opencode.ts:42`、`en-US/opencode.ts:43`），非下拉框承诺，保留正确。

## 新增发现

- 无。本轮改动仅为上述 4 处中英文文案键值，未改 key 结构、未新增/删除 key、未触碰实现与测试；无清理残留或回归。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
