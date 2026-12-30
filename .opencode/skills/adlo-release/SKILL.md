---
name: adlo-release
description: 发布 Adlo 桌面应用的新版本——按 SemVer 判断并建议版本号（经用户确认后同步版本号）、Rune 独立打包链（rune:package / rune:nsis / rune:release）、minisign 签名、NSIS 安装包与双源 latest.json 清单；写发布说明前自动收集上次发布以来关闭的 issue、合并的 PR 与提交，整理成简洁友好的更新内容并交用户确认；发布说明确认后做演示视频需求预判（仅内部记录）；正式发布后仅提示说明图与演示视频产线并询问，未经用户明确批准不得制作更新说明图或演示视频；也覆盖只构建不发布的本地签名包与离线验签。当用户说「发版 / 发布新版本 / 打个 tag / 升版本号 / 该升哪个版本 / 版本号怎么定 / 同步 Gitee / 补发 Release / 只构建不发布 / 客户端收不到更新 / 检查更新清单 / 整理发布说明 / 生成发布说明 / 更新内容 / 发版文案 / 更新说明图 / 版本演示视频」时使用。
---

# Adlo 发版（Rune 独立打包链）

依据 [ADR-0026](../../../docs/adr/0026-app-update-via-official-updater-dual-source.md)、[ADR-0028](../../../docs/adr/0028-local-release-scripts-only.md)、[ADR-0072](../../../docs/adr/0072-cef-osr-engine-and-adlo-release-chain.md)；发布前法务核验以 `RELEASE-CHECKLIST.md` 为准。

> 旧的 Tauri `release:*`（`release:bump` / `release:build` / `release:publish` / `release:verify` / `release:preflight`）与 `tauri.conf.json` 已随 Tauri 移除；本技能的所有命令都在 `adlo/` 执行（仓库根加 `pnpm --dir adlo`）。

## 硬规则（不可跳过）

1. **版本号真源是 `adlo/rune-app/rune.conf.json`**（`package-rune.mjs` 读取它写入 `rune-manifest.json`），同步更新 `adlo/package.json` 的 `version`；`adlo/Cargo.toml` 的 workspace 版本是 crate 版本，**不动**。版本号为纯 `X.Y.Z`。
2. **正式发布只在 `main` 工作树分支执行**；`rune:release` 会拒绝非 main 工作树。tag 指向本机 HEAD，推送后 GitHub 与 Gitee 都要有同一 commit。
3. **发布打包前必须过全量门禁并获批准**：`pnpm --dir adlo run check:all`（先通知用户并获批准），以及 `cargo check -p adlo-rune --target wasm32-unknown-unknown` / `e2e:rune` 等受影响验证；用户明确说已自己跑过时按其指示豁免并在发版记录写明。
4. **正式发布版本号由你按 SemVer 判断推荐，最终由用户确认**；用户确认前不得改版本号、不得提交或推 tag。
5. **更新说明图与演示视频必须先获用户明确批准**：正式发布完成后立即停手询问；未批准不创建 `MediaWorkspace` 目录、不写源文件/候选表、不渲染、不采集制作。

## 版本号判定（SemVer）

版本号 `X.Y.Z` = `MAJOR.MINOR.PATCH`（SemVer 2.0.0）；详细判据与确认文案模板见 [references/versioning.md](./references/versioning.md)。

| 位 | 何时 +1 |
| --- | --- |
| **X**（MAJOR） | 宣布 `1.0` 后的不兼容公开契约变更；`0.x` 阶段保持 `0` |
| **Y**（MINOR） | 向后兼容的新功能；或 `0.x` 阶段不兼容的用户可见契约变更（Z 归零） |
| **Z**（PATCH） | 仅兼容的修复、优化、体验微调，无新功能、无契约变更 |

1. **取基准**：`git describe --tags --abbrev=0` 取上一个正式发布 tag；可跑 `pnpm --dir adlo run release:notes:collect -- --tag <tag>` 收集素材（内部候选，不直接贴给用户）。
2. **分类并计算**：只看最高位；内部重构、测试、文档不升位；拿不准时把较高位与较低位都交用户选。
3. **先推荐再等确认**：在普通助手消息正文给当前版本、建议 `X.Y.Z`、位与 1–3 条依据，问「确认用 X.Y.Z，还是要改成其它版本号？」并结束回合。确认前不动版本文件。

## 一次性准备

