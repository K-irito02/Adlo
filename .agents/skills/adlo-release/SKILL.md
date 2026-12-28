---
name: adlo-release
description: 发布 Adlo 桌面应用的新版本——按 SemVer 判断并建议版本号（经用户确认后同步三处版本号）、GitHub + Gitee 双源 Release、minisign 签名、NSIS 安装包与 latest.json 清单，并用 verify 自检两个更新源；写发布说明前自动收集上次发布以来关闭的 issue、合并的 PR 与提交，整理成简洁友好的更新内容并交用户确认；发布说明确认后做演示视频需求预判（仅内部记录）；正式发布后仅提示说明图与演示视频产线并询问，未经用户明确批准不得制作更新说明图或演示视频；也覆盖只构建不发布的本地签名包与离线验签。当用户说「发版 / 发布新版本 / 打个 tag / 升版本号 / 该升哪个版本 / 版本号怎么定 / 同步 Gitee / 补发 Release / 只构建不发布 / 客户端收不到更新 / 检查更新清单 / 整理发布说明 / 生成发布说明 / 更新内容 / 发版文案 / 更新说明图 / 版本演示视频」时使用。
---

# Adlo 发版（本地脚本版）

依据 [ADR-0026](../../../docs/adr/0026-app-update-via-official-updater-dual-source.md)、
[ADR-0027](../../../docs/adr/0027-update-install-without-confirmation-dialog.md)、
[ADR-0028](../../../docs/adr/0028-local-release-scripts-only.md)；发布前法务核验仍以 `RELEASE-CHECKLIST.md` 为准。

## 硬规则（不可跳过）

1. **版本号真源是 `adlo/src-tauri/tauri.conf.json`**。`release:bump` 同步**三处**（tauri.conf + 两个 `package.json`）；
   `adlo/Cargo.toml` 的 workspace 版本是 crate 版本，**脚本刻意不动**——改它会让全部 crate 重编。
2. **tag 指向本机 HEAD**。`release:publish` 默认拒绝脏树；bump 后必须 **commit + push**，GitHub 与 Gitee 都要有该 commit。
   不要用 `--allow-dirty`：tag 会钉在不含新版本号的提交上。
3. **发布打包前必须过全量门禁并获批准**。日常 affected 检查不能替代 `check:all` + 双端验证；
   [quality-gates.md](../../rules/quality-gates.md) 要求先通知用户并获批准，不得自行执行。
   **豁免支**：用户明确说「已自己跑过 `check:all` / 双端验证」时按其指示跳过，
   不再重复确认、也不在收尾时追问；在发版记录里写一句「用户豁免」即可。
4. **正式发布的版本号由你按 SemVer 判断推荐，最终由用户确认**。按上一个正式发布 tag 以来的**用户可见变更**判断该升 X/Y/Z
   （规则见下节），把推荐号、理由与必要备选放进**普通助手消息正文**并结束回合，问用户
   「确认用 X.Y.Z，还是要改成其它版本号？」；**用户确认前不得执行 `release:bump`、不得提交或推 tag**
   （用户已在请求中给出明确版本号时视为已确认；若与 SemVer 判断不一致，先指出差异再按用户指定的号执行）。
   版本选择依据可写入发版记录 / release commit 正文。
5. **只在 `main` 工作树分支构建/发布**（本地测试包沿用当前版本，不 bump；脚本会拒绝 slot 工作树并给出应切换路径）。
6. **更新说明图与演示视频必须先获用户明确批准**：正式发布完成后（tag、publish、verify、清单回合并）立即停手并询问；**不得自动**在 `MediaWorkspace` 创建版本目录、写源文件或候选表、渲染说明图、采集/制作演示视频。用户只批准其中一项时只做该项；未批准不制作。

## 版本号判定（SemVer）

版本号形如 `X.Y.Z` = `MAJOR.MINOR.PATCH`（SemVer 2.0.0）。脚本只校验格式、三处一致与 tag 匹配；
**升哪一位由你依据变更内容判定并交给用户确认**。详细判据、取证命令、反例与确认文案模板见
[references/versioning.md](./references/versioning.md)。

