## 范围

- scope：first-run
- phase：r2
- rev：2
- 文件（rev2 快照 owner 清单）：7 个——`App.tsx`、`FirstRunProvisioningWizard.tsx` / `.test.tsx`、`firstRunProvisioning.css`、
  `i18n/zh-CN/environment.ts`、`i18n/en-US/environment.ts`、`i18n/__tests__/keys.test.ts`（本轮新增 owner）。
- 本轮为只读复审：未跑测试套件、未启动 dev server / 浏览器，无占用端口。除逐行读码外只做了
  4 个 ts/tsx 文件的 `npx eslint`（退出码 0）与三处静态复算（字典键对称 / 生产读取方、CSS 类发出方、测试辅助函数与导入使用）。
  复算脚本只写在 `$env:TEMP/opencode/`。
- 事实补记（不构成 finding）：rev1 与 rev2 的 7 个 scope 快照 `sha1` 逐文件相同（rev1 快照在修复后被重新生成），
  因此结论只基于 rev2 快照与工作区源码本身，不据「diff 相同」推断零改动。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

### F1 [low] 三键零读取 `environmentBashGitBundled/Wsl/Msys2` —— 已关闭

- 词典删除（zh-CN :22 `environmentSourceCustom` 之后直接 `environmentInstall`，en-US 同）：
  两份 diff `@@ -20,9 +20,6 @@` 各删 3 行；`rg "environmentBash(GitBundled|Wsl|Msys2)"` 全仓 **0 命中**（含 docs / e2e / packages）。
- 测试同步删除：`keys.test.ts` 的 `@@ -545,10 +545,6 @@` 删掉 `// Bash 来源（系统 Git / WSL / MSYS2）` 与 3 行键名，
  现在「来源四态」块后直接是 `// 按钮行`（:543-548），无悬空注释。
- 字典对称 + 无新孤儿：复算两份词典均 **171 键**（原 174），`only in zh` / `only in en` 皆空；
  逐键扫描 `frontend/src` 全部生产源码（剥注释）后，**零读取键 = 0**（含动态 `t[...]` / `formatT(t, 非字面量)`
  的 40+ 处动态取值，无一以 `environmentBash` 拼接）。
- 连带检查：`keys.test.ts` 环境域键清单 67 条全部仍存在于合并词典（`missing: []`），未因删除产生失效引用。

### F2 [low] `harnessSource(system)` 的 false 分支不可达 —— 已关闭

- 现签名 `function harnessSource()`（test :94-114），形参已移除；`:98` `system: { path, version }`、
  `:102` `effective: 'system'`、`:104` `auto: 'system'`、`:108` `hostVersion: null` 均为字面量，
  与原 `system === true` 分支逐字段等价。
- 4 个调用点全部改为无参：`:198`、`:205`（`installBridge` 内 dsh/opencode）、`:573`、`:629`。
  `rg "harnessSource\(true\)|harnessSource\(false\)"` **0 命中**。
- 注释与被取代的形态给出交叉指引：:94「4 个调用点都用这一形态；host 形态见 `harnessSourceHost`」，
  `harnessSourceHost()` 仍被 :471 使用，两种形态不再重复实现。

### F3 [low] `model.errorAction` 的 `'download'` 与 `null` 等价 —— 已关闭

- 类型已收窄：`errorAction: 'remove' | null`（Wizard :719），初值 `null`（:720），
  字段注释同时改写为「失败是否来自「删除模型」：决定渲染哪条错误文案（非删除统一按下载失败）」（:718）。
- 下载侧两处不再写 `errorAction`：`!result.ok` 只写 `{...prev, phase:'idle', error}`（:762），
  `catch` 只写 `phase`/`error`（:776-780）；动作开头仍统一清空 `error` + `errorAction`（:758、:789），
  因此「上次删除失败 → 这次下载失败」不会残留 `'remove'`。
- 删除侧两处仍写 `'remove'`（:797、:807），渲染按 `=== 'remove'` 选键（:1087），语义闭环。
  `rg "errorAction: 'download'"` **0 命中**；ESLint 对该文件退出码 0，类型收窄无残留赋值。

## 新增发现

- 无。对 rev2 的 7 个文件重做了一轮清理项对照（死键 / 死类 / 无调用导出 / 冗余守卫 / 诊断日志），未发现本轮修复引入的回归或契约错误：
  - `TranslateBridge` 删掉 `run` / `purgePluginData` 后，测试 `installBridge` 的 `translate` mock 只剩
    `status` / `install` / `uninstall`（:219-242），与 `shared/ipc/translate.ts:68-91` 的新形状一致；
    Wizard 从未调用这两个方法（`rg "bridge\.run\(|purgePluginData"` 在 `frontend/src` 0 命中）。
  - 测试文件无未使用导入、无未使用辅助函数：11 个顶层声明（`mockT` 3 / `TestProvider` 33 / `depState` 8 /
    `envFixture` 19 / `harnessSource` 5 / `harnessSourceNone` 3 / `harnessSourceHost` 3 / `harnessStatus` 5 /
    `harnessCatalog` 4 / `seedStore` 2 / `installBridge` 17，数字为引用次数）全部有引用；导入绑定 0 个未使用。
  - CSS 无回归：66 个 `.adl-fr-*` 选择器中除模板拼接的 `adl-fr-task--${status}`（6 个状态类，:1146 动态发出）
    外全部有发出点；tsx 发出 61 个类，无「有发出无规则」；19 个 `var(--…)` 全部在 `styles/` 有定义；无 `#id` 选择器。
  - `App.tsx` dev 分支（:237-246）维持上轮已关闭形态：`import.meta.env.DEV` 门 + 整段 `try/catch`，
    无重复校验；6 个文件无 `console.*` / debug 日志。

## 记录不修

- 测试 :806 `expect(screen.queryByText('firstRunTranslateModelInstalled')).toBeNull()`：键已从词典删除，
  但 `mockT` 是回显键名的 Proxy，只有组件回退到旧键才会命中——它是「不要回退」的回归锁，不是失效断言。
- 测试 :828 / :830 断言 `.adl-fr-optional__hint--small` / `.adl-fr-optional__progress` 为 `null`：
  对应 CSS 规则本轮已删，属同形回归锁，保留。
- 测试 :915 `queryByText(/firstRunTranslateModelFailed(?!Remove)/)` 的具体到实现上不会命中文档（`RemoveFailed`
  不含该子串），属冗余负向断言；正向断言 :913 已锁契约，R1 rev2 已记录，维持不修。
- `const asMock = (fn: unknown) => fn as ReturnType<typeof vi.fn>` 在测试 :468 / :566 / :624 各声明一次
  （3 份同形局部 helper）。属 pre-existing 重复，可提为模块级单一 helper；纯可选重构，不进主表。
- `harnessSource()` 的注释「4 个调用点都用这一形态」是计数断言，当前与实测一致（4 处）；
  但它会随用例增减漂移，未来加调用点时需同步——留给注释门禁/后续轮次，不单独报。
- `ItemState.retries` 恒等于 `attempt - 1`（:403、:448、:509 三处写入），是 pre-existing 可派生字段；
  收益低于改动面，维持 R2 rev1 的记录。
- `TranslateStatus.progress` / `engineReady` / `TranslatePack.displayName` 等字段本轮起在 `frontend/src` 无读取点，
  但 `shared/ipc/translate.ts` 已用契约注释显式说明「保留是为了让 TS 类型与后端响应形状一致」（brief §5.10 允许），
  且该文件归 plugin-contract scope，不在本 scope 产出 finding。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