| 项 | 说明 |
| --- | --- |
| 签名种子 | `rune:release` / `rune:sign` 的 `--seed <base64 32-byte seed|@file>`；也支持 minisign secret key 载荷（64 字节取前 32 字节）；**必须与 `rune.conf.json` 的 `updater.pubkey` 匹配**（脚本校验不匹配即失败） |
| 公钥 | `adlo/rune-app/rune.conf.json` 的 `updater.pubkey`（minisign 公钥 base64） |
| Gitee 令牌 / GitHub CLI | 发布上传需要 `GITEE_TOKEN`（仓库读写 + 发行版权限）与 `gh auth status` 已登录；`rune:release` 只生成本地产物，上传由人工/命令执行 |
| 网络/磁盘 | `pnpm --dir adlo run probe:net`；发布构建建议剩余 ≥ 25 GB；`notices:check` 通过 |

私钥/种子丢失 = 已安装用户永远收不到更新；泄露 = 通道被接管。备份两份离线介质，不进仓库。

## 正式发布

1. **环境检查**：确认处于 `main` 工作树分支、`git status --short` 干净、`git pull --ff-only`；拉取 Gitee 用 `git fetch gitee main --no-tags`（避免 `--all --tags` 触发历史标签对象冲突）。按「版本号判定」把推荐目标发给用户确认；未确认前不进入下一步。检查 `release/latest.json` 是否落后于 Gitee `main`（落后先合并，避免推旧清单）。
2. **tag 预检**：`git ls-remote --tags origin vX.Y.Z` + Gitee 标签页；已存在且不是本次 HEAD 先删（GitHub `gh release delete vX.Y.Z --cleanup-tag`；Gitee 网页删）。
3. **门禁**：日常 `pnpm --dir adlo run check:fast` / `check:repo` / `cargo:clippy`；打包前 `pnpm --dir adlo run check:all`（先获批准）+ `cargo check -p adlo-rune --target wasm32-unknown-unknown` + `pnpm --dir adlo run e2e:rune`。修完红项再继续。
4. **改版本号（先获用户确认）**：编辑 `adlo/rune-app/rune.conf.json` 与 `adlo/package.json` 的 `version` 为确认的 `X.Y.Z`；核对 `Cargo.toml` workspace 版本未动。依赖有变化先 `pnpm --dir adlo run notices:generate` / `notices:check`。
5. **整理发布说明（自动收集 → 草稿 → 用户确认）**：
   1. **定区间**：`git describe --tags --abbrev=0` 取上一个 release tag，日期取 `git log -1 --format=%cI <tag>`；区间 `<tag>..HEAD`。没有 tag 时按「首个版本」处理并在草稿注明。
   2. **采集素材**：跑 `pnpm --dir adlo run release:notes:collect -- --tag <上一个正式 tag>` 并把报告读出来；再按 [references/release-notes.md](./references/release-notes.md) 复核关闭 issue、合并 PR、提交与进度摘要。来源缺口只写进 release commit 正文或发版记录，不写进用户可见草稿。长输出先重定向到临时文件再 read/grep。
   3. **逐条溯源**：每条 bullet 必须是相对上一个正式发布 tag 的用户可见变化；修复要证明缺陷行为在上一正式版可触发；本轮自引入又自修/撤回的不写。用 `git ls-tree` / `git log` / `git show` 核对旧版路径与行为。
   4. **写草稿**：中英双语（中文在前，`## English` 分界），每组一句摘要 + 轻量 emoji；每条一句话、同主题合并；去掉 merge/chore/版本号 bump；每种 ≤ 4000 字符；测试版两种语言写明「测试版本」。
   5. **交用户确认**：把草稿原样放在普通助手消息正文并结束回合，问「确认用这版，还是要改？」；确认前不写 `.release/notes.md`、不继续下一步。
   6. **演示视频需求预判（仅内部记录）**：草稿确认后按 [references/release-media.md](./references/release-media.md) §3 逐条做需求预判；结果只写发版记录 / release commit / `.release/media-preview.md`，不写进 notes、不创建媒体文件。
   - 落盘前用 `pnpm --dir adlo run check:release-notes -- .release/notes.md` 校验（双语言非空、4000 字上限）。
6. **提交 + 推送 + 打 tag**：
   ```powershell
   git add adlo/rune-app/rune.conf.json adlo/package.json
   git commit -m "chore(release): vX.Y.Z"   # 中文/多行用 git commit -F <文件>
   pnpm --dir adlo run push:both -- main
   git tag vX.Y.Z <release commit SHA>
   git push origin vX.Y.Z
   git push gitee vX.Y.Z
   ```
   推前先 `git fetch gitee main --no-tags && git merge gitee/main` 处理上一版清单提交；tag 推送只跑 tag-only 门禁。tag 推送会触发 GitHub 全量 CI；发布前确认该 tag CI 已绿（`pnpm --dir adlo run ci:status -- --watch --sha <sha> --branch vX.Y.Z` 或 `gh run watch`）。