| 位 | 何时 +1 | 当前 `0.1.10` 的变化 |
| --- | --- | --- |
| **X**（MAJOR） | 宣布 `1.0` 后的不兼容公开契约变更；`0.x` 阶段保持 `0`，不用 X 承载破坏性变更 | 仅 1.0 里程碑：`1.0.0`（Y、Z 归零） |
| **Y**（MINOR） | 向后兼容的**新功能**；或 `0.x` 阶段不兼容的用户可见契约变更（旧数据/设置/插件旧版不可用） | `0.2.0`（Z 归零） |
| **Z**（PATCH） | 仅向后兼容的**修复、优化、体验微调**，无新功能、无契约变更 | `0.1.11` |

1. **取基准**：以上一个**正式发布** tag（`git describe --tags --abbrev=0`；不看本地 `v<ver>-pre-*` 测试包）到 HEAD
   的变更为准；可提前跑 `release:notes:collect -- --tag <tag>`，按 issue / PR / 提交 / 进度摘要归纳用户可见变化。
2. **只升最高位一次**：有用户可见新功能或不兼容契约 → MINOR（`0.x`）；只有修复/优化 → PATCH；
   内部重构、chore、测试、文档不升位。多类并存取最高位并归零低位；拿不准是否不兼容时标明分歧，
   把较高位与较低位交用户选，不要默默按低一档。
3. **先推荐再等确认**：在普通消息正文给出当前版本、建议 `X.Y.Z`、所在位（X/Y/Z）、1–3 条变更依据，
   然后问「确认用 X.Y.Z，还是要改成其它版本号？」并结束回合。**确认前不碰第 4 步的 `release:bump`。**
4. 历史 tag `v0.1.0..v0.1.10` 全都只升过 Z，但那只是历史不是规范：有用户可见新功能的发布按 SemVer 应升 Y（`0.2.0`）。

## 一次性准备

