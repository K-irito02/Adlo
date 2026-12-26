---
name: parallel-branch-development
description: 多会话 / 多 agent 并行开发本仓库时使用：开工环境自检、新建或复用分支工作树、执行隔离与保留约定。用户要求并行开发、开新分支工作树、复用旧工作树，或同时运行多个开发会话时加载。
agent_created: true
---

# 并行分支开发

> 仓库：`E:\AI-DIGITAL-LIFE\SourceWorkspace`　｜　模型：**一分支 = 一工作树 = 一会话**
>
> 本技能是并行开发流程的**唯一真源**。
> 用法：开工先读 §1–§2，动手前读 §3，提交前读 §4–§5，报错先查 §7。
> 真相优先级：`git` 实测 > `.sessions` 注册表 > 本技能示例 > 目录名。

---

## 1. 概念与不变量

| 术语     | 含义                                                                                       |
| -------- | ------------------------------------------------------------------------------------------ |
| 主工作树 | `E:/AI-DIGITAL-LIFE/SourceWorkspace`，常驻 `main`，只做集成与全量验证                      |
| 工作树   | git worktree：独立文件目录，共享对象库（**从不重复克隆**）；每个工作树**固定绑定一条分支** |
| 注册表   | `SourceWorkspace-worktrees/.sessions/<session>.json`，在仓库外，不进 git                   |

三条不变量：

1. 一个目录同一时刻只属于一个会话、固定承载一条分支；**没有用户批准，不得变更工作树绑定的分支名称**。
2. 未探测环境不动手；探测结果必须能贴给用户。
3. 破坏性命令（`reset --hard`、`clean -fdx`、`rm -rf`、`worktree remove --force`）禁止在非自己专属目录内使用。

**为什么保留工作树**：`target/` 与 `node_modules/` 随工作树保留可省增量构建；但 `Cargo.lock`、profile、`.cargo/config.toml`、工具链任一变化都会让依赖层失效。新分支 = 新工作树（冷构建 + 新 `node_modules/`）。

---

## 2. 开工自检（ENV PROBE）

每次进入一个工作树环境第一件事。任一项不通过 → 停止并报告，禁止自行“修环境”。

> **顺序：先快照，后探索。** 在输出 `[ENV]` 并经 §3 选定工作树之前，只允许列目录/文件清单、读 `AGENTS.md`/技能/配置；不得读取业务源码。选定后所有读取、编辑与命令一律以该工作树的绝对路径为准。

```powershell
$ROOT = "E:/AI-DIGITAL-LIFE/SourceWorkspace"
$WT_ROOT = "$ROOT-worktrees"

git rev-parse --show-toplevel                      # 1 我在哪个目录
git branch --show-current                          # 2 我在哪条分支（空 = detached）
git worktree list --porcelain                      # 3 全仓工作树与分支占用
Get-ChildItem "$WT_ROOT/.sessions" -ErrorAction SilentlyContinue  # 4 谁占着哪个工作树
git status --porcelain                             # 5 是否干净
git log --oneline -1                               # 6 我在哪个提交
git rev-list --left-right --count main...HEAD      # 7 相对本地 main 的落后/领先
git config --get core.hooksPath                    # 8 本地门禁是否启用（期望 .husky）
Test-Path -LiteralPath "adlo/.codegraph"  # 9 CodeGraph 索引是否就绪（每工作树一份；worktree:env 同时检查新鲜度）
pnpm --dir adlo run worktree:env        # 10 依赖是否落后（deps: ok|stale|missing）
```

> 本仓在 Windows + PowerShell 7 下执行，命令块均为 PowerShell 语法（`$` 变量、`Test-Path`、`Get-ChildItem`）；不要转写成 bash。