7. **构建 / 暂存 / 安装包**（长命令输出落盘）：
   ```powershell
   pnpm --dir adlo run notices:check
   pnpm --dir adlo run rune:package:release
   pnpm --dir adlo run rune:nsis -- --package rune-app/package --build
   ```
   产物在 `adlo/rune-app/package/`：`adl-server.exe`、`adlo-rune.exe`、`adlo-media-session.exe`、`adlo-pdf-render.exe`、`ghostty-vt.dll`、`resources/`、`rune-manifest.json`、`rune-installer.nsi` 与 `Adlo-<ver>-setup.exe`；需本机 `makensis`（`--build` 才会构建安装包，不带 `--build` 只生成 `.nsi`）。先备份/移走同版本旧产物；缺二进制或 `rune-manifest.json` 会直接失败。
8. **签名 + 回验 + 双源清单**：
   ```powershell
   pnpm --dir adlo run rune:release -- --version X.Y.Z --installer rune-app/package/Adlo-X.Y.Z-setup.exe --seed @<seed-file> --notes-file .release/notes.md
   ```
   产出 `<installer>.sig`、`latest-gitee.json` / `latest-github.json`、`<installer>.sha256` 与 `rune-release.json`（`--host` 可只生成单源）；验签用 `pnpm --dir adlo run rune:verify-signature -- --installer <exe> --signature <file|base64>`（期望 `OK`）。失败时核对种子与 `rune.conf.json` 公钥、trusted comment 的 file/version。
9. **发布双源**：把 `Adlo-<ver>-setup.exe`、`.sig`、`.sha256` 上传到 GitHub Release（创建 tag `vX.Y.Z`）与 Gitee Release；GitHub Release 资产上传 `latest-github.json` 并重命名为 `latest.json`；把 `latest-gitee.json` 提交为仓库根 `release/latest.json` 并推到 Gitee `main`（默认分支必须为 `main`，客户端读 `raw/main/release/latest.json`）。清单下载 URL 必须与实际安装包文件名/路径一致。
10. **自检两个源**：核对 `https://github.com/K-irito02/Adlo/releases/latest/download/latest.json` 与 `https://gitee.com/K_irito/Adlo/raw/main/release/latest.json` 的 version/url/signature 与本地一致，安装包 HEAD 200；`release/latest.json` 提交并推回两端后 `git status` 干净。
11. **清单回合并**：`git fetch gitee main --no-tags && git merge --ff-only gitee/main`，再 `pnpm --dir adlo run push:both -- main`（publish/上传只更新远端，本地与 `origin` 落后一版）。
12. **安装冒烟**：不代为安装/不追问结果，只在用户主动要求时按其指示操作。
13. **记录**：版本、两个 Release 链接、SHA-256、验签时间写入发版记录/进度。
14. **更新说明图与演示视频：先征得用户批准（正式发布后只提示，不自动制作）**：正式 tag 已打、清单已并回后停止所有媒体物料动作；在普通助手消息正文报告发布完成并询问是否需要说明图/演示视频（可附内部预判摘要）；未获明确批准前不创建 `MediaWorkspace/projects/adlo/release-notes/vX.Y.Z/`、不写 README/候选表、不渲染、不采集制作。批准后按 [references/release-media.md](./references/release-media.md) 仅执行获批部分（说明图 `poster-render` 双比例过门禁；演示视频先交候选表请用户拍板再用 `video-shotcraft` 制作；实机采集不触碰安装版 `D:\Adlo\adlo-rune.exe` 与主工作树实例）。

## 只构建不发布（本地签名包）

- **版本号**：本地测试包沿用当前 `rune.conf.json` 版本，不改版本；只在 `main` 工作树分支构建（`rune:release` 也要求 main）。
- **构建**：`pnpm --dir adlo run rune:package:release` → `pnpm --dir adlo run rune:nsis -- --package rune-app/package --build`；将产物复制到 `.release/v<ver>-pre-<sha>/`（gitignored）作备份，不参与更新检查。
- **签名/验签**：`pnpm --dir adlo run rune:sign -- --installer <exe> --seed @<seed-file> --version <ver>` → `pnpm --dir adlo run rune:verify-signature -- --installer <exe> --signature <exe>.sig`，期望 `OK`；不要用线上清单校验本地包。
- **离线验签**：`rune:verify-signature` 只依赖 `rune.conf.json` 公钥与 `.sig`，可离线核对现有安装包；详细步骤见 [references/local-signature-verification.md](./references/local-signature-verification.md)。