| 项 | 说明 |
| --- | --- |
| 签名私钥 | `TAURI_SIGNING_PRIVATE_KEY`（内容或路径）→ `TAURI_SIGNING_PRIVATE_KEY_PATH` → 默认 `%USERPROFILE%\.tauri\adlo.key`；公钥在 `tauri.conf.json` 的 `plugins.updater.pubkey` |
| 签名密码 | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`（环境或 HKCU；`setx` 后无需重开终端） |
| Gitee 令牌 | `GITEE_TOKEN`（仓库读写 + 发行版权限；长度是外部易变事实，不写死） |
| GitHub CLI | `gh auth status` 已登录 |
| 网络/磁盘 | `pnpm --dir adlo run probe:net`（release 脚本自动读取 git `http.proxy` 并以 `NODE_USE_ENV_PROXY=1` 重启自身，无需手工配代理环境变量）；release 构建建议剩余 ≥ 25 GB |

私钥丢失 = 已安装用户永远收不到更新；泄露 = 通道被接管。备份两份离线介质，别进仓库。

## 正式发布

1. **环境**：先运行 `pnpm --dir adlo run release:preflight`（只读检查三处版本、`release/latest.json` 是否落后于 Gitee `main`、Git/双远程、签名配置、磁盘与旧产物——旧产物会逐个列出路径；并用与 verify 相同的 Node fetch 路径探测 GitHub/Gitee 发布端点，代理配置异常会在此提前阻塞）；确认处于 `main` 工作树分支、`git status --short` 干净、`git pull --ff-only`；`dev:stop`。随后按「版本号判定（SemVer）」把推荐目标发给用户确认，确认后得到本次 `X.Y.Z`（tag `vX.Y.Z`）再进入第 2 步；未确认前不进入第 2 步的 tag 删除与 bump。
   清单比较以 Gitee `main` 为准：本地清单停在上一个已发布版本是正常状态，bump 后重跑 preflight 仍应通过；只有本地清单低于 Gitee `main` 才报未合并。
   拉取 Gitee 用 `git fetch gitee main --no-tags`：`git fetch --all --tags` 会因本地与 Gitee 的 `models-v1` 标签对象不同被拒（该标签不可覆盖）。
2. **tag 预检**：`git ls-remote --tags origin vX.Y.Z` + Gitee「标签」页。已存在且不是本次 HEAD 就先删
   （GitHub `gh release delete vX.Y.Z --cleanup-tag`；Gitee 网页删），否则 `gh release create` 会复用旧 tag。
3. **门禁**：日常 `pnpm --dir adlo/frontend run check:changed` + `pnpm --dir adlo run cargo:clippy`；
   打包前 `pnpm --dir adlo run check:all` + 双端验证，**先获用户批准**。
   **双端验证（发布态最小完成标准，证据写入发版记录）**：
   1. 浏览器：先设 `$env:VITE_ADL_SKIP_FIRST_RUN='1'`（仅 DEV 生效，跳过首次运行准备）再 `pnpm --dir adlo run dev:preview`，然后跑 `pnpm --dir adlo run dev:wait -- --mode preview` 等就绪（输出 `[dev:wait] ready mode=preview url=... health=ok`；`dev:preview` 不打印 `[adl-run] frontend ready`，判据是 marker + Vite 端口 + ad-server `/health`），`node adlo/scripts/ui-probe.mjs --url <URL> --wait-for "#app .adl-rightpanel" --selector "#app .adl-shell" --props display,width,height --eval-json "({ rightPanel: Boolean(document.querySelector('#app .adl-rightpanel')), textLen: (document.body.innerText || '').trim().length })"` 读到壳尺寸且右侧面板/正文已挂载（只等 `#app .adl-shell` 会在启动层/空壳就返回假通过）；
   2. 桌面：`pnpm --dir adlo run dev:tauri`（安装版运行中或需隔离数据/调试端口时加 `ADL_INSTANCE_ID=<临时名>`），然后跑 `pnpm --dir adlo run dev:wait -- --mode tauri --timeout 300000` 等到前端与自有 CDP 就绪（输出 `[dev:wait] ready mode=tauri url=... cdp=<端口> owner=<归属>`；`[adl-run] cdp=` 在桌面编译/窗口加载前就会打印，不能单凭它连接），`node adlo/scripts/ui-probe.mjs --attach <端口> --wait-for "#app .adl-rightpanel" --selector "#app .adl-shell" --props display,width,height --eval-json "({ rightPanel: Boolean(document.querySelector('#app .adl-rightpanel')), textLen: (document.body.innerText || '').trim().length })"` 同上；
   3. 对照本次发布说明的新功能/修复抽检 1–2 项，确认两端行为一致；抽检用单个 `--eval-json-file` 脚本完成交互与断言（spawn 模式每次新临时 profile，状态不跨调用保留），模板与示例见 [references/dual-surface-probe.md](./references/dual-surface-probe.md)；
   4. `pnpm --dir adlo run dev:stop` → `dev:status` 确认端口释放。启动与排障细节见技能 `run-project-surfaces`。
4. **升版本号（三处；先获用户确认）**：仅当目标号已通过版本确认门（或用户在请求里明确指定）才执行：
   ```powershell
   pnpm --dir adlo run release:bump -- X.Y.Z
   ```
   核对三处版本都为确认的 `X.Y.Z`；`Cargo.toml` 仍是旧值（crate 版本，不随发版变），这是对的。
   用户确认的号码与推荐不同时以用户为准（先用一句话说明差异）；确认前不得运行 `release:bump`。
   依赖有变化时先 `notices:generate` 并提交生成物（`release:build` 会离线复核）。