| #   | 通过标准                        | 不通过时                                                          |
| --- | ------------------------------- | ----------------------------------------------------------------- |
| 1   | 是 `$ROOT` 或 `$WT_ROOT/<name>` | 不认识的路径 → 不改任何文件                                       |
| 2   | 非空，且与注册表 `branch` 一致  | detached 或与登记不符 → 停                                        |
| 3   | 本分支只出现一次，且是当前路径  | 出现在别处 → 分支已被占用                                         |
| 4   | 当前目录无他人非 stale `status: active` | 有 → 换工作树或等待（stale 只打印 NOTE，不阻塞）                  |
| 5   | 空，或改动全部属于本会话        | 来源不明的改动 → 停，禁止清理                                     |
| 6/7 | 清楚自己的基线落后多少          | 落后较多 → 先 `merge --ff-only main`                              |
| 8   | 输出 `.husky`                   | 未启用 → `pnpm --dir adlo run setup:worktree`（仓库级，一处即可） |
| 9   | `worktree:env` 的 `graph : ok`（目录存在且索引无 pending changes） | `missing` → 同上（`codegraph init`，索引不入库）；`stale` → `pnpm --dir adlo run codegraph:sync` 或 `setup:worktree` |
| 10  | `deps` 为 `ok`                  | `stale`/`missing` → 在对应树跑 `pnpm install`（根与 `adlo/` 各一次） |

> `worktree:env` 仅在他人**非 stale** 的 `active` 会话占用当前目录时退出码 2；确需共享须用户批准后加 `--allow-shared`。超过 24h 的 stale claim 只在 stderr 打印 NOTE（附 `--reap` 提示），不阻塞占用，也不擅自修改他人注册表文件。

输出环境快照块（**没有快照视为未开工**）。固定 11 行：一项一行，键用英文冒号对齐（键宽 8、前后各一空格），未知值写 `—`，禁止把多项挤进一行。首行 `[ENV]` 独占一行，保留可 grep 标记：

```text
[ENV]
  toplevel : <路径>                                # #1 我在哪个目录
  branch   : <分支> @ <短 SHA>                     # #2 在哪条分支 / #6 在哪个提交
  base     : main 落后 <N> / 领先 <M>              # #7 相对本地 main
  dirty    : <文件数>                              # #5 是否干净
  slot     : <目录名|—> / mode : <new-worktree|existing-worktree|main-worktree>
  others   : <无|占用当前目录的 active 会话>        # #3 分支占用 / #4 会话占用
  instance : <none|运行中的 exe 路径（注明归属工作树）>
  deps     : <ok|stale|missing>                    # 锁文件 vs 已安装依赖
  hooks    : <ok|missing> / graph : <ok|stale|missing|unknown>   # #8 本地门禁 / #9 索引新鲜度
  registry : <session>.json|missing                # 本会话注册表是否已写入 .sessions/
```

> `registry` 为 `missing` 时**不算开工完成**：先按 §6 在 `$WT_ROOT/.sessions/` 写入本会话文件（只写自己的），再通知用户可以开始开发。
>
> `mode : main-worktree` 时 `registry : —` 属正常：`main` 是集成分支，代码提交不要求会话登记（`worktree-session check` 对 `main` 豁免）；槽位工作树仍必须按 §6 登记。

> `pnpm --dir adlo run worktree:env` 在 `graph : missing|stale|unknown` / `hooks : missing` 时会额外打印 `[worktree:env] WARN`。先运行 `pnpm --dir adlo run setup:worktree`（仓库根）补齐 hooks 与 CodeGraph 索引（已有但过期时自动 `codegraph sync`），或单独跑 `pnpm --dir adlo run codegraph:sync`，再进入源码探索；不要带着缺失/过期索引开始 P0。

读完 §2 后必须进入 §3 交互流程（先列表、再让用户选）；**禁止跳过用户选择直接定目录开工**。

---

## 3. 交互流程（每次调用必走）

### 3.0 五步走

1. 在当前目录执行 §2 ENV PROBE，输出 `[ENV]` 快照。
2. **在输出正文中列出全仓工作树对照表**（路径、分支、与本地 `main` 的对齐、dirty、会话占用）：运行 `pnpm --dir adlo run worktree:env -- --all`，直接贴输出的 `[WORKTREES]` 块，不要手工循环 `git rev-list`。

3. 询问用户二选一（用提问工具或正文提问；**未获答复不得继续**，选错目录会在错误分支上提交，造成跨树污染）：
   - A：新建工作树分支 → 走 §3.1；
   - B：复用已存在的某个工作树分支 → 走 §3.2。
