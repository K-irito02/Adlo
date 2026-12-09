## 范围

- scope：first-run
- phase：r1
- rev：3
- 文件（rev3 快照 owner 清单）：
  - adlo/frontend/src/app/App.tsx
  - adlo/frontend/src/app/features/environment/FirstRunProvisioningWizard.tsx
  - adlo/frontend/src/app/features/environment/FirstRunProvisioningWizard.test.tsx
  - adlo/frontend/src/app/features/environment/firstRunProvisioning.css
  - adlo/frontend/src/app/i18n/zh-CN/environment.ts
  - adlo/frontend/src/app/i18n/en-US/environment.ts
- 本轮为只读复审：未跑 dev server / 浏览器 / 测试套件，未占用任何端口。
  证据全部来自 rev3 快照 + 工作区源码逐行对照。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

### 上轮 F1 [low] App.tsx：`typeof localStorage` 留在 try 外，初始化器仍可能抛 —— 已关闭

- 当前实现（App.tsx:237-246）只判 `!import.meta.env.DEV` 即 `return false`，随后
  `try { return localStorage.getItem(DEV_FIRST_RUN_PREVIEW_KEY) === '1'; } catch { return false; }`。
  `import.meta.env.DEV` 是 Vite 在构建期替换的布尔字面量（无可抛错路径），`localStorage`
  的属性访问与 `getItem` 全部落在 `try` 内，禁用存储 / opaque origin 抛出的 `SecurityError`
  被 `catch` 吞掉并返回 `false`；`useState` 初始化器不再抛，App 挂载不受影响。
- 生产构建 `DEV === false` 直接常量折叠为 `return false`，无残留访问。
- 「是否还有其它未受保护的外层访问」：`grep localStorage|sessionStorage|typeof window|import.meta.env`
  在 App.tsx 仅命中该初始化器（:242）与 :227-228 的 `skipAutomaticFirstRun`
  （纯 `import.meta.env` 字符串比较），模块顶层只有常量字符串 `DEV_FIRST_RUN_PREVIEW_KEY`，
  无第二个初始化期外部访问点。上轮点名的后果已消除。

### 上轮 F2 [low] Wizard 注释「反馈只出现在按钮内部 / 下载反馈全部收进按钮内部」与实现不符 —— 已关闭

- :710-712 现为「三态…… 当前实现不在按钮之外渲染进度行或「已下载」文案；进行中的反馈只在
  按钮内部，失败时的错误文案仍显示在卡片底部的错误行。」
- 逐句对照实现：无 `.adl-fr-optional__progress`（该 class 已从 CSS 删除）；「已下载」键
  `firstRunTranslateModelInstalled` 已从两份词典删除，卡片内无该文案；进行中/成功回显
  （`adl-btn-loading__text` 隐藏文案 + `adl-btn-loading__spinner` 绝对定位覆盖层）都在
  `<button>` 内（:1052-1081）；失败文案在按钮外的 `.adl-fr-optional__error`（:1088-1099），
  即「卡片底部的错误行」。三句均与实现相符，无「只 / 全部」式的越界承诺。
- :1039-1041 布局注释同样复核通过：标题行 = title + badge + spacer + size + button（:1043-1082）；
  hint `<p>` 与 `points` `<ul>` 共用 `.adl-fr-optional__hint`（同字号，CSS :299-311）；列点两条
  （:1085-1086）；「下载中的进度反馈收进按钮内部（失败文案在卡片底部）」与上述一致。

## 新增发现

- 无。对整份 rev3 diff（App.tsx dev 开关、model 三态机、downloadModel/removeModel、
  CSS 脉冲与 `--sm` 按钮、两份 i18n 键组、新增用例）重新做了一轮注释—实现—文案对照：
  未发现与实现不符的绝对断言，也未发现 fail-open 的外层访问。
- 事实补记（不构成 finding）：rev3 快照中这 6 个文件与 `.review-diffs/` 里现存的 rev2 快照
  逐字节一致（`Get-FileHash` 比对 6/6 equal），且 rev2/rev3 快照目录的生成时间同为 4:02，
  说明 rev2 快照是在修复后被重新生成的；因此不能据「diff 相同」推断本轮零改动，
  本次结论只基于 rev3 快照与工作区源码本身。

## 记录不修

- 注释 :234-236 提到「连 `typeof localStorage` 求值都可能先抛」，而实现里已不再出现该表达式。
  它是在解释「为何把访问整个放进 try」的成因，措辞为「可能」，属理由说明而非对当前代码的描述；
  按「避免重复上轮已关闭项」不作为需修复。
- `previewOnly` 的属性注释仍写「生产构建不会传这个属性」（Wizard :165），实际 App.tsx:404
  在生产里也传 `previewOnly={false}`；语义（生产不启用）成立，属上轮已记录的措辞不精确，维持不修。
- 成功打勾的 1.2s 内按钮文案已是「删除模型」且 `disabled` 只判 `downloading`（点击会走
  `removeModel`）：与既有 `adl-btn-loading` 模式一致，属预存形态，非本轮回归。
- `modelFlashTimer` 的卸载清理仍无测试锁（无用例跨 1.2s + 卸载）：上轮已记录，修复本身正确。
- `totalSize` 取不到时体积显示「约 0.0 MB」：与改动前降级一致，预存。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