5. **整理发布说明（自动收集更新内容 → 草稿 → 用户确认）**：文案只从这里出，依次做五件事：
   1. **定区间**：`git describe --tags --abbrev=0` 取上一个 release tag（如 `v0.1.0`），`git log -1 --format=%cI <tag>` 取它的时间；比较区间是 `<tag>..HEAD`，issue / PR 从该日期（保险起见往前一天，避免时区漏项）算起。仓库没有任何 tag 时按「首个版本」处理，日期取首个提交（`git log --reverse --format=%cI | Select-Object -First 1`），并在草稿里注明。
   2. **采集素材**：先跑 `pnpm --dir adlo run release:notes:collect -- --tag <上一个正式 tag>`，它把区间提交、GitHub 查询结果/空结果、区间内进度摘要与状态、改动路径及旧版存在性写成 UTF-8 临时报告（默认 `%TEMP%/release-notes-collect-<tag>.md`，路径见 stdout），再用 `read` 读取。也可按 [references/release-notes.md](./references/release-notes.md) 逐条复核四条来源——
      - 关闭的 issue：`gh issue list --search "closed:>=YYYY-MM-DD -label:ci-failure"`（`gh search issues` 在本机报错）；
      - 合并的 PR：`gh pr list --state merged --search "merged:>=YYYY-MM-DD"`；
      - 区间提交：`git log <tag>..HEAD --pretty=format:"%h %s"` 落盘再 read；
      - 事项摘要：`docs/root-cause-to-close/YYYY-MM/README.md` 与 `docs/architecture/deepening/YYYY-MM/README.md` + 本期 progress 的「根因/修复」。
      查不到就只用能查到的来源归纳；来源缺口只写进 release commit 正文或发版记录，**不写进用户可见的发布说明草稿**。长输出先重定向到临时文件再用 `read` / `grep` 读取，不要用 `Get-Content` / `Select-String` / `git grep`（本机拒绝）。
   3. **逐条溯源**：每条 bullet（新功能 / 修复 / 优化）都要证明是相对上一个**正式发布** tag 的用户可见变化；本地同版本测试包（如 `v0.1.7-pre-*`）不算参考基准。
      「修复」必须证明缺陷**行为**在上一个正式版可触发，不只是旧版有相关代码；本轮自引入又自修/撤回的回归（含本地测试版专属后关闭的特性）所有分组都不写，净产出才改写进「优化」。判据见参考文档 §3。
      查法：先用 `git ls-tree` 确认路径在旧版存在，再 `git log --oneline <tag>..HEAD -- <文件>` 看触发路径是否本轮引入/改动，并把旧版文件 `git show <tag>:<文件>` 落盘确认行为（路径写错时 `git log` 只给空输出，与「该 tag 没有这个文件」无法区分）。
   4. **写草稿**：按参考模板写**中英双语**——中文在前，`## English` 单独一行作分界（客户端只展示对应语言）；每种语言一句摘要 + 轻量 emoji 分组，只写用户可感知的变化；每条一句话、同主题合并，去掉 merge / chore / 版本号 bump；每种 ≤ **4000 字符**；测试版两种语言都写明「测试版本」。
   5. **交用户确认**：把草稿**原样放在普通助手消息正文**展示给用户并结束回合，问「确认用这版，还是要改？」（不要只把草稿/确认藏在 `question` 工具调用里）；**确认前不要写入 `.release/notes.md`，也不要继续第 6 步**。用户提出修改就改完再展示一次，确认后才落盘（`.release/notes.md` 已 gitignore）。
   6. **演示视频需求预判（自动，仅内部记录）**：草稿经用户确认后，立即按 [references/release-media.md](./references/release-media.md) §3 对中文条目逐条做演示视频需求预判并给出版本级结论；结果只写发版记录 / release commit 正文或 `.release/media-preview.md`（内部记录），**不写进 `notes`、不改变确认门、不创建 `MediaWorkspace` 目录或任何媒体文件、不启动采集或渲染**。若本次只是「整理发布说明」不走完整发版，预判结论连同后续交接方式一并告知用户。
   **正式发布必须传 `--notes-file`**；`release:publish` 用 `check:release-notes` 校验分界、双语言非空与 4000 字上限。
6. **提交 + 推送 + 打 tag**：
   ```powershell
   git add adlo/src-tauri/tauri.conf.json adlo/package.json adlo/frontend/package.json
   git commit -m "chore(release): vX.Y.Z"
   pnpm --dir adlo run push:both -- main
   ```
   `push:both` 一次推两端、门禁只跑一遍并校验两端 SHA；门禁输出过长时落盘再读 tail。
   来源缺口、用户豁免等发布记录可写进 release commit 正文（提交信息含中文时用 `git commit -F <文件>`，避免 shell 编码问题）；不写进用户可见的发布说明。
   **Gitee 必须在 publish 之前有同一 commit**；本机 `main` 通常落后 Gitee 那个清单提交，
   推分支前先 `git fetch gitee main --no-tags && git merge gitee/main`。

   再**建 tag 并推两端**（publish 硬校验三处 tag 都存在且指向 HEAD）：
   ```powershell
   git tag vX.Y.Z <本次 release commit 的短 SHA>
   git push origin vX.Y.Z
   git push gitee vX.Y.Z
   ```
   tag 推送只跑 tag-only 门禁；仍逐条推，避免连跑两次 push 的偶发失败。
   tag 推送会触发 GitHub 全量 CI（`CI / full gate (check:all)`）；**`release:publish` 前确认该 tag 的 CI 已绿**
   （`pnpm --dir adlo run ci:status -- --watch --sha <tag 指向的提交> --branch vX.Y.Z` 会显示已耗时与当前 job/step，
   或直接 `gh run watch`）。失败且尚未创建 Release 时按「失败处置」在 `main` 修复并重指 tag；已建 Release 后不重指 tag。