4. 按用户选择建好 / 切好环境后，在**目标工作树目录**重跑 §2 自检（含 `registry` 行：写入本会话 `.sessions/<session>.json`）；逐项通过后，明确通知用户“可以在该工作树分支下开始开发了”，方可动手改代码。
5. 全程遵守分支固定绑定：无用户批准不得变更任何工作树的分支名称（特批见 §3.3）。

### 3.1 新建工作树分支

先追问两项（未获答复不得建树）：分支名称（kebab-case、≤ 3 个词、无斜杠）；对齐基准（分支及提交节点，**默认本地 `main` 最新提交**）。

```powershell
git -C "$ROOT" worktree add "$WT_ROOT/<branch>" -b <branch> <base>   # <base> 默认 main
git -C "$WT_ROOT/<branch>" status --porcelain                        # 必须为空
cd "$WT_ROOT/<branch>/adlo" && pnpm install && pnpm run setup:worktree && pnpm run cargo:check
```

- `setup:worktree`：启用仓库级 git hooks（`core.hooksPath=.husky`）并为**当前工作树**建 CodeGraph 索引（`adlo/.codegraph/`，已 gitignore，各工作树独立、不跟随分支切换自动更新；已有索引过期时自动 `codegraph sync`，重建直接删目录后重跑）。

- **基线默认用本地 `main`，不要用 `origin/main`**：本仓约定永不自动 push，远端可能落后于本地 `main`，从 `origin/main` 起分支会丢掉本地提交。用户指定了其他对齐分支及提交节点时，以用户指定为准。
- 目录只放 sibling 目录；根 `.gitignore` 里的 `.worktrees/` 是历史遗留，不使用。
- 代价：全新 `target/`（冷构建）+ 新 `node_modules`（pnpm store 命中，较快）。
- ignored 文件不跟随（`.env`、`target/`、`node_modules/`）。启动失败先查 `.env`。
- App 界面创建的工作树同样按分支名生成目录，视为**一次性现场**。
- 建树后登记注册表（`mode=new-worktree`），将会话工作环境切换到新工作树目录，按 §3.0 第 4 步自检并通知。

### 3.2 复用已存在的某个工作树分支

1. 确认三项：该分支在全仓只出现一次（即该工作树）；无他人**非 stale** 的 `status: active` 会话占用（或用户已明确批准复用 / 接管，按下方登记）；`git status --porcelain` 为空（或改动全部归属明确且用户知情；有疑问先停下报告，不得自行清理）。
   - 若 `worktree:env` 的 `others` 标出 `(active, Nd stale)`（注册表文件最后写入 ≥ 24h）：`worktree:env`、`worktree:session claim/check`、`worktree:disk --clean` 都会忽略 stale claim 并只打印 NOTE，不阻塞进入工作树。仍须先让用户确认再收口：跑 `pnpm --dir adlo run worktree:sessions -- --stale-only` 核对，确认后执行 `pnpm --dir adlo run worktree:sessions -- --reap`（默认 24h，把 stale 项改为 `paused`；不改他人文件的内容，由脚本统一处理），再只写自己的 `.sessions/<session>.json` 并在 `notes` 记录接管来源。
   - 若报他人**非 stale** 的 `active`：先向用户确认是否复用 / 接管；获批后显式登记自己再共享：`pnpm --dir adlo run worktree:session -- claim <your-session> --force --note "reuse approved by user"`，随后用 `pnpm --dir adlo run worktree:env -- --allow-shared`；旧条目确认废弃时经用户同意 `worktree:session -- close <old-session> --status done`（或对 stale 项用 `worktree:sessions -- --reap`）。未登记自己时 pre-commit 会拒绝；`close` 收口后会打印仍 active 的遗留 claim 及处理命令。
2. 将会话工作环境切换到该工作树目录，在该目录重跑 §2 ENV PROBE。
3. 逐项通过后，明确通知用户“可以在该工作树分支下开始开发了”。
4. 禁止动作：切过去之后换分支（`switch -c` / `switch <other>`）、把别处改动带入。确需换分支 → 走 §3.3 特批。

### 3.3 特批：变更工作树绑定的分支（默认禁止）

没有用户明确批准不得执行。获批后仍须过四道门槛：G1 无人占用、G2 无运行实例、G3 工作区干净、G4 旧分支已收口。任一不通过 → 改走 §3.1 新建，禁止自行 stash / clean / 强切。