## 必须守住的约束

- **只发稳定通道**：版本号只用 `X.Y.Z`；更新器只接受更高版本，坏包升下一版本重发，不删 Release 当回滚。
- **只发 NSIS**：MSI / 绿色包不参与自动更新。
- **Gitee 清单是仓库文件**：`raw/main/` 有 CDN 缓存；默认分支必须是 `main`。
- **清单 URL 与签名一致**：两份清单内容只有下载地址不同、签名相同；发布说明由 `check:release-notes` 校验。
- **不要手工只传 exe 建 Release**：页面正常但清单没更新，客户端永远收不到更新。
- **正式发布不需要性能遥测开关**：Rune 壳的发布构建不提供旧 Tauri/Vite 的 `VITE_ADL_PERF_*` 变量；旧 `perf-logs-*.jsonl` 不自动删除。

## 失败处置

| 现象 | 处置 |
| --- | --- |
| `rune:release` 报 `must run in the main worktree` | 切回 main 工作树分支再跑（不在 slot 工作树发布） |
| `seed does not match the configured updater public key` | `--seed` 与 `rune.conf.json` 公钥不匹配；核对私钥/种子与公钥，勿临时替换公钥 |
| 签名校验失败 / 缺 signature | 确认 `--seed` 正确且 `rune.conf.json` 公钥未变；重新运行 `rune:release` |
| `package-rune` 缺二进制或 DLL | 先 `cargo build` 对应 crate；确认 `resources/libghostty-vt/x64/ghostty-vt.dll` 存在；检查 `rune-manifest.json` |
| `rune:nsis` 缺 `makensis` 或构建失败 | 安装 NSIS 并确认 `makensis` 在 PATH；不带 `--build` 只生成 `.nsi` 不构建 |
| `rune:nsis` 缺 `rune-manifest.json` | 先跑 `rune:package:release` 生成暂存目录 |
| `check:release-notes` 失败 | 按提示修双语分界、非空与 4000 字上限；修完重跑 |
| Gitee 清单已更新但客户端无更新 | 确认默认分支 main、raw 缓存等待 1–2 分钟、清单 version/url/signature 与实际文件一致 |
| tag 已存在但 Release 不存在 | `gh release create` 会复用旧 tag；先删 tag 再发 |
| 构建或门禁报 `SAFE_DELETE_BULK_CONFIRM_REQUIRED` | 宿主拦批量删除；用改名/移到备份目录代替批量删除 |
| `gh` 登录超时 / 未登录 | `gh` 不读 git `http.proxy`；设 `HTTPS_PROXY`/`HTTP_PROXY` 后 `gh auth login` |
| `rune:package` 报 `target/debug/adl-server.exe is locked` | 先结束本工作树 dev 实例（`adlo-rune` / `adl-server`），再重试 |
| 磁盘不足 | `pnpm --dir adlo run worktree:disk` 看体积 → `-- --only <槽> --clean`；保留 release 产物时只清 debug |
| `notices:check` 失败 | 依赖变化后 `notices:generate` 并提交 `rune-app/notices/` 生成物 |

## 自检清单

- [ ] 版本号按 SemVer（上一个正式 tag 以来的用户可见变更）判定并获用户确认；`rune.conf.json` + `adlo/package.json` 一致，`Cargo.toml` 未动
- [ ] 分支正确、HEAD 已推送；tag 已建并推到两个远程且指向本次 HEAD；GitHub CI 已绿
- [ ] Gitee 清单提交已并回本地 `main` 并推送到 `origin`
- [ ] `check:all` + wasm32 check + `e2e:rune`（或用户豁免）完成并留记录；`notices:check` 通过
- [ ] `rune:package:release` + `rune:nsis -- --package rune-app/package --build` 产出新鲜；`rune:release` 产出的 `.sig`、双源 `latest-*.json`、`.sha256` 存在且 `rune:verify-signature` 通过
- [ ] 更新内容由上次 tag 至今的 issue + PR + 提交收集，每条 bullet 相对上一正式版可验证；草稿经用户确认后才写入 notes；来源缺口只进内部记录
- [ ] notes 中英双语（中文在前、`## English` 分界）、每种 ≤ 4000 字符
- [ ] 草稿确认后已输出演示视频需求预判（仅内部记录，未创建媒体目录/文件）
- [ ] 正式发布后仅提示并询问说明图/演示视频，未自动开工；如获批仅按批准范围执行
- [ ] 记录版本、链接、SHA-256、验证时间