7. **构建 + 签名**（长命令，输出落盘）：
   ```powershell
   pnpm --dir adlo run release:build:log
   pnpm --dir adlo run wait:logged -- --name release-build
   ```
   先移走同版本旧产物：把 `adlo/target/release/bundle/nsis/Adlo_<ver>_x64-setup.exe` 与 `.exe.sig` 移到备份目录
   （用移动，不做批量删除；脚本只检查存在性，不检查新鲜度）。产物 `Adlo_<ver>_x64-setup.exe` + `.sig`；
   必须看到 `installer hooks verified`；缺 `.sig` 停止发布。构建日志应出现
   `auto perf telemetry: disabled for official release`（正式发布自动遥测能力在编译期关闭，见 ADR 0056）；
   若出现 `local test capability allowed` 说明构建通道/环境异常，停止发布。本地密码学验签见
   [references/local-signature-verification.md](./references/local-signature-verification.md)。
8. **发布双源**：
   ```powershell
   pnpm --dir adlo run release:publish -- --tag vX.Y.Z --notes-file .release/notes.md
   ```
   GitHub 上传 exe/sig/latest.json/SHA256SUMS.txt → Gitee 建 Release + 传 exe/sig/SHA256SUMS.txt →
   contents API 提交 `release/latest.json` 到 Gitee **默认分支**。默认分支必须是 `main`（客户端读 `raw/main/`）。
9. **自检两个源**：
   ```powershell
   pnpm --dir adlo run release:verify -- --tag vX.Y.Z
   ```
   两行 `OK`。**边界**：不验签、不验 tag 指向、不验 Gitee 附件集合。
10. **清单回合并**：verify 通过后执行 `git fetch gitee main --no-tags && git merge --ff-only gitee/main`，再 `pnpm --dir adlo run push:both -- main`（publish 只更新 Gitee 清单，本地与 `origin` 落后一版；下一轮 preflight 依赖这个对齐）。
11. **安装冒烟已实测通过，不再重做**：2026-12-13 用户在 v0.1.5 上验证过——关闭与开启代理两种网络
    都能下载并安装新版本。此后发版到 verify 两行 `OK` 即结束，**agent 不代为安装、不在收尾提示里
    提醒、也不追问结果**；只在用户主动要求时再按其指示做。
12. **记录**：版本、两个 Release 链接、SHA-256、verify 时间。
13. **更新说明图与演示视频：先征得用户批准（正式发布后只提示，不自动制作）**：正式 tag 已打、清单已并回后，**停止所有媒体物料动作**。在普通助手消息正文报告发布完成，并询问用户是否需要制作更新说明图 / 演示视频（可附内部预判摘要或推荐）；**未获用户明确批准前**不创建 `MediaWorkspace/projects/adlo/release-notes/vX.Y.Z/`、不写 README/候选表/源文件、不渲染说明图、不建 `videos/`、不采集不制作。用户明确批准后，仅执行获批部分，按 [references/release-media.md](./references/release-media.md) 执行：
    - 核对文案真源 `release/latest.json` 的 `version` 等于本次 `X.Y.Z`（取 `main` 清单提交 / Gitee `raw/main` 版本，**不取 tag 上仍是旧版的 `latest.json`**）；
    - **说明图（用户批准后）**：按 `release-notes-guide.md` 用 `poster-render` 管线产出 16:9 + 3:4 说明图，过 `check-layout` 与 `check-media --banding` 并肉眼验收，更新系列索引并在媒体仓提交源文件（不自动 push）；
    - **演示视频（用户批准后）**：输出覆盖全部条目的候选表（能否实机演示 / 演示设想 / 推荐度与理由 / 建议时长）与版本级结论（建议做 / 可选做 / 建议不做），落盘 `MediaWorkspace` 的 `projects/adlo/release-notes/vX.Y.Z/README.md`；在普通消息正文给出 Agent 推荐清单请用户拍板具体条目，批准后才用 `video-shotcraft`（共同创作模式）制作；具体条目未批准不建 `videos/`；
    - **实例隔离**：任何实机采集只用 slot-2 dev 实例后台离屏（`tools/dev-window.py`），不触碰安装版 `D:\Adlo\adlo.exe`（`com.adlo.app`）与主工作树实例；若机器无 MediaWorkspace 目录则如实报告并交付文本候选表。