完整门槛、切换命令、回滚与切换后必检见 [`references/branch-switch.md`](references/branch-switch.md)。

---

## 4. 开发中的硬约束

### 4.1 独占契约文件（同一时刻只允许一个会话改）

改动前先在注册表 `contractFiles` 登记，并尽快提交。改前先看 main 同区是否已改：`git -C "$ROOT" log --oneline main -- <path>`；有则先读其 diff，能复用就复用。

| 类别           | 文件（未注明者相对 `adlo/`）                                                                                                                                               |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 共享类型与 IPC | `frontend/src/shared/**`、`frontend/src/kernel/**`、`frontend/src/tauri-bridge/**`、`frontend/src/preview-bridge/**`、`frontend/src/mock/**`、`frontend/src/httpBridge.ts` |
| Store          | `frontend/src/app/stores/slices/**`、`frontend/src/app/stores/actions/**`、`frontend/src/app/stores/StoreState.ts`                                                         |
| i18n           | `frontend/src/app/i18n/zh-CN/**`、`frontend/src/app/i18n/en-US/**`                                                                                                         |
| 依赖与构建     | `Cargo.toml`、`Cargo.lock`、`package.json`、`pnpm-lock.yaml`、`pnpm-workspace.yaml`、`src-tauri/tauri.conf.json`、`src-tauri/capabilities/**`                              |
| 工具脚本       | `scripts/**`、`frontend/scripts/**`、`.husky/**`、`docs/root-cause-to-close/_template.md`、`docs/architecture/deepening/_template.md`                                      |
| 治理           | 仓库根 `AGENTS.md`、`RULES.md`、`SKILLS.md`、`.agents/rules/**`、本技能（`.agents/skills/parallel-branch-development/SKILL.md`，真源）                                     |

可安全并行：`frontend/src/app/features/<feature>/**`、`frontend/src/app/regions/right-panel/panels/**`（同一文件不可并行）、`frontend/src/styles/regions/**`、`adlo/crates/<单个 crate>/**`、`docs/**`（按文件切）。

新增 i18n key 归属占用 i18n 文件的会话统一收口；未占用者先写无文案实现，把 key 需求记在 `notes`。

### 4.2 构建与运行

| 项               | 事实                                                                                                                                                                                                                                                                                                                                                                                              | 规则                                                                                                                                                         |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `target/`        | 每工作树独立                                                                                                                                                                                                                                                                                                                                                                                      | 禁止共享 `CARGO_TARGET_DIR`：共享后 exe 路径相同，dev 脚本（`killProcessesByName` 按绝对路径过滤）会跨工作树互杀，且构建退化为串行                           |
| `node_modules/`  | 每工作树独立，pnpm store 全局共享                                                                                                                                                                                                                                                                                                                                                                 | lock 变了才重装                                                                                                                                              |
| 运行数据         | dev 脚本按工作树派生 identifier（`com.adlo.app.<工作树目录名>`，可用 `ADL_INSTANCE_ID` 覆盖），数据根、WebView2 profile、locator、凭证回退目录、浏览器模式 adl-server 数据都随之隔离（`<worktree>/adlo/.adl-instance/`，`cargo clean` 不碰）                                                                                                                                                                    | 隔离只覆盖 `pnpm dev*` 入口；直接跑 `target/debug/*.exe` 或主工作树仍共 `%APPDATA%\com.adlo.app`；OS 密钥环条目按 service 名存系统凭据管理器，仍跨工作树共享 |
| 前端端口         | 每个工作树自动取**稳定端口**：主工作树 5173、`slot-N` → 5173+N；被占则顺延到下一个空闲端口。`ADL_PORT` / `PORT` 可显式覆盖，但**必须空闲**（占用即硬失败）。窗口只加载本工作树的 vite（`strictPort` + 实例令牌 `GET /__adl_dev_instance__` 校验）。`dev:tauri` / `dev:browser` / `dev:preview` 同一规则；裸 `pnpm frontend:dev` 不经过启动器，`strictPort` 下占用即失败（并行请走 `dev:browser`） | 无需手工固定端口；一个窗口"改了没变化"时先核对 `[adl-run] url=` 与本工作树的端口                                                                             |
| 内置 Rust server | 绑定 `127.0.0.1:0`                                                                                                                                                                                                                                                                                                                                                                                | 无固定端口冲突                                                                                                                                               |
| 实例定位         | `pnpm run dev:status` 扫描 5173..5182，打印端口 / 实例令牌前缀 / PID                                                                                                                                                                                                                                                                                                                              | 与启动行 `[adl-run] … token=xxxxxxxx` 对号；「窗口连的是谁」先跑它再怀疑代码                                                                                 |

