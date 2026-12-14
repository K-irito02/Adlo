# HTML 审查报告规范

> 定位：`/improve-codebase-architecture` 产出的 `.html` 审查报告必须满足的额外要求（2026-12-14 起生效）。
> 上游技能文件（`.agents/skills/improve-codebase-architecture/`）保持原样，本文件只做**本地补充**，通过索引生效；与技能冲突时，以本文件的额外要求为准（它们只增不减）。

## 适用范围

本仓所有 `docs/architecture/reviews/**/architecture-review.html`，以及以后任何按该技能生成的审查报告。

## 硬性要求

### 1. 暗主题

- 报告只提供暗色外观，**不要**亮色 fallback 或主题切换。
- 基准配色（与首份报告一致）：
  - 页面底：`#070b14`；正文：`slate-200`；次要文字：`slate-400/500`
  - 卡片：`#0c1220`，边框 `#1e293b`；图示容器：`#0a0f1a`
  - 强调：emerald（deep module / 验证块）；警示：amber；泄漏：red-400
- Mermaid 必须使用暗色主题：`mermaid.initialize({ theme: "dark", themeVariables: { background: "#0a0f1a", primaryColor: "#1e293b", primaryTextColor: "#e2e8f0", lineColor: "#64748b" } })`；`classDef` 的 `fill` 也要给暗色值，不要留白底节点。
- 自绘图示同样遵守：条形/网格单元用深灰底，不要白底。

### 2. 每个候选必须有「用大白话说」

- 标签固定为 `用大白话说`，放在 problem / solution 之后、验证块之前。
- 一段 3–5 句，**不用** module / seam / interface / depth 等术语；讲清：
  1. 这条摩擦在用户或维护者侧表现成什么；
  2. 为什么现在的代码会这样；
  3. after 之后有什么不同。
- 允许用代码路径或界面名词（面板、终端、补丁评审），但要用「像……一样」的日常类比。

### 3. 每个候选必须有「after 之后，请这样验」

- 标题固定为 `after 之后，请这样验`，两列布局：
  - **影响的层面 / 功能**：列出 after 会触达的界面位置、持久化数据、运行模式；用短句，不写实现细节。
  - **桌面 / 浏览器各走一遍**：编号步骤，必须可执行——写清入口（哪个面板/菜单）、操作、观察点（应看到什么 / 不应看到什么），能用命令或脚本的地方给出命令（如 `window.__adlPerf.snapshot()`、`tput cols`、`read-webview-state.mjs`）。
- 步骤至少覆盖：正常路径、一条边界（重启 / 空列表 / 大文件 / 关闭面板）、以及双端差异点（如浏览器模式无原生 WebView）。

### 4. 沿用技能原有结构

每个候选仍必须有：before / after 图（并排，约 320px 高）、files（`path:line` 可追溯）、problem / solution（各一句）、wins（≤6 条短句）、推荐强度 badge、依赖类型 tag（`in-process` / `local-substitutable` / `ports & adapters` / `mock`），以及必要的 ADR / 规则 callout。

### 5. 存放与索引

- 报告路径：`docs/architecture/reviews/<YYYY-MM-DD>-<主题 slug>/architecture-review.html`。
- 同目录 `README.md`：本轮摘要、候选与状态表、范围与未覆盖项、下一步。
- 更新 `docs/architecture/reviews/README.md` 的轮次索引与「按能力域找候选」表。
- 新目录首次出现时，在 `docs/architecture/README.md` 的 `reviews/` 一节登记。

### 6. 交付前自检

1. `pnpm --dir adlo run check:docs-links` 绿。
2. 用无头浏览器实际渲染一次，确认 Mermaid 图为真 SVG、无 `Syntax error`：
   ```powershell
   # 例：Edge headless 截图 + dump-dom 统计
   & "$env:ProgramFiles(x86)\Microsoft\Edge\Application\msedge.exe" --headless=new --disable-gpu --no-first-run --user-data-dir="$env:TEMP\edge-arch" --virtual-time-budget=25000 --screenshot="$env:TEMP\arch.png" "file:///<报告绝对路径>"
   ```
   `dump-dom` 输出里 `<pre class="mermaid" data-processed="true">` 的个数应等于图数，且不含 `Syntax error`。
3. 至少在亮/暗两极的显示器或截图上确认一次对比度（卡片、badge、琥珀/绿色提示块可读）。

## 骨架片段

```html
<body class="bg-[#070b14] text-slate-200 font-sans antialiased">
  <main class="max-w-6xl mx-auto px-6 py-12 space-y-10">
    <article id="c1" class="rounded-xl border border-slate-800 bg-[#0c1220] p-6 space-y-5">
      <!-- header / 图示 / files / problem / solution / wins -->

      <div class="rounded-lg bg-slate-800/40 border-l-2 border-emerald-400/50 px-4 py-3">
        <p class="text-[.65rem] uppercase tracking-wider text-slate-500 mb-1">用大白话说</p>
        <p class="text-sm text-slate-300 leading-relaxed">……</p>
      </div>

      <div class="rounded-lg border border-emerald-500/25 bg-emerald-500/[0.06] px-4 py-3">
        <p class="text-[.65rem] uppercase tracking-wider text-emerald-400 mb-2">after 之后，请这样验</p>
        <div class="grid md:grid-cols-2 gap-5 text-sm">
          <div>
            <p class="text-xs font-semibold text-slate-300 mb-1">影响的层面 / 功能</p>
            <ul class="text-xs text-slate-300 space-y-1"><li>· ……</li></ul>
          </div>
          <div>
            <p class="text-xs font-semibold text-slate-300 mb-1">桌面 / 浏览器各走一遍</p>
            <ol class="list-decimal ml-4 space-y-1 text-xs text-slate-300"><li>……</li></ol>
          </div>
        </div>
      </div>
    </article>
  </main>
</body>
```

## 变更记录

| 日期 | 变更 |
| --- | --- |
| 2026-12-14 | 初版：暗主题、每候选「用大白话说」与「after 之后，请这样验」、存放与索引、自检步骤 |