## 只构建不发布（本地签名包）

- **版本号**：本地测试包沿用当前 `tauri.conf.json` 版本，**不 `release:bump`**；只有正式发布才按 SemVer 判定并升位（见 `references/versioning.md`）。
- **工作树**：只在 `main` 工作树分支构建；在 slot 工作树时按报错路径切回 main 工作树再跑。
- 自动性能遥测在本地测试构建（ADR 0060）：本地签名测试包**默认开启**（构建期 `VITE_ADL_PERF_TELEMETRY_DEFAULT=1`，直接启动即每 10s 采样并写 `perf-logs-*.jsonl`，无需启动参数；`ADL_PERF_TELEMETRY=1` / `--perf-telemetry` 仍兼容，需停止可 `window.__adlPerf.stop()`）；dev 预览仍显式 opt-in；正式发布构建编译期关闭自动遥测能力。
- 一条命令完成旧包备份、构建、验签与按提交 SHA 归档（长构建用 `:log` 包装再 `wait:logged`）：
  ```powershell
  pnpm --dir adlo run release:preflight:local
  pnpm --dir adlo run release:build:local:log
  pnpm --dir adlo run wait:logged -- --name release-build-local
  ```
  命令要求工作区干净；它会备份旧包、构建、本地验签，并按提交 SHA 归档到
  `ADLO_BUILD_ARCHIVE_ROOT`（默认 `E:/AI-DIGITAL-LIFE/Adlo-builds`）下的 `v<ver>-pre-<sha>/`，
  该目录不参与更新检查。
- 单独验签：`pnpm --dir adlo run release:local:verify`，期望 `SIGNATURE_OK= true`。确认 `.exe`/`.sig` 时间戳与 `trusted comment` 里的 `file:`/`timestamp`；**不要跑 `release:verify`**（它读线上清单，未发布必失败且不验签）。
- 安装试用：运行 setup → 关于页版本正确 → 启动应用。已由用户实测通过（v0.1.5），
  agent 不主动提示；未发布时应用内「检查更新」没有线上源，属预期。
- 数据根：安装版用 `%APPDATA%\com.adlo.app`，与 dev 工作树的 `.adl-instance` 隔离；长期试用前重新添加工作区/书签，或先迁移数据根。

## 必须守住的约束

- **只发稳定通道**：`publish --prerelease` 直接拒绝；版本号只用 `X.Y.Z`。`releases/latest` 会跳过预发布
  （有旧正式版时回退到它，不是必然 404）。
- **版本号单调递增**：已发布号码不可复用或降级（客户端更新器只接受更高版本）；坏包升下一版本重发，不删 Release 当回滚。
- **只发 NSIS**：MSI / 绿色包不参与自动更新，会产生两份安装记录。
- **Gitee 清单是仓库文件**：`raw/main/` 有 CDN 缓存；默认分支必须是 `main`；刚提交后等 1–2 分钟。
- **Gitee 附件有大小上限**：超限先查配额，不要改成分片。
- **密钥轮换**：先发「新旧双公钥、旧私钥签名」的桥接版，再切新密钥。
- **不要手工只传 exe 建 Release**：页面正常但清单没更新，客户端永远收不到更新。
- **`models-v1`（模型）不可删不可覆盖**：换 tag 重发；本地与 Gitee 的同名标签对象不同，拉取 Gitee 用 `git fetch gitee main --no-tags`，不要用 `git fetch --all --tags` 触发标签覆盖检查
- **正式发布自动性能遥测必须关闭**：`release.mjs build` 强制 `VITE_ADL_PERF_TELEMETRY_ALLOWED=0` 与 `VITE_ADL_PERF_TELEMETRY_DEFAULT=0`（正式发布编译期无自动遥测能力，即使环境误设也覆盖）；`release:build:local` 允许能力且默认开启（`DEFAULT=1`，无需启动参数）。不要为了测试把正式发布构建改成允许自动遥测，也不要把 `ADL_PERF_TELEMETRY=1` 写进持久设置。旧版遗留 `perf-logs-*.jsonl` 不自动删除；清理时只删对应日志目录里的 `perf-logs-*.jsonl`（数据根 `logs/` 或本地预览 `<app dir>/.adl-logs/`）。