并行验证按需用 `dev:browser` / `dev:preview`；需要桌面实例时各工作树可直接跑 `pnpm run dev:tauri`。启动行 `[adl-run] instance=…` 是该工作树的数据根身份，`[adl-run] url=…` 是该工作树的前端地址。多工作树同时跑桌面实例互不干扰（标识/数据根/WebView2 profile/端口全隔离）。

**在 App 内嵌终端里启动另一个工作树**也是可以的：桌面应用进程刻意不带 `ADL_PORT`/`PORT`/`ADL_DEV_TOKEN`（前两者是 vite 的配置，令牌只有 vite 需要），启动器启动前还会清理继承来的 `ADL_*` 并按本工作树重新注入端口与 locator。因此父实例的端口不会串进内嵌终端，无需手工 `Remove-Item Env:ADL_PORT`。

### 4.3 验证

```powershell
cd "<worktree>/adlo"
node --test scripts/instance-id.test.mjs   # 实例隔离逻辑
pnpm run frontend:typecheck && pnpm run frontend:test
pnpm run cargo:test
pnpm run check:all        # 提交前与合并后都跑（含前端 check:full；门禁真源见 .agents/rules/quality-gates.md）
```

---

## 5. 提交、合并、保留

### 5.1 提交

- 只在自己的工作树、自己的分支提交；`git add` 前先 `git status`。
- 格式：`type(scope): summary`，scope ∈ `core/frontend/rust/stores/browser/terminal/ipc/docs/deps/tooling`。
- **提交后自动收口**：post-commit 把当前工作树分支的普通活动会话置 `done`；单提交后继续提交代码前重新 `claim <name>`。**多提交会话**（架构加深/审查收尾等）用 `claim <name> --keep-active` 登记 `keepActive: true`：post-commit / `auto-close` 跳过该会话并打印提示，不会在每次提交后关闭；结束时显式 `close <name> --status done|merged`（`worktree:align` / `push:both` 仍会收口）。
- **禁止在分支工作树内写入多分支共享且被 git 跟踪的记忆/笔记类目录**（多分支并行必然冲突）。分支结论写入会话注册表 `notes` 或提交信息，长期记忆只在主工作树维护。

### 5.2 合并（主工作树执行，一次一个分支）

```powershell
git -C "$ROOT" merge --ff-only --quiet <branch>
pnpm --dir "$ROOT/adlo" run worktree:env -- --all   # deps 必须 ok；stale 先 pnpm install
# 快进到已在分支工作树跑过完整门禁的同一提交：主工作树跑 check:repo 即可
pnpm --dir "$ROOT/adlo" run check:repo
# 非快进，或无法证明该提交已门禁：完整跑
pnpm --dir "$ROOT/adlo" run check:all
```

- **对齐 / 推送自动收口**：`worktree:align` 置对齐分支 `merged`（main `done`）；`push:both` 置已推送目标分支 `done`。
- **对齐（推荐单命令）：** `pnpm --dir adlo run worktree:align -- main slot-1 slot-2` 会串行把领先分支 ff 到 main、再把 main ff 到其余槽位，校验各树干净且同 SHA，并跑 `skills:worktrees:sync` / `check:skills-worktrees`；加 `--verify` 会在 main 工作树补跑 `check:repo`。不要并行调用多个 `git merge`（main 未更新时另一槽位会空跑）。
- 大仓合并加 `--quiet`；摘要用 `git show --shortstat --oneline -1`。
- 永不自动 push（推送由用户执行或明确批准）。
- 合并前主工作树需干净（未提交改动会让 ff 合并被拒）。
- `--ff-only` 失败 = 已分叉 → 交回主工作树裁决，禁止在分支上 `merge main` 后继续开发。
- `--ff-only` 到已在分支工作树通过完整门禁的同一提交：主工作树跑 `check:repo` + `worktree:env` 即可；非快进或无门禁证据时必须跑 `check:all`。
- **分支对齐后同步技能本地副本**：合并到 `main` 且其它工作树也 `merge --ff-only main` 后，跑 `pnpm --dir "$ROOT/adlo" run skills:worktrees:sync`，再用 `pnpm --dir "$ROOT/adlo" run check:skills-worktrees` 校验；第三方技能保持 gitignored，项目自建技能随 git 对齐后由此脚本补齐镜像/残留。
- **多槽位分叉合并**：槽位同源时按参数顺序先快进、末个非快进，`pnpm --dir "$ROOT/adlo" run worktree:merge -- main slot-1 slot-2 --message-file <文件>` 串行完成合并、门禁、`check:all` 与对齐。
- **非快进合并顺序**（`--ff-only` 失败、main 已含其它提交）：
  1. `git -C "$ROOT" merge --no-ff --no-commit <branch>`（直接 `--no-ff` 无冲突即提交，跳过第 3 步）；
  2. 冲突先解决 `.agents` 源文件，再跑 `pnpm --dir "$ROOT/adlo" run agents:mirror` 同步 `.opencode` / `.trae`；依赖清单有变化时跑 `notices:generate`；
  3. 冲突解决后先跑 `pnpm --dir "$ROOT/adlo" run docs:index` 与 `check:repo`，再 `git commit -F <文件>`（KB 计数 / 镜像 / notice 属语义冲突；`docs/root-cause-to-close/**/README.md`、`docs/architecture/deepening/**/README.md` 是 `docs:index` 派生索引，冲突时取任一侧后重跑 `docs:index` 即可；提交前 `git diff --name-only --diff-filter=U`、`git diff --check` 应无输出）；
  4. 在 merge commit 上跑 `check:all`（未提交时跑会漏掉 pre-push 以 `origin/main` 为基线的差异检查）；
  5. 其它工作树 `git -C <slot> merge --ff-only main`；
  6. 跑 `pnpm --dir "$ROOT/adlo" run skills:worktrees:sync` 对齐各工作树技能本地副本，再 `check:skills-worktrees` 校验；
  7. 双远程推送用 `pnpm --dir "$ROOT/adlo" run push:both -- main slot-1 slot-2`（默认等待 main 的 GitHub CI 结束并在失败时非零退出；`--no-watch-ci` 跳过；第一个远程正常跑门禁，第二个远程同一批 SHA 用受控 `--no-verify`，脚本最后 `ls-remote` 校验两端 SHA）；推送前会用 `ls-remote` 判落后/分叉，积压 >20 个未推提交时提示（建议每次合并后即推送）。

### 5.3 保留与清理

| 场景         | 动作                                                                  |
| ------------ | --------------------------------------------------------------------- |
| 分支已合并   | 保留目录，注册表 `status: merged`                                     |
| 分支被放弃   | 保留目录，`status: done`，`notes` 写明原因                            |
| 会话结束     | 只更新注册表，不动目录                                                |
| 只清产物     | `pnpm --dir adlo run worktree:disk -- --only <branch,…> --clean`（默认只删 `target/`；他人非 stale claim 或 locked dev image 会跳过，`--force` 需用户明确批准；其余开关见 `-- --help`） |
| 注册表 stale | `pnpm --dir adlo run worktree:sessions -- --reap`（默认 24h；顺带 purge 过期已关闭条目） |

保留的目的是保住 `target/`、`node_modules/` 与 `adlo/.adl-instance/`（dev 实例 DB / WebView2 profile / locator，已移出 `target`，`cargo clean` 不再误删）。只有三种情况清理：用户明确要求；该工作树无 active 会话且 `target` 超 30 GB；目录已 `prunable`。

```powershell
pnpm --dir adlo run worktree:disk -- --only main,slot-1 --clean --dry-run  # 干跑
pnpm --dir adlo run worktree:disk -- --only main,slot-1 --clean            # 只清点名的树
pwsh -NoProfile -File "adlo/.cargo/clean-target.ps1" -WhatIf               # 单树 30GB 阈值清理（干跑）
git -C "$ROOT" worktree remove "$WT_ROOT/<name>"                           # 用户批准后；再 worktree prune
```