## 失败处置

| 现象 | 处置 |
| --- | --- |
| 磁盘不足（`disk free … below required`） | `pnpm --dir adlo run worktree:disk` 看各槽体积 → `-- --only <槽> --clean`；要保留 release 产物时只清 debug：`cargo clean --profile dev --manifest-path <wt>/adlo/Cargo.toml` |
| 推 Gitee 分支 non-fast-forward | 落后 Gitee 的清单提交：`git fetch gitee main --no-tags && git merge gitee/main` 后再推。`push:both` 现在推之前就用 `ls-remote` 判落后/分叉，命中会**不跑门禁**直接退出并打印该命令 |
| preflight 报 `release/latest.json says X but Gitee main says Y` | 上一版 publish 的清单提交没并回本地：`git fetch gitee main --no-tags && git merge gitee/main`。带旧清单推送会把 Gitee `raw/main` 更新源降级，`release:verify` 看不出来。注意：清单 X 与当前应用 Y 不同本身不是错——bump 后本地清单停在上一个已发布版本属正常，只有本地清单低于 Gitee `main` 才需要合并 |
| `push:both` 说「两端都已在目标提交上」 | 正常：没有可推内容，门禁也没跑。确认本地确有新提交后再看 |
| 构建或门禁报 `SAFE_DELETE_BULK_CONFIRM_REQUIRED` | 宿主拦批量删除；`release:build` 已先把 `frontend/dist` 改名移出，别处用 rename 代替 delete（[agent-products.md](../../../docs/agents/agent-products.md)） |
| `gh` 登录超时 / 未登录 | `gh` 不读 git 的 `http.proxy`：设 `HTTPS_PROXY` / `HTTP_PROXY` 后 `gh auth login`；`release:preflight` 已检查登录与 `GITEE_TOKEN` |
| `release:verify` 报 `fetch failed` 但 `gh`/`git` 正常 | release 脚本会自动读取 git `http.proxy` 并以 `NODE_USE_ENV_PROXY=1` 重启自身；若仍失败，设 `HTTPS_PROXY` / `HTTP_PROXY` 后重跑（Node fetch 不自动读 git 代理，`release:preflight` 的网络探测本应提前报出） |
| 双端验证 `ui-probe --attach` 报 `CDP target not ready` 或等待超时 | 桌面仍在编译/窗口未加载：先跑 `pnpm --dir adlo run dev:wait -- --mode tauri --timeout 300000`（预览用 `--mode preview`）等到 `[dev:wait] ready` 后再 probe；不要凭 `[adl-run] cdp=` 出现就连接 |
| gh 查不到关闭 issue / 合并 PR | 先 `gh auth status`；确认 `closed:>=` / `merged:>=` 用的是 tag 日期往前一天；仍为空就只用 `git log` 归纳，并把来源缺口写进 release commit 正文或发版记录（不写进用户可见的发布说明） |
| 仓库还没有 tag（首版） | 日期取首个提交，草稿注明「首个版本」；不要编造「相比上版」的措辞 |
| 版本号拿不准 / 变更跨多类 | 按最高位升一次并归零低位；把分歧与较高/较低两个候选写明交用户选，确认前不要 bump |
| 用户确认的号码与推荐不同 | 以用户指定为准；未 bump 时直接按新号执行，已 bump 则重跑 `release:bump -- <新号>` 并核对三处（尚未建 tag 不受影响） |
| 脚本报 `must run in the main worktree on branch "main"` | 按报错路径切回 main 工作树分支后重跑（不在 slot 工作树构建/发布） |
| tag 已存在但 Release 不存在 | `gh` 会复用旧 tag；先删 tag 再发 |
| tag 推送后的 CI 全量门禁失败（尚未 publish / 建 Release） | 在 `main` 修复并提交、推送到两端；`git tag -f vX.Y.Z <新 HEAD>` 后分别 `git push --force origin vX.Y.Z`、`git push --force gitee vX.Y.Z`，等新 tag 的 CI 全绿再 `release:publish`。`release:publish` 报 `local tag vX.Y.Z points to …, expected HEAD` 且提示 `No Release exists yet` 即此情形（仅未建 Release 时可重指；已建 Release 不可重指 tag） |
| GitHub 成功、Gitee 失败 | **不重跑 publish**：① 确认 Gitee 有该 commit；② 网页建 Release（target `main`）；③ 传 `Adlo_X.Y.Z_x64-setup.exe`、`.exe.sig`、`.release/vX.Y.Z/gitee/SHA256SUMS.txt`；④ 把 `.release/vX.Y.Z/gitee/latest.json` 提交到 Gitee `release/latest.json`；⑤ 重跑 verify |
| Gitee Release 已建 / 附件不全 / 重试 400/409 | 只补缺附件与清单，不再 create |
| verify 版本不符 | 先确认默认分支 `main` 与 raw 文件存在 → 等缓存 1–2 分钟 → 查令牌权限 |
| verify HEAD 非 200 | 附件没传成功或文件名与清单不一致 |
| build 缺密钥/密码 | 查三种密钥入口与 HKCU 密码；`setx` 后无需重开终端 |
| publish 缺 `signature` | `createUpdaterArtifacts` 失效或产物被清；不是密钥问题（build 前已校验） |
| `installer.nsi` 缺 hooks | 恢复配置重建，否则升级被 `adl-server.exe` 锁 |
| `.sig` 是旧包 | 构建前没清同版本旧产物；重建并核对 `trusted comment` |
| 包坏了 | 客户端只接受更高版本：bump 下一版重发；不要把删 Release 当回滚 |