Windows 长路径导致 `worktree remove` 失败时见 [`references/troubleshooting.md`](references/troubleshooting.md)。

`clean-target.ps1` 先做进程预检（本工作树 `adlo.exe` / `adl-server.exe` 被占用 → 退出码 2），默认保留 `.adl-instance`；要连 dev 状态一起删加 `-IncludeInstanceState`（`worktree:disk` 对应 `--include-instance-state`）。`worktree:disk --clean` 属破坏性操作：按不变量 3，只在用户明确要求或本会话专属工作树内使用；跳过条件（locked dev image、他人**非 stale** active claim）与 `--force` 的批准前提见 `-- --help`，stale claim 只打印 NOTE 并被忽略。

**扫描范围**：`worktree:disk` 报告默认只扫描 `target/`；`node_modules` / `.adl-instance` 仅在带 `--include-node-modules` / `--include-instance-state` 时测量，未测量显示 `—`；`--clean` 只测量实际将删除的路径；`--dry-run` 不扫描大小，只打印待删目录名。

**清理别的工作树用 `--only`，不要切过去**：用户点名要清不是自己的树（例如主工作树的 `target`）时，在本会话目录执行 `--only <branch,…> --clean`；切到该树目录跑 `--current` 违反 §8.1。每次真实清理在 `<tree>/adlo/.adl-instance/clean-events.jsonl` 追加一行，报告 `cleaned` 列显示距上次清理的时长——某树显示 `just now` 说明下次构建是冷构建。

磁盘预算（实测 2026-10-24：`E:` 余 118 GB）：并发工作树 ≤ 2，单工作树 `target` ≤ 30 GB，新建工作树前余量 ≥ 60 GB。

---

## 6. 会话注册表

位置 `$WT_ROOT/.sessions/<session>.json`（目录不存在先 `New-Item -ItemType Directory -Force`）；**只写自己的文件，永不改别人的**。工作树占用以“存在 `status: active`、目录相同且未 stale（文件 mtime 距今 < 24h）”为判据；stale 的他人 active claim 只打印 NOTE，不阻塞。

登记/收口：`pnpm --dir adlo run worktree:session -- claim <name>`（多提交会话加 `--keep-active`，结束显式 close）/ `close <name> --status merged|done`；提交前 `check` 会拒绝分支不一致的活动会话。**自动收口**：post-commit / `worktree:align` / `push:both` 收口当前分支 / 对齐分支 / 已推送分支的活动登记（`--keep-active` 会话在 `auto-close` 中跳过；详见 `commands.md`）；提前放弃仍可手工 `close`。派发会提交的子代理时把登记 `owner` 交给它（仅 commit 设 `OPENCODE_SESSION_ID=<owner>`，或主代理提交），见 [subagent-commit.md](./references/subagent-commit.md)。

```json
{
  "session": "terminal-history",
  "mode": "existing-worktree",
  "slot": "slot-1",
  "worktree": "E:/AI-DIGITAL-LIFE/SourceWorkspace-worktrees/slot-1",
  "branch": "terminal-history",
  "history": ["browser-toolbar-fix"],
  "owner": "agent-session-2026-10-24-1520",
  "scope": ["adlo/frontend/src/app/features/terminal/**"],
  "contractFiles": [],
  "startedAt": "2026-10-24T15:20:00+08:00",
  "status": "active",
  "notes": "分支绑定固定，不换分支"
}
```

`mode` = `new-worktree`/`existing-worktree`；`slot` = 目录名；`history` 记录承载过的分支（特批换分支后追加）；`status` 状态机 `active → paused → merged / done`。

stale 定义统一为注册表文件 mtime 距今 ≥ 24h（`STALE_AFTER_MS` 唯一阈值；`--older-than` 可显式覆盖）。用 `pnpm --dir adlo run worktree:sessions -- --stale-only` 核对，`pnpm --dir adlo run worktree:sessions -- --reap` 收口（默认 24h）：脚本把超阈值条目改为 `paused` 并追加 `notes`，随后 purge 过期已关闭条目。stale 他人 claim 不再阻塞 `worktree:env`、`worktree:session claim/check` 与 `worktree:disk --clean`，但收口或接管仍须用户确认；收尾（§9）务必 `close <name> --status merged|done`，别留下新的 stale active 登记。