## 自检清单

- [ ] 版本号按 SemVer（上一个正式 tag 以来的用户可见变更）判定并获用户确认；低位归零正确、未复用旧号
- [ ] 分支正确、HEAD 已推送；tag 已建并推到两个远程，三处都指向本次 HEAD
- [ ] Gitee 清单提交已并回本地 `main` 并推送到 `origin`（本地与 `gitee/main` 对齐）
- [ ] 三处版本一致且等于用户确认的 `X.Y.Z`；`Cargo.toml` 未动
- [ ] `check:all` + 双端验证通过并获批准（双端按第 3 步最小完成标准留证据；中断后用 `node scripts/check-all.mjs --from <step>` 续跑）
- [ ] 依赖有变化时 `notices:check` 通过
- [ ] `setup.exe` + `.sig` 为本次产出；verify 两行 `OK`
- [ ] 更新内容由上次 tag 至今的 issue + PR + 提交收集，**每条 bullet 都是相对上一个正式发布 tag 的用户可见变化**（修复证明缺陷行为在上一正式版可触发；本轮自引入又自修/撤回及本地测试版专属后关闭的行为不写进任何分组），草稿经用户确认后才写入 notes；来源缺口写在 release commit 正文或发版记录，不写进 notes
- [ ] notes 为中英双语（中文在前、`## English` 分界）、每种语言摘要可独立成句且 ≤ 4000 字符、性质写明、分组排版美观
- [ ] 草稿确认后已自动输出演示视频需求预判（仅内部记录，未混入 notes，未创建 MediaWorkspace 目录或文件）
- [ ] 正式发布后仅提示并询问更新说明图 / 演示视频制作，未自动开工；如获用户明确批准，仅按批准范围完成（说明图双比例过门禁；演示视频候选表经用户拍板具体清单，未批准未建 `videos/`）；全程未触碰安装版 Adlo
- [ ] 记录版本、链接、SHA-256、验证时间
- [ ] 正式发布构建日志含 `auto perf telemetry: disabled for official release`（无本地测试能力提示）；本地测试包默认开启自动遥测（构建日志 `local test build enabled by default`，直接启动即写 `perf-logs`，需停止可 `window.__adlPerf.stop()`）；旧 `perf-logs` 未自动删除（如需清理见上文路径）