写注册表文件必须 UTF-8 无 BOM（用 `WriteAllText` / `write` 工具）；禁止管道/重定向（CJK 变 `?`），见规则 `shell-encoding.md`。

---

## 7. 异常对照

完整「现象 → 根因 → 动作 → 禁止」表见 [`references/troubleshooting.md`](references/troubleshooting.md)：分支占用、`index.lock`、stale 产物、端口串台、sidecar 缺失、长路径删除等 17 类。高频两条：

- `branch 'X' is already checked out`：聚焦既有工作树（§3.2）或换名新建（§3.1），禁止 `--force`。
- 改了代码但窗口无变化：先核对 `[adl-run] url=` 与端口归属，别先怀疑 HMR。

---

## 8. 禁止事项

1. 两个会话进入同一工作树（含“只读看一眼”）。
2. 跨工作树直接编辑文件；协作只走“提交 + 合并”。唯一授权例外是分支对齐后（HEAD 一致且工作区干净）的 `local-docs:sync` / `skills:worktrees:sync` 批量副本对齐；不得借此手工改其它工作树的源码或 tracked 技能。
3. 在非自己专属目录用破坏性命令。
4. 在分支工作树内写入多分支共享且被 git 跟踪的记忆/笔记类目录。
5. 共享 `CARGO_TARGET_DIR`，或同时开两个 Tauri debug 实例。
6. 未在 `contractFiles` 登记就改 §4.1 文件。
7. 把“顺手修别处”的改动塞进自己分支。
8. 未经用户批准变更工作树绑定的分支（擅自换分支会让其他会话的基线错位；包括未过 §3.3 特批门槛强行换分支）。
9. 未输出 `[ENV]` 快照就开始改代码。
10. 未列出工作树对照表、未获用户选择就进入开发目录（选错目录会在错误分支上提交）。
11. 其余见 `AGENTS.md` 与 `.agents/rules/`，并行不豁免。

---

## 9. 收尾

收尾判定（三项缺一不可）：

| #   | 条件                            | 验证                                                                                         |
| --- | ------------------------------- | -------------------------------------------------------------------------------------------- |
| R1  | 当前工作树分支已合入本地 `main` | 在主工作树执行 `git merge --ff-only <branch>` 成功，或 `git branch --merged main` 已含该分支 |
| R2  | 本地 `main` 已推送到远程        | `git rev-list --left-right --count origin/main...main` 为 `0 0`                              |
| R3  | 当前工作树分支已推送到远程      | `git rev-list --left-right --count origin/<branch>...<branch>` 为 `0 0`                      |

推送由用户执行或明确批准。双远程用 `push:both`（见 §5.2）。R1–R3 满足即收尾：

```powershell
$WT = "$WT_ROOT/<name>"                  # 换成自己的工作树
git -C "$WT" status --porcelain       # 干净，或已明确告知遗弃内容
pnpm --dir adlo run worktree:session -- close <name> --status merged|done  # 更新注册表，notes 写遗留项
# 报告：工作树、分支、变更范围、验证结果、推送状态（R1–R3）
```

目录默认保留，清理需用户明确要求。

---

## 附录：与既有实现映射

| 能力                                    | 位置                                                                                                                   |
| --------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| 工作树路径公式与增删                    | `adlo/crates/workspace/src/git/git_worktree.rs`（`sibling_worktree_dir`、`ensure_branch_worktree`、`remove_worktree`） |
| 特批换分支底层（建分支并切换）          | `adlo/crates/workspace/src/git/git_branch.rs`（`create_git_branch`、`switch_git_branch`、`adl-auto-stash`）            |
| 分支子卡片                              | `adlo/frontend/src/app/regions/right-panel/panels/BranchSubCard.tsx`、`stores/actions/gitBranchActions.ts`             |
| 设计边界（ignored 不跟随、不自动 push） | `docs/superpowers/specs/2026-10-15-git-worktree-design.md`                                                             |
| 磁盘治理                                | `adlo/.cargo/clean-target.ps1`、`adlo/AGENTS.md#磁盘空间管理`                                                          |
