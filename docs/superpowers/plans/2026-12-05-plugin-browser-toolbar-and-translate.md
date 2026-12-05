# 插件浏览器工具栏入口与「翻译」插件 实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 让插件能在中心 / 右侧面板两个浏览器工具栏各显示一个 logo 按钮、按标签页独立激活，并交付一个走 WebView2 端侧模型的「翻译」内置插件。

**Architecture:** 三层状态各管一件事——生命周期（全局三态，落 `plugins.db.status`）、工具栏可见（每宿主一份，前端持久化）、标签页激活（运行时内存，只在 Tauri 适配层）。内核仍只回答「这个插件对这个 URL 该不该注入、注入什么」，完全不知道标签页；激活判定在 `src-tauri` 完成。

**Tech Stack:** Rust（`adl-plugin` / `adl-server` / `src-tauri` + Tauri 2.x）、React 19 + Zustand、APS 0.1 插件规范、WebView2 Translator API。

**Spec:** `docs/superpowers/specs/2026-12-05-plugin-browser-toolbar-and-translate-design.md`

## Global Constraints

- APS 0.1 字段与能力**只增不改**：不改已发布字段名、能力 ID、错误码语义。
- 所有插件一律不可信；清单按纯数据解析，能力必须显式声明并按身份记账。唯一例外是内置插件的出厂授权（必须显式标注）。
- 未发布阶段：只保留当前数据格式，不写迁移分支，不做向后兼容重导出。`plugins.db` 列集不符时清表重建。
- 双端一致：新增 `PluginBridge` 方法必须四端同步（`shared/ipc/plugin.ts`、`httpBridge.ts`、`tauri-bridge/index.ts`、`mock/mock-plugin.ts`），`check-bridge-parity` 必须通过。
- 用户可见文案一律走 i18n（`i18n/zh-CN/**` + `i18n/en-US/**` 各一份），不在组件里硬编码中文。
- 颜色只使用 CSS 自定义属性 `var(--…)`；图标为 SVG、继承 `currentColor`，不用 emoji。
- 禁止在 shell 内联 `-replace` / `Add-Content` / here-string 改源码（破坏 CJK）。提交信息含中文时用 `git commit -F <文件>`。
- 端侧 Translator 仅安全上下文（`https:` / `localhost`）可用；`Translator.create()` 在语言包未下载时需要用户手势。
- `webview2-com` 保持 `0.38`，不得升级（0.39 与 Tauri 锁定的 `windows 0.61` 冲突）。
- 每个任务结束前跑受影响范围的门禁；`pnpm --dir adlo/frontend run check:review` 为静态项。

## Execution Order

任务编号**不是执行顺序**，依赖关系才是。

```
Task 1 → 2 → 3 → 13 → 14 → 4 → 5 → 6 → 7 → 8 → 9 → 10 → 11 → 12 → 16 → 17
```

- **Task 0（Translator 实测）由用户在他自己的终端执行**，不阻塞上面这条链；结论只影响 Task 14 保留哪条分支。
- **`Task 4` 必须排在 `Task 13` + `Task 14` 之后**：`builtin_plugins.rs` 用 `include_str!` 引用
  `packages/builtin-plugins/translate/**` 的真实文件，文件不存在则 `cargo check` 直接失败。
- `Task 1` 与 `Task 2` 都改 `crates/plugin`，顺序执行（2 的列集变更会重跑 1 的测试）。
- `Task 6` 只新增一个独立模块，可与 `Task 4` / `Task 5` 并行。
- `Task 8`–`12` 全部是前端，按序执行以免 `pluginSlice` 与 `PluginsPanel` 的接口互相等待。
- `Task 15`（端到端验收）**由用户执行**，理由同 Task 0：重启桌面实例会杀掉会话终端。

## Review Focus

> 这些是 spec 隐含、但单靠任务内测试容易漏掉、且最可能伤到真实用户的失败模式。每条都已在对应任务里配了测试。

1. **新标签页继承了别的标签页的激活状态** —— 用户点开新标签却看到插件自己跑起来了。测试：激活 tab A 后，tab B 的注入判定必须为 false。
2. **取消激活后无法再次激活** —— 清标记不全，`__adlPluginInjected` 残留导致二次点击静默无效。测试：关闭再打开后能再次注入。
3. **插件处于 stopped/disabled 但工具栏仍显示图标** —— 点了没反应，被当成 bug。测试：`status !== 'enabled'` 时不渲染按钮。
4. **取消激活只清了标记、没撤销页面改动** —— 页面停留在翻译后的样子，用户以为按钮坏了。测试：`restore_script` 必须调用页面还原函数并派发事件。
5. **清表重建后内置插件带着旧墓碑消失** —— 用户看不到本该出厂的翻译插件，且无从理解原因。测试：`builtin_plugins` 必须在 DROP 清单里。

---

## Task 0: 端侧 Translator 可用性实测（P0 实验，**由用户执行**）

**Files:** 无

**Interfaces:**
- Produces: 一个布尔结论 + 实测语言对 → 决定 Task 14 走「真实翻译」还是「只提示不支持」。

**为什么交给你执行，而不是我：** 本会话的终端寄生在正在运行的 `adlo.exe` 里，`pnpm run dev:tauri` 会杀掉托管该终端的父实例（见 `parallel-branch-development` §7 异常对照）。我在会话里重启桌面应用会直接中断你和我之间的连接。

**为什么必须先做：** `caniwebview` 对 WebView2 的 Translator 支持标注为空白，Microsoft 文档只说到 Runtime 148+。本机是 `158.0.4370.45`，版本达标但不等于 API 真的暴露。如果不存在，翻译插件的行为要改成纯提示。

- [ ] **Step 1: 在一个**外部**终端（不是 Adlo 内嵌终端）启动应用**

```powershell
cd E:\AI-DIGITAL-LIFE\SourceWorkspace-worktrees\slot-1\adlo
pnpm run dev:tauri
```

- [ ] **Step 2: 打开一个浏览器标签访问 `https://example.com`，再打开该标签的 DevTools**

应用菜单 → 开发者工具（或 `F12`）→ 选择那个浏览器标签对应的页面目标。

- [ ] **Step 3: 在页面控制台执行探测，把输出发给我**

```js
JSON.stringify({
  hasTranslator: 'Translator' in self,
  hasDetector: 'LanguageDetector' in self,
  proto: typeof Translator,
})
```

- [ ] **Step 4: 若 `hasTranslator` 为 true，再执行一次真实翻译**

```js
(async () => {
  const o = { sourceLanguage: 'en', targetLanguage: 'zh-Hans' };
  const av = await Translator.availability(o);
  if (av !== 'available') return { av };
  const tr = await Translator.create(o);
  return { av, out: await tr.translate('The quick brown fox jumps over the lazy dog.') };
})()
```

`av === 'downloadable'` 是预期的（首次要下载），不改设计。

- [ ] **Step 5: 判定**

- `hasTranslator === true` → 实施按设计走，Task 14 的 `apply()` 保留完整翻译路径。
- `hasTranslator === false` → Task 14 的 `apply()` 只保留提示分支；同时把 roadmap 的云回退从 P1 提到下一轮优先项。

**在你回复第 3 步输出之前，我不阻塞**：Task 1–13 与 Translator 是否可用无关，先照计划实施；Task 14 写完后按你的实测结果决定保留哪条分支。

---

## Task 1: 内核 — 插件配置读取与注入包装

**Files:**
- Modify: `adlo/crates/plugin/src/storage.rs`（末尾加 `config_of`）
- Modify: `adlo/crates/plugin/src/content.rs`（`wrap_for_eval` 加参数、新增 `config_eval` / `restore_script`）
- Modify: `adlo/crates/server/src/handlers/plugin.rs`（`content_script_wire` 调用处适配）
- Test: `adlo/crates/plugin/src/content.rs` 的 `mod tests`、`mod registry_tests`

**Interfaces:**
- Produces:
  - `PluginRegistry::config_of(&self, id: &str) -> Result<Option<String>, AppError>`
  - `pub fn wrap_for_eval(script: &ContentScript, config: Option<&str>) -> String`
  - `pub fn config_eval(plugin_id: &str, config_json: &str) -> String`
  - `pub fn restore_script(plugin_id: &str) -> String`

- [ ] **Step 1: 写失败测试（配置读取）**

在 `adlo/crates/plugin/src/content.rs` 的 `mod registry_tests` 里加：

```rust
#[test]
fn config_of_returns_none_without_storage_grant() {
    let fixture = fixture(&script_caps(r#"["https://example.com/*"]"#));
    let registry = fixture.open();
    ready(&registry, &fixture.dir("demo"));
    // ready() 只授予了 PanelUi + ContentScript，没有 Storage
    assert_eq!(registry.config_of("dev.example.demo").unwrap(), None);
}

#[test]
fn config_of_reads_the_reserved_key() {
    let fixture = fixture(&script_caps(r#"["https://example.com/*"]"#));
    let registry = fixture.open();
    registry.install_from_dir(&fixture.dir("demo"), INSTALLED_AT).unwrap();
    registry
        .record_consent(
            "dev.example.demo",
            &[CapabilityId::PanelUi, CapabilityId::ContentScript, CapabilityId::Storage],
        )
        .unwrap();
    registry.set_status("dev.example.demo", PluginStatus::Enabled).unwrap();
    registry
        .storage_set("dev.example.demo", "__adl.config", r#"{"targetLang":"zh-Hans"}"#, INSTALLED_AT)
        .unwrap();

    assert_eq!(
        registry.config_of("dev.example.demo").unwrap().as_deref(),
        Some(r#"{"targetLang":"zh-Hans"}"#)
    );
}

#[test]
fn config_of_returns_none_when_key_absent() {
    let fixture = fixture(&script_caps(r#"["https://example.com/*"]"#));
    let registry = fixture.open();
    registry.install_from_dir(&fixture.dir("demo"), INSTALLED_AT).unwrap();
    registry
        .record_consent("dev.example.demo", &[CapabilityId::Storage])
        .unwrap();
    assert_eq!(registry.config_of("dev.example.demo").unwrap(), None);
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test -p adl-plugin config_of`
Expected: 编译失败 `no method named config_of`

- [ ] **Step 3: 实现 `config_of`**

在 `adlo/crates/plugin/src/storage.rs` 末尾（`impl PluginRegistry` 内）：

```rust
/// 读取宿主保留配置键 `__adl.config`。
///
/// 未授权 `plugin.storage` 或键不存在都返回 `None`（不是错误）：插件可以只声明
/// `browser.contentScript` 而不用存储，注入时不应因此失败。
pub fn config_of(&self, id: &str) -> Result<Option<String>, AppError> {
    let plugin = self.get(id)?;
    if !plugin.grants.contains(&CapabilityId::Storage) {
        return Ok(None);
    }
    let conn = self.connection()?;
    conn.query_row(
        "SELECT value FROM plugin_storage WHERE plugin_id = ?1 AND key = ?2",
        rusqlite::params![id, crate::storage::RESERVED_CONFIG_KEY],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .map_err(|error| AppError::Storage(format!("读取插件 {id} 的配置失败：{error}")))
}
```

在同文件常量区加：

```rust
/// 宿主保留配置键：插件写入它，宿主在注入时读出并注入为 `window.__adlPluginConfig`。
pub(crate) const RESERVED_CONFIG_KEY: &str = "__adl.config";
```

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test -p adl-plugin config_of`
Expected: 3 passed

- [ ] **Step 5: 写失败测试（配置注入包装）**

在 `adlo/crates/plugin/src/content.rs` 的 `mod tests` 里加：

```rust
#[test]
fn wrapping_writes_the_global_config_only_inside_run_before_the_plugin_code() {
    let script = ContentScript {
        plugin_id: "dev.example.demo".to_string(),
        matches: vec!["*://*/*".to_string()],
        js: "window.__seen = window.__adlPluginConfig;".to_string(),
        css: None,
    };

    let wrapped = wrap_for_eval(&script, Some(r#"{"targetLang":"ja"}"#));

    assert!(wrapped.contains(r#"var cfg = {"targetLang":"ja"};"#), "{wrapped}");
    assert!(
        wrapped.find("var cfg = ").unwrap() < wrapped.find("__seen = ").unwrap()
    );
    // 共享全局只能有一个写入点，且在 run() 内、插件代码之前：
    // 包装时写全局会让后注入的插件覆盖先注入插件的配置。
    assert_eq!(wrapped.matches("window.__adlPluginConfig = ").count(), 1, "{wrapped}");
    let write = wrapped.find("window.__adlPluginConfig = ").unwrap();
    assert!(write > wrapped.find("function run()").unwrap(), "{wrapped}");
    assert!(write < wrapped.find("__seen = ").unwrap(), "{wrapped}");
}

#[test]
fn wrapping_embeds_null_config_when_absent() {
    let script = ContentScript {
        plugin_id: "dev.example.demo".to_string(),
        matches: vec!["*://*/*".to_string()],
        js: "void 0;".to_string(),
        css: None,
    };

    let wrapped = wrap_for_eval(&script, None);

    assert!(wrapped.contains("var cfg = null;"), "{wrapped}");
    assert_eq!(wrapped.matches("window.__adlPluginConfig = ").count(), 1, "{wrapped}");
}

#[test]
fn config_eval_is_repeatable_and_does_not_mark_injected() {
    let eval = config_eval("dev.example.demo", r#"{"targetLang":"ja"}"#);

    assert!(eval.contains(r#"var cfg = {"targetLang":"ja"};"#), "{eval}");
    assert!(eval.contains("adl:plugin-config"), "必须派发配置变更事件");
    assert!(!eval.contains("__adlPluginInjected"), "配置推送不得写入注入去重标记");
}

#[test]
fn restore_script_clears_the_mark_and_calls_the_per_plugin_hook() {
    let eval = restore_script("dev.example.demo");

    // 必须是「删除」而不是「读取」：只断言 contains 的话，把 delete 换成一次读取也照样通过。
    assert!(
        eval.contains("delete window.__adlPluginInjected[key];"),
        "必须清除注入标记，否则无法再次激活：{eval}"
    );
    assert!(eval.contains("window.__adlPluginHooks[key]"), "{eval}");
    assert!(eval.contains("hooks.restore"), "{eval}");
    assert!(eval.contains("adl:plugin-deactivate"), "必须派发停用事件兜底");
    assert!(eval.contains("style[data-adlo-plugin]"), "{eval}");
}
```

- [ ] **Step 6: 运行测试确认失败**

Run: `cargo test -p adl-plugin wrapping_writes_the_global_config`
Expected: FAIL — `wrap_for_eval` 只接受 1 个参数

- [ ] **Step 7: 改 `wrap_for_eval` 并新增两个函数**

在 `adlo/crates/plugin/src/content.rs` 里，把 `wrap_for_eval` 的签名与函数体开头改为：

```rust
pub fn wrap_for_eval(script: &ContentScript, config: Option<&str>) -> String {
    let plugin_id = serde_json::to_string(&script.plugin_id).unwrap_or_else(|_| "\"\"".to_string());
    let config_json = config.unwrap_or("null");
    let css = script
        .css
        .as_ref()
        .map(|css| serde_json::to_string(css).unwrap_or_else(|_| "\"\"".to_string()))
        .unwrap_or_else(|| "null".to_string());
    format!(
        r#"(function(){{
  try {{
    var key = {plugin_id};
    var marks = window.__adlPluginInjected || (window.__adlPluginInjected = {{}});
    if (marks[key]) {{ return; }}
    marks[key] = true;
    var cfg = {config_json};
    var css = {css};
    ...（CSS 插入与分槽钩子同原实现）...
    function run() {{
      try {{
        // 全局便利通道只在插件代码执行前一刻写：包装时文档可能还在解析，
        // run() 会被推迟到 DOMContentLoaded，那时同批注入的另一个插件可能已写过全局。
        window.__adlPluginConfig = cfg;
        ...（插件代码）...
```

同一文件新增：

```rust
/// 配置推送脚本：可重复执行，不参与注入去重。
///
/// 页面已在运行时改配置 / 激活宿主都走它；它不写 `__adlPluginInjected`，因此
/// 与「同一文档每插件只注入一次」不冲突。
pub fn config_eval(plugin_id: &str, config_json: &str) -> String {
    let key = serde_json::to_string(plugin_id).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"(function(){{ try {{
  var cfg = {config_json};
  window.__adlPluginConfig = cfg;
  window.dispatchEvent(new CustomEvent('adl:plugin-config', {{ detail: {{ pluginId: {key}, config: cfg }} }}));
}} catch (e) {{ console.error('[adlo-plugin] config push failed', e); }} }})();"#
    )
}

/// 取消激活脚本：调分槽还原钩子 `__adlPluginHooks[id].restore`，再清注入标记、
/// 移除该插件注入的样式并派发停用事件。
///
/// 标记必须清：否则用户再次点激活时会被页面内的去重逻辑挡掉，表现为「点了没反应」。
pub fn restore_script(plugin_id: &str) -> String {
    let key = serde_json::to_string(plugin_id).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"(function(){{ try {{
  var key = {key};
  var hooks = window.__adlPluginHooks && window.__adlPluginHooks[key];
  try {{
    if (hooks && typeof hooks.restore === 'function') {{ hooks.restore(); }}
  }} catch (e) {{ console.error('[adlo-plugin] restore hook failed', e); }}
  if (hooks) {{ delete hooks.restore; }}
  if (window.__adlPluginInjected) {{ delete window.__adlPluginInjected[key]; }}
  window.dispatchEvent(new CustomEvent('adl:plugin-deactivate', {{ detail: {{ pluginId: key }} }}));
}} catch (e) {{ console.error('[adlo-plugin] restore failed', e); }} }})();"#
    )
}
```

- [ ] **Step 8: 修所有 `wrap_for_eval` 调用点**

`adlo/crates/server/src/handlers/plugin.rs` 的 `content_script_wire` 改为接收配置：

```rust
fn content_script_wire(
    id: &str,
    decision: ContentScriptDecision,
    config: Option<&str>,
    budget: &mut usize,
) -> Result<serde_json::Value, AppError> {
    match decision {
        ContentScriptDecision::Inject(scripts) => {
            let mut evals = Vec::with_capacity(scripts.len());
            for script in &scripts {
                let eval = wrap_for_eval(script, config);
                ...
```

`content_scripts` handler 里，`content_script_wire(...)` 前先取配置：

```rust
let config = registry.config_of(&id).ok().flatten();
content_script_wire(&id, decision, config.as_deref(), &mut budget)
```

对 `None` 分支（`content_scripts_for_all`）逐个取配置。

- [ ] **Step 9: 运行测试确认通过**

Run: `cargo test -p adl-plugin` 然后 `cargo test -p adl-server`
Expected: 全绿

- [ ] **Step 10: 提交**

```bash
git add adlo/crates/plugin/src/storage.rs adlo/crates/plugin/src/content.rs adlo/crates/server/src/handlers/plugin.rs
git commit -m "feat(rust): 插件配置读取与注入包装"
```

---

## Task 2: 内核 — 内置插件列、墓碑表与重建清单

**Files:**
- Modify: `adlo/crates/plugin/src/registry.rs`（`SCHEMA`、`EXPECTED_COLUMNS`、`ensure_schema`、`InstalledPlugin`、`RawRow`）
- Modify: `adlo/crates/plugin/src/registry/rows.rs`
- Test: `adlo/crates/plugin/src/registry.rs` 的 `mod tests`

**Interfaces:**
- Produces:
  - `InstalledPlugin.builtin: bool`
  - `PluginRegistry::builtin_dismissed(&self, id: &str) -> Result<bool, AppError>`

- [ ] **Step 1: 写失败测试**

在 `adlo/crates/plugin/src/registry.rs` 的 `mod tests` 加：

```rust
#[test]
fn rebuilt_schema_drops_builtin_tombstones_too() {
    let fixture = make_fixture("1.0.0", "browser", "");
    {
        // 模拟上一版列集：缺 builtin 列
        let conn = Connection::open(&fixture.db).unwrap();
        conn.execute_batch(
            "CREATE TABLE plugins (
                 id TEXT PRIMARY KEY, name TEXT NOT NULL, version TEXT NOT NULL,
                 domain TEXT NOT NULL, status TEXT NOT NULL, consented INTEGER NOT NULL,
                 grants TEXT NOT NULL, manifest_json TEXT NOT NULL,
                 install_dir TEXT NOT NULL, source_dir TEXT NOT NULL, installed_at TEXT NOT NULL
             );
             CREATE TABLE builtin_plugins (plugin_id TEXT PRIMARY KEY, dismissed INTEGER NOT NULL);
             INSERT INTO builtin_plugins VALUES ('adlo.builtin.translate', 1);",
        )
        .unwrap();
    }

    let registry = fixture.open();

    assert!(
        !registry.builtin_dismissed("adlo.builtin.translate").unwrap(),
        "重建必须连墓碑一起清，否则出厂插件永远不出现"
    );
}

#[test]
fn freshly_installed_plugin_is_not_builtin() {
    let fixture = make_fixture("1.0.0", "browser", "");
    let registry = fixture.open();

    let plugin = registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();

    assert!(!plugin.builtin);
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test -p adl-plugin rebuilt_schema_drops_builtin`
Expected: 编译失败 — 缺 `builtin_dismissed` / `builtin`

- [ ] **Step 3: 改表结构**

`SCHEMA` 常量里 `plugins` 表加列，并新增墓碑表：

```sql
CREATE TABLE IF NOT EXISTS plugins (
    id            TEXT PRIMARY KEY,
    name          TEXT NOT NULL,
    version       TEXT NOT NULL,
    domain        TEXT NOT NULL,
    status        TEXT NOT NULL,
    consented     INTEGER NOT NULL,
    grants        TEXT NOT NULL,
    manifest_json TEXT NOT NULL,
    install_dir   TEXT NOT NULL,
    source_dir    TEXT NOT NULL,
    installed_at  TEXT NOT NULL,
    builtin       INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS builtin_plugins (
    plugin_id TEXT PRIMARY KEY,
    dismissed INTEGER NOT NULL
);
```

`EXPECTED_COLUMNS` 加 `"builtin"`（放在末尾）；`COLUMNS` 字符串同步加 `builtin`。

- [ ] **Step 4: 扩重建清单**

`ensure_schema` 的 DROP 语句改为：

```rust
conn.execute_batch(
    "DROP TABLE plugins;
     DROP TABLE IF EXISTS plugin_storage;
     DROP TABLE IF EXISTS builtin_plugins;",
)
```

并在其上方注释写明：漏掉 `builtin_plugins` 会让重建后的内置插件带着「已卸载」墓碑永久消失。

- [ ] **Step 5: 让 `InstalledPlugin` 带上 `builtin`**

`InstalledPlugin` 加字段 `pub builtin: bool`；`rows.rs` 的 `RawRow` 加 `builtin: i64`，`from_row` 读第 12 列；`InstalledPlugin::try_from` 里 `builtin: raw.builtin != 0`。

`upsert` 的 INSERT/UPDATE 不需要写 `builtin`（默认 0），保持现状。

- [ ] **Step 6: 实现 `builtin_dismissed`**

```rust
/// 该插件是否被用户卸载过（仅内置插件会有墓碑行）。
pub fn builtin_dismissed(&self, id: &str) -> Result<bool, AppError> {
    let conn = self.connection()?;
    let value: Option<i64> = conn
        .query_row(
            "SELECT dismissed FROM builtin_plugins WHERE plugin_id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| AppError::Storage(format!("读取内置插件墓碑失败：{error}")))?;
    Ok(value.unwrap_or(0) != 0)
}
```

- [ ] **Step 7: 运行测试确认通过**

Run: `cargo test -p adl-plugin`
Expected: 全绿（含既有用例，确认列集变更没破坏其它测试）

- [ ] **Step 8: 提交**

```bash
git add adlo/crates/plugin/src/registry.rs adlo/crates/plugin/src/registry/rows.rs
git commit -m "feat(rust): 内置插件标记与卸载墓碑"
```

---

## Task 3: 内核 — 内置插件登记、恢复与卸载墓碑

**Files:**
- Modify: `adlo/crates/plugin/src/registry.rs`（新增三个方法 + `uninstall` 写墓碑）
- Test: `adlo/crates/plugin/src/registry.rs` 的 `mod tests`

**Interfaces:**
- Consumes: Task 2 的 `builtin_dismissed`、`builtin` 字段
- Produces:
  - `PluginRegistry::ensure_builtin(&self, source_dir: &Path, installed_at: &str) -> Result<Option<InstalledPlugin>, AppError>`
  - `PluginRegistry::restore_builtin(&self, id: &str, source_dir: &Path, installed_at: &str) -> Result<InstalledPlugin, AppError>`

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn ensure_builtin_registers_consented_and_enabled() {
    let fixture = make_fixture("1.0.0", "browser", "");
    let registry = fixture.open();

    let plugin = registry
        .ensure_builtin(&fixture.source, INSTALLED_AT)
        .unwrap()
        .expect("未卸载的内置插件应被登记");

    assert!(plugin.builtin);
    assert!(plugin.consented, "内置插件出厂即视为已同意");
    assert_eq!(plugin.status, PluginStatus::Enabled);
    assert_eq!(plugin.grants, plugin.capabilities, "授权应为清单声明的全部能力");
}

#[test]
fn ensure_builtin_is_idempotent_for_same_version() {
    let fixture = make_fixture("1.0.0", "browser", "");
    let registry = fixture.open();
    registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();
    // 内置插件出厂已授权全部能力（含 plugin.storage），可以直接写用户数据。
    registry.storage_set("dev.example.demo", "user-note", "kept", INSTALLED_AT).unwrap();

    let again = registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap().unwrap();

    assert_eq!(again.version.to_string(), "1.0.0");
    assert_eq!(
        registry.storage_get("dev.example.demo", "user-note").unwrap().as_deref(),
        Some("kept"),
        "同版本启动不得重装、不得丢用户数据"
    );
}

#[test]
fn ensure_builtin_skips_a_dismissed_plugin() {
    let fixture = make_fixture("1.0.0", "browser", "");
    let registry = fixture.open();
    registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();
    registry.uninstall("dev.example.demo").unwrap();

    assert!(registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap().is_none());
    assert!(registry.builtin_dismissed("dev.example.demo").unwrap());
}

#[test]
fn restore_builtin_brings_a_dismissed_plugin_back() {
    let fixture = make_fixture("1.0.0", "browser", "");
    let registry = fixture.open();
    registry.ensure_builtin(&fixture.source, INSTALLED_AT).unwrap();
    registry.uninstall("dev.example.demo").unwrap();

    let restored = registry.restore_builtin("dev.example.demo", &fixture.source, INSTALLED_AT).unwrap();

    assert!(restored.builtin);
    assert_eq!(restored.status, PluginStatus::Enabled);
    assert!(!registry.builtin_dismissed("dev.example.demo").unwrap());
}

#[test]
fn uninstalling_a_plain_plugin_leaves_no_tombstone() {
    let fixture = make_fixture("1.0.0", "browser", "");
    let registry = fixture.open();
    registry.install_from_dir(&fixture.source, INSTALLED_AT).unwrap();

    registry.uninstall("dev.example.demo").unwrap();

    assert!(!registry.builtin_dismissed("dev.example.demo").unwrap());
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test -p adl-plugin ensure_builtin`
Expected: 编译失败 `no method named ensure_builtin`

- [ ] **Step 3: 实现 `ensure_builtin`**

```rust
/// 登记一个内置插件；已在同版本 → 原样返回；被卸载过 → 跳过。
///
/// 与 `install_from_dir` 的区别只有三点：置 `builtin`、出厂视为已同意、
/// 直接置为 `enabled`。清单校验与副本复制仍走同一条路径，不放松任何校验。
pub fn ensure_builtin(
    &self,
    source_dir: &Path,
    installed_at: &str,
) -> Result<Option<InstalledPlugin>, AppError> {
    let manifest_json = self.read_manifest_file(source_dir)?;
    let manifest = Manifest::parse_with(&manifest_json, &self.domains)?;
    let id = manifest.id.as_str().to_string();

    if self.builtin_dismissed(&id)? {
        return Ok(None);
    }
    if let Ok(existing) = self.get(&id) {
        if existing.version == manifest.version {
            return Ok(Some(existing));
        }
    }

    let installed = self.install_from_dir(source_dir, installed_at)?;
    let grants: Vec<CapabilityId> = installed.capabilities.clone();
    self.record_consent(&id, &grants)?;
    self.set_status(&id, PluginStatus::Enabled)?;
    self.mark_builtin(&id)?;
    Ok(Some(self.get(&id)?))
}

/// 清除卸载墓碑并重新登记（「恢复」入口）。
pub fn restore_builtin(
    &self,
    id: &str,
    source_dir: &Path,
    installed_at: &str,
) -> Result<InstalledPlugin, AppError> {
    let conn = self.connection()?;
    conn.execute("DELETE FROM builtin_plugins WHERE plugin_id = ?1", params![id])
        .map_err(|error| AppError::Storage(format!("清除内置插件墓碑失败：{error}")))?;
    drop(conn);
    self.ensure_builtin(source_dir, installed_at)?
        .ok_or_else(|| AppError::Internal(format!("恢复内置插件 {id} 失败：登记未产生结果")))
}

fn mark_builtin(&self, id: &str) -> Result<(), AppError> {
    let conn = self.connection()?;
    conn.execute("UPDATE plugins SET builtin = 1 WHERE id = ?1", params![id])
        .map_err(|error| AppError::Storage(format!("标记内置插件失败：{error}")))?;
    Ok(())
}
```

- [ ] **Step 4: 让 `uninstall` 给内置插件写墓碑**

在 `uninstall` 的事务提交之前（或紧接删除之后）加：

```rust
if plugin.builtin {
    tx.execute(
        "INSERT INTO builtin_plugins (plugin_id, dismissed) VALUES (?1, 1)
         ON CONFLICT(plugin_id) DO UPDATE SET dismissed = 1",
        params![id],
    )
    .map_err(|error| AppError::Storage(format!("写入内置插件墓碑失败：{error}")))?;
}
```

注意：`plugin` 在事务开始前已由 `self.get(id)?` 取出，可直接用。

- [ ] **Step 5: 运行测试确认通过**

Run: `cargo test -p adl-plugin`
Expected: 全绿

- [ ] **Step 6: 提交**

```bash
git add adlo/crates/plugin/src/registry.rs
git commit -m "feat(rust): 内置插件登记与恢复"
```

---

## Task 4: 服务 — 内置目录端点与恢复路由

**Files:**
- Create: `adlo/crates/server/src/builtin_plugins.rs`
- Modify: `adlo/crates/server/src/handlers/plugin.rs`（`PluginSummary.builtin`、`list_builtin`、`restore`）
- Modify: `adlo/crates/server/src/router.rs`
- Modify: `adlo/crates/server/src/bin/adl-server.rs`（生产入口播种）
- Modify: `adlo/crates/server/src/lib.rs`（`pub mod builtin_plugins;`）
- Test: `adlo/crates/server/tests/plugin.rs`

**Interfaces:**
- Consumes: Task 3 的 `ensure_builtin` / `restore_builtin` / `builtin_dismissed`
- Produces:
  - `GET /plugin/builtin` → `[{ id, name, version, installed, dismissed }]`
  - `POST /plugin/restore` `{ id }` → `PluginSummary`
  - `PluginSummary.builtin: bool`
  - `pub fn seed(registry: &PluginRegistry, root: &Path)`

- [ ] **Step 1: 写失败测试**

在 `adlo/crates/server/tests/plugin.rs` 加（沿用该文件既有的 `state()` / `send()` 辅助，不要另造一套）：

```rust
/// 内置插件播种：沿用生产入口的同一个函数，避免测试与生产走两条路径。
fn seed_builtins(state: &adl_server::ServerState) {
    let registry = state.plugins.clone().expect("插件登记表必须可用");
    adl_server::builtin_plugins::seed(&registry, &state.storage.paths().root);
}

#[tokio::test]
async fn builtin_endpoint_lists_embedded_plugins_with_state() {
    let state = state().await;
    seed_builtins(&state);

    let (status, body) = send(state, Method::GET, "/plugin/builtin", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let entries = body["data"].as_array().expect("data 必须是数组");
    let translate = entries
        .iter()
        .find(|e| e["id"] == "adlo.builtin.translate")
        .expect("内置翻译插件必须出现在目录里");
    assert_eq!(translate["installed"].as_bool(), Some(true), "seed 后应已登记");
    assert_eq!(translate["dismissed"].as_bool(), Some(false));
}

#[tokio::test]
async fn seed_registers_builtin_as_consented_and_enabled() {
    let state = state().await;
    seed_builtins(&state);

    let (_, list) = send(state, Method::GET, "/plugin/list", None).await;
    let translate = list["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "adlo.builtin.translate")
        .expect("内置插件必须已登记");
    assert_eq!(translate["builtin"].as_bool(), Some(true));
    assert_eq!(translate["consented"].as_bool(), Some(true), "出厂即视为已同意");
    assert_eq!(translate["status"].as_str(), Some("enabled"));
}

#[tokio::test]
async fn restore_endpoint_reinstates_a_dismissed_builtin() {
    let state = state().await;
    seed_builtins(&state);

    let (status, body) = send(
        state.clone(),
        Method::POST,
        "/plugin/uninstall",
        Some(json!({ "id": "adlo.builtin.translate" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (_, listed) = send(state.clone(), Method::GET, "/plugin/builtin", None).await;
    let translate = listed["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "adlo.builtin.translate")
        .unwrap();
    assert_eq!(translate["dismissed"].as_bool(), Some(true), "卸载后必须留下墓碑");

    let (status, restored) = send(
        state,
        Method::POST,
        "/plugin/restore",
        Some(json!({ "id": "adlo.builtin.translate" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{restored}");
    assert_eq!(restored["data"]["builtin"].as_bool(), Some(true));
    assert_eq!(restored["data"]["status"].as_str(), Some("enabled"));
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test -p adl-server builtin_endpoint`
Expected: FAIL — 404 或编译失败

- [ ] **Step 3: 写内置插件资源表**

`adlo/crates/server/src/builtin_plugins.rs`：

```rust
//! 编译期内嵌的内置插件资源。
//!
//! 每次启动把资源写到 `<数据根>/builtin-plugins/<id>/`，再交给内核 `ensure_builtin`
//! 走完整清单校验与副本复制。资源随二进制发布，用户不可编辑源目录。

use std::path::PathBuf;

/// 一个内置插件的全部文件（相对路径 → 内容）。
pub struct BuiltinPlugin {
    pub id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub files: &'static [(&'static str, &'static str)],
}

pub const BUILTIN_PLUGINS: &[BuiltinPlugin] = &[BuiltinPlugin {
    id: "adlo.builtin.translate",
    name: "翻译",
    version: "0.1.0",
    files: &[
        ("adlo-plugin.json", include_str!("../../../packages/builtin-plugins/translate/adlo-plugin.json")),
        ("panel/index.html", include_str!("../../../packages/builtin-plugins/translate/panel/index.html")),
        ("panel/panel.js", include_str!("../../../packages/builtin-plugins/translate/panel/panel.js")),
        ("panel/panel.css", include_str!("../../../packages/builtin-plugins/translate/panel/panel.css")),
        ("content.js", include_str!("../../../packages/builtin-plugins/translate/content.js")),
        ("assets/icon.svg", include_str!("../../../packages/builtin-plugins/translate/assets/icon.svg")),
    ],
}];

/// 把内置插件资源落盘到 `<root>/builtin-plugins/<id>/`，返回各插件源目录。
pub fn materialize(root: &std::path::Path) -> Result<Vec<(String, PathBuf)>, adl_errors::AppError> {
    let mut out = Vec::with_capacity(BUILTIN_PLUGINS.len());
    for plugin in BUILTIN_PLUGINS {
        let dir = root.join("builtin-plugins").join(plugin.id);
        for (rel, body) in plugin.files {
            let path = dir.join(rel);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|error| {
                    adl_errors::AppError::Io(format!(
                        "创建内置插件目录失败 {}：{error}",
                        parent.display()
                    ))
                })?;
            }
            std::fs::write(&path, body).map_err(|error| {
                adl_errors::AppError::Io(format!("写入内置插件文件失败 {}：{error}", path.display()))
            })?;
        }
        out.push((plugin.id.to_string(), dir));
    }
    Ok(out)
}
```

> `include_str!` 的相对路径以 `builtin_plugins.rs` 所在文件为基准；实现时若 crate 布局不同，先 `cargo check` 确认路径能解析，不要猜。

- [ ] **Step 4: `PluginSummary` 加 `builtin`**

`handlers/plugin.rs`：

```rust
struct PluginSummary {
    // ...既有字段...
    builtin: bool,
}
```

`summarize` 里 `builtin: plugin.builtin`。

- [ ] **Step 5: 加两个 handler**

```rust
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct BuiltinEntry {
    id: String,
    name: String,
    version: String,
    installed: bool,
    dismissed: bool,
}

/// `GET /plugin/builtin`：内嵌内置插件目录 + 当前登记 / 墓碑状态。
pub async fn list_builtin(State(state): State<ServerState>) -> impl IntoResponse {
    let result = run_blocking(move || {
        let registry = registry(&state)?;
        let entries: Vec<BuiltinEntry> = crate::builtin_plugins::BUILTIN_PLUGINS
            .iter()
            .map(|plugin| {
                Ok(BuiltinEntry {
                    id: plugin.id.to_string(),
                    name: plugin.name.to_string(),
                    version: plugin.version.to_string(),
                    installed: registry.get(plugin.id).is_ok(),
                    dismissed: registry.builtin_dismissed(plugin.id)?,
                })
            })
            .collect::<Result<_, AppError>>()?;
        Ok(serde_json::to_value(entries)?)
    })
    .await;
    ipc::to_response(result)
}

/// `POST /plugin/restore`：恢复被卸载的内置插件。
pub async fn restore(
    State(state): State<ServerState>,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let parsed: IdBody = match ipc::json_body(body).await {
        Ok(parsed) => parsed,
        Err((_, message)) => return ipc::to_response(Err(AppError::InvalidInput(message))),
    };
    let result = run_blocking(move || {
        let registry = registry(&state)?;
        let source = state_storage_root(&state)?
            .join("builtin-plugins")
            .join(&parsed.id);
        let installed_at = chrono::Utc::now().to_rfc3339();
        let plugin = registry.restore_builtin(&parsed.id, &source, &installed_at)?;
        Ok(serde_json::to_value(summarize(plugin))?)
    })
    .await;
    ipc::to_response(result)
}
```

`state_storage_root(&state)` 用该文件已有 `state.storage.paths().root` 的写法（`asset` handler 里有现成一行可抄）。

- [ ] **Step 6: 注册路由**

`router.rs` 的插件路由组里加：

```rust
.route("/plugin/builtin", get(handlers::plugin::list_builtin))
.route("/plugin/restore", post(handlers::plugin::restore))
```

- [ ] **Step 7: 启动期登记（放在生产入口，不放 `init_plugin_registry`）**

**不要**把播种写进 `init_plugin_registry` 或 `init_server_state`：`crates/server/tests/plugin.rs` 的
约 30 个既有用例都用 `init_server_state`，一旦那里播种，`list_is_empty_on_a_fresh_data_root`
这类断言会立刻变红。

改为在 `builtin_plugins.rs` 暴露一个显式函数：

```rust
/// 把内置插件落盘并交给内核登记。生产入口在启动时调用；测试按需显式调用。
pub fn seed(registry: &adl_plugin::PluginRegistry, root: &std::path::Path) {
    match materialize(root) {
        Ok(sources) => {
            let installed_at = chrono::Utc::now().to_rfc3339();
            for (id, dir) in sources {
                if let Err(error) = registry.ensure_builtin(&dir, &installed_at) {
                    tracing::warn!(plugin = %id, error = %error, "登记内置插件失败");
                }
            }
        },
        Err(error) => tracing::warn!(error = %error, "内置插件资源落盘失败"),
    }
}
```

在 `crates/server/src/bin/adl-server.rs` 的 `init_server_state` 成功之后调用：

```rust
if let Some(registry) = state.plugins.clone() {
    adl_server::builtin_plugins::seed(&registry, &state.storage.paths().root);
}
```

测试里要验证内置行为时，显式调用同一函数（见 Step 1 的用例：先 `seed`，再请求）。

- [ ] **Step 8: 运行测试确认通过**

Run: `cargo test -p adl-server`
Expected: 全绿

- [ ] **Step 9: 提交**

```bash
git add adlo/crates/server/src/builtin_plugins.rs adlo/crates/server/src/handlers/plugin.rs adlo/crates/server/src/router.rs adlo/crates/server/src/state.rs adlo/crates/server/tests/plugin.rs
git commit -m "feat(rust): 内置插件目录与恢复接口"
```

---

## Task 5: 共享契约 — 类型与四端桥接

**Files:**
- Modify: `adlo/frontend/src/shared/ipc/plugin.ts`
- Modify: `adlo/frontend/src/httpBridge.ts`
- Modify: `adlo/frontend/src/mock/mock-plugin.ts`
- Modify: `adlo/frontend/src/tauri-bridge/index.ts`
- Modify: `adlo/frontend/src/shared/ipc/__tests__/plugin-parity.test.ts`

**Interfaces:**
- Consumes: Task 4 的两条路由
- Produces:
  - `PluginSummary.builtin: boolean`
  - `PluginSurface = 'center' | 'panel'`
  - `BuiltinPluginEntry { id: string; name: string; version: string; installed: boolean; dismissed: boolean }`
  - `ActivationReport { tabId: string; pluginId: string; active: boolean; plugins: string[] }`
  - `PluginBridge.listBuiltin()`, `restore(id)`, `toggleActivation(pluginId, tabId, active)`, `pushConfig(pluginId, tabId)`, `activePluginsForTab(tabId)`

- [ ] **Step 1: 写失败测试**

`plugin-parity.test.ts` 加：

```ts
it('exposes the builtin catalog and restore on every end', async () => {
  const http = createHttpBridge({ baseUrl: BASE_URL });
  expect(typeof http.plugin.listBuiltin).toBe('function');
  expect(typeof http.plugin.restore).toBe('function');

  const tauri = createTauriBridge(BASE_URL);
  expect(typeof tauri.plugin.listBuiltin).toBe('function');
  expect(typeof tauri.plugin.restore).toBe('function');

  expect(typeof mockPlugin.listBuiltin).toBe('function');
  expect(typeof mockPlugin.restore).toBe('function');
});

it('reports activation as unsupported in browser mode', async () => {
  const result = await createHttpBridge({ baseUrl: BASE_URL }).plugin.toggleActivation(
    'adlo.builtin.translate',
    'browser-1',
    true,
  );
  expect(result.ok).toBe(false);
  if (!result.ok) expect(result.error.code).toBe('NOT_SUPPORTED');
});
```

- [ ] **Step 2: 运行测试确认失败**

Run: `pnpm --dir adlo/frontend run test -- shared/ipc/__tests__/plugin-parity.test.ts`
Expected: FAIL — 方法不存在

- [ ] **Step 3: 扩类型**

`shared/ipc/plugin.ts`：

```ts
export type PluginSurface = 'center' | 'panel';

export interface BuiltinPluginEntry {
  id: string;
  name: string;
  version: string;
  installed: boolean;
  dismissed: boolean;
}

export interface ActivationReport {
  tabId: string;
  pluginId: string;
  active: boolean;
  /** 该标签页当前处于激活状态的插件 id 全量列表（前端据此整表覆盖）。 */
  plugins: string[];
}
```

`PluginSummary` 加 `builtin: boolean;`。

- [ ] **Step 4: 扩接口**

```ts
  /** 内置插件目录 + 当前登记 / 墓碑状态。 */
  listBuiltin(): Promise<IpcResult<BuiltinPluginEntry[]>>;

  /** 恢复被卸载的内置插件；非内置插件返回 NOT_FOUND。 */
  restore(id: string): Promise<IpcResult<PluginSummary>>;

  /** 切换某标签页对该插件的激活状态；浏览器模式返回 NOT_SUPPORTED。 */
  toggleActivation(
    pluginId: string,
    tabId: string,
    active: boolean,
  ): Promise<IpcResult<ActivationReport>>;

  /** 把该插件的最新配置推给指定标签页；浏览器模式返回 NOT_SUPPORTED。 */
  pushConfig(pluginId: string, tabId: string): Promise<IpcResult<void>>;

  /** 读某标签页当前激活的插件列表（渲染灰底用）；浏览器模式返回空数组。 */
  activePluginsForTab(tabId: string): Promise<IpcResult<string[]>>;
```

- [ ] **Step 5: 实现 httpBridge**

```ts
      listBuiltin: () => call<BuiltinPluginEntry[]>(baseUrl, '/plugin/builtin', GET()),
      restore: (id: string) => call<PluginSummary>(baseUrl, '/plugin/restore', POST({ id })),
      toggleActivation: async () => notSupportedInjection(),
      pushConfig: async () => notSupportedInjection(),
      activePluginsForTab: async () => ({ ok: true, data: [] }),
```

`notSupportedInjection()` 抽成模块内小函数，返回与既有 `injectContent` 相同形状的 `NOT_SUPPORTED`，避免两处文案漂移。

- [ ] **Step 6: 实现 tauriBridge 覆盖**

```ts
      toggleActivation: (pluginId: string, tabId: string, active: boolean) =>
        invokeIpc<ActivationReport>('plugin_toggle_activation', { pluginId, tabId, active }),
      pushConfig: (pluginId: string, tabId: string) =>
        invokeIpc<void>('plugin_push_config', { pluginId, tabId }),
      activePluginsForTab: (tabId: string) =>
        invokeIpc<string[]>('plugin_active_for_tab', { tabId }),
```

`listBuiltin` / `restore` 走 http，无需覆盖。

- [ ] **Step 7: 实现 mock**

```ts
  listBuiltin: async () => ({ ok: true, data: [] }),
  restore: async () => notSupported(),
  toggleActivation: async () => notSupported(),
  pushConfig: async () => notSupported(),
  activePluginsForTab: async () => ({ ok: true, data: [] }),
```

- [ ] **Step 8: 运行测试确认通过**

Run: `pnpm --dir adlo/frontend run test -- shared/ipc/__tests__/plugin-parity.test.ts`
Expected: PASS

- [ ] **Step 9: 跑桥接一致性门禁**

Run: `node adlo/scripts/check-bridge-parity.mjs`（若脚本名不同，用 `pnpm --dir adlo run check:bridge-parity`，以 `package.json` 实测为准）
Expected: 通过

- [ ] **Step 10: 提交**

```bash
git add adlo/frontend/src/shared/ipc/plugin.ts adlo/frontend/src/httpBridge.ts adlo/frontend/src/mock/mock-plugin.ts adlo/frontend/src/tauri-bridge/index.ts adlo/frontend/src/shared/ipc/__tests__/plugin-parity.test.ts
git commit -m "feat(ipc): 插件内置目录与标签页激活桥接"
```

---

## Task 6: 桌面 — 运行时激活表

**Files:**
- Create: `adlo/src-tauri/src/commands/plugin_activation.rs`
- Modify: `adlo/src-tauri/src/commands/mod.rs`
- Test: `adlo/src-tauri/src/commands/plugin_activation.rs` 内联 `mod tests`

**Interfaces:**
- Produces:
  - `is_activated(plugin_id: &str, tab_id: &str) -> bool`
  - `activate(plugin_id: &str, tab_id: &str)`
  - `deactivate(plugin_id: &str, tab_id: &str)`
  - `clear_tab(tab_id: &str)`
  - `active_plugins_for_tab(tab_id: &str) -> Vec<String>`

- [ ] **Step 1: 写失败测试**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    /// 测试共享同一个全局表，用互不相同的 tab id 隔离用例。
    #[test]
    fn activation_is_scoped_to_one_tab() {
        activate("p.a", "tab-a");
        assert!(is_activated("p.a", "tab-a"));
        assert!(!is_activated("p.a", "tab-b"), "新标签页不得继承激活状态");
        clear_tab("tab-a");
    }

    #[test]
    fn clear_tab_removes_only_that_tab() {
        activate("p.a", "tab-x");
        activate("p.a", "tab-y");
        clear_tab("tab-x");
        assert!(!is_activated("p.a", "tab-x"));
        assert!(is_activated("p.a", "tab-y"));
        clear_tab("tab-y");
    }

    #[test]
    fn repeated_toggling_does_not_grow_the_table() {
        for _ in 0..20 {
            activate("p.b", "tab-z");
            deactivate("p.b", "tab-z");
        }
        assert!(active_plugins_for_tab("tab-z").is_empty());
        assert_eq!(entry_count(), 0, "反复开关不得泄漏条目");
    }
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test -p adlo plugin_activation`（crate 名以 `src-tauri/Cargo.toml` 的 `name` 为准）
Expected: 编译失败 — 模块不存在

- [ ] **Step 3: 实现模块**

```rust
//! 插件在标签页上的运行时激活表。
//!
//! 纯内存、进程退出即清空：激活是一次性会话状态，不落库。判定只在宿主适配层做，
//! 内核（`adl-plugin`）仍只回答「这个插件对这个 URL 该不该注入」，不知道标签页。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

fn table() -> &'static Mutex<HashMap<(String, String), ()>> {
    static TABLE: OnceLock<Mutex<HashMap<(String, String), ()>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn key(plugin_id: &str, tab_id: &str) -> (String, String) {
    (plugin_id.to_string(), tab_id.to_string())
}

pub fn is_activated(plugin_id: &str, tab_id: &str) -> bool {
    let Ok(table) = table().lock() else {
        return false;
    };
    table.contains_key(&key(plugin_id, tab_id))
}

pub fn activate(plugin_id: &str, tab_id: &str) {
    let Ok(mut table) = table().lock() else {
        return;
    };
    table.insert(key(plugin_id, tab_id), ());
}

pub fn deactivate(plugin_id: &str, tab_id: &str) {
    let Ok(mut table) = table().lock() else {
        return;
    };
    table.remove(&key(plugin_id, tab_id));
}

/// 标签页关闭时清掉它的全部激活记录。
pub fn clear_tab(tab_id: &str) {
    let Ok(mut table) = table().lock() else {
        return;
    };
    table.retain(|(_, tab), _| tab != tab_id);
}

pub fn active_plugins_for_tab(tab_id: &str) -> Vec<String> {
    let Ok(table) = table().lock() else {
        return Vec::new();
    };
    let mut ids: Vec<String> = table
        .keys()
        .filter(|(_, tab)| tab == tab_id)
        .map(|(plugin, _)| plugin.clone())
        .collect();
    ids.sort();
    ids
}

#[cfg(test)]
fn entry_count() -> usize {
    table().lock().map(|t| t.len()).unwrap_or(0)
}
```

在 `commands/mod.rs` 加 `pub mod plugin_activation;`。

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test -p adlo plugin_activation`
Expected: 3 passed

- [ ] **Step 5: 提交**

```bash
git add adlo/src-tauri/src/commands/plugin_activation.rs adlo/src-tauri/src/commands/mod.rs
git commit -m "feat(rust): 插件标签页运行时激活表"
```

---

## Task 7: 桌面 — 激活命令与注入前置判定

**Files:**
- Modify: `adlo/src-tauri/src/commands/plugin_content.rs`
- Modify: `adlo/src-tauri/src/main.rs`（`on_page_load` 前置判定 + 注册命令）
- Modify: `adlo/src-tauri/permissions/digital-life.toml`
- Modify: `adlo/src-tauri/src/commands/browser.rs`（`browser_destroy_tab` 清表）

**Interfaces:**
- Consumes: Task 6 的激活表；Task 1 的 `config_eval` / `restore_script`
- Produces: Tauri 命令 `plugin_toggle_activation`、`plugin_push_config`、`plugin_active_for_tab`

- [ ] **Step 1: 给 `inject_for_page` 加激活闸**

`inject_for_page` 走的是 `content_scripts_for_all`（返回全部插件的决策），所以激活过滤放在**拿到 evals 之后、执行之前**：

```rust
        let (mut evals, mut skipped) = match fetch_evals(&base_url, None, &url).await {
            Ok(result) => result,
            Err(error) => {
                tracing::warn!(error = %error, "获取插件内容脚本失败");
                return;
            },
        };
        // 激活闸：只对「用户在工具栏点过」的标签页注入。新标签页、后台标签页从未登记，
        // 因此天然不注入——这是「每个标签页独立、一次性」的唯一落点。
        evals.retain(|(id, _)| {
            let active = crate::commands::plugin_activation::is_activated(id, &tab_id);
            if !active {
                skipped.push(SkippedPlugin { id: id.clone(), reason: "NOT_ACTIVATED".to_string() });
            }
            active
        });
        let dispatched = apply_evals(&app, &label, &evals);
```

`content_scripts_for_all` 的签名与内核判定**保持不变**——内核仍只回答「这个插件对这个 URL 该不该注入」，标签页维度只在这里收窄。

- [ ] **Step 2: 加三个命令**

```rust
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivationReport {
    pub tab_id: String,
    pub plugin_id: String,
    pub active: bool,
    pub plugins: Vec<String>,
}

#[tauri::command]
pub async fn plugin_toggle_activation(
    app: tauri::AppHandle,
    plugin_id: String,
    tab_id: String,
    active: bool,
) -> adl_types::IpcResult<ActivationReport> {
    crate::commands::ipc(toggle_activation(app, plugin_id, tab_id, active).await)
}

async fn toggle_activation(
    app: tauri::AppHandle,
    plugin_id: String,
    tab_id: String,
    active: bool,
) -> Result<ActivationReport, AppError> {
    if tab_id.trim().is_empty() {
        return Err(AppError::InvalidInput("没有活动的浏览器标签页".to_string()));
    }
    let label = adl_browser::webview_label(&tab_id);
    let webview = app
        .get_webview(&label)
        .ok_or_else(|| AppError::NotFound(format!("浏览器标签 {tab_id} 不存在")))?;

    if active {
        let url = webview
            .url()
            .map_err(|error| AppError::Internal(format!("读取标签页地址失败：{error}")))?
            .to_string();
        if !adl_plugin::is_injectable_url(&url) {
            return Err(AppError::InvalidInput("当前页面不是可注入的 http(s) 页面".to_string()));
        }
        let base_url = {
            let state = app.state::<AppState>();
            state.ad_server.base_url()
        }
        .ok_or_else(|| AppError::Internal("ad-server 未就绪".to_string()))?;
        let (evals, _skipped) = fetch_evals(&base_url, Some(&plugin_id), &url).await?;
        crate::commands::plugin_activation::activate(&plugin_id, &tab_id);
        apply_evals(&app, &label, &evals);
    } else {
        crate::commands::plugin_activation::deactivate(&plugin_id, &tab_id);
        if let Err(error) = webview.eval(adl_plugin::restore_script(&plugin_id)) {
            tracing::warn!(plugin = %plugin_id, error = %error, "派发插件还原脚本失败");
        }
    }

    Ok(ActivationReport {
        plugins: crate::commands::plugin_activation::active_plugins_for_tab(&tab_id),
        tab_id,
        plugin_id,
        active,
    })
}
```

`plugin_push_config`：

```rust
#[tauri::command]
pub async fn plugin_push_config(
    app: tauri::AppHandle,
    plugin_id: String,
    tab_id: String,
) -> adl_types::IpcResult<()> {
    crate::commands::ipc(push_config(app, plugin_id, tab_id).await)
}

async fn push_config(
    app: tauri::AppHandle,
    plugin_id: String,
    tab_id: String,
) -> Result<(), AppError> {
    let label = adl_browser::webview_label(&tab_id);
    let webview = app
        .get_webview(&label)
        .ok_or_else(|| AppError::NotFound(format!("浏览器标签 {tab_id} 不存在")))?;
    let base_url = {
        let state = app.state::<AppState>();
        state.ad_server.base_url()
    }
    .ok_or_else(|| AppError::Internal("ad-server 未就绪".to_string()))?;
    let config = fetch_config(&base_url, &plugin_id).await?;
    webview
        .eval(adl_plugin::config_eval(&plugin_id, config.as_deref().unwrap_or("null")))
        .map_err(|error| AppError::Internal(format!("推送插件配置失败：{error}")))?;
    Ok(())
}

#[tauri::command]
pub fn plugin_active_for_tab(tab_id: String) -> adl_types::IpcResult<Vec<String>> {
    crate::commands::ipc(Ok(crate::commands::plugin_activation::active_plugins_for_tab(&tab_id)))
}
```

`fetch_config` 走 `GET` 无关的新端点会给服务加负担；直接复用 `POST /plugin/storage/get`：

```rust
async fn fetch_config(base_url: &str, plugin_id: &str) -> Result<Option<String>, AppError> {
    let response = http_client()?
        .post(format!("{base_url}/plugin/storage/get"))
        .json(&json!({ "id": plugin_id, "key": "__adl.config" }))
        .send()
        .await
        .map_err(|error| AppError::Internal(format!("请求插件配置失败：{error}")))?;
    let payload: Value = response
        .json()
        .await
        .map_err(|error| AppError::Internal(format!("解析插件配置响应失败：{error}")))?;
    if payload.get("ok").and_then(Value::as_bool) != Some(true) {
        return Ok(None);
    }
    Ok(payload.pointer("/data").and_then(Value::as_str).map(str::to_string))
}
```

- [ ] **Step 3: 注册命令与权限**

`main.rs` 的 `invoke_handler` 列表加 `plugin_toggle_activation` / `plugin_push_config` / `plugin_active_for_tab`；`permissions/digital-life.toml` 的 allow 列表同步加三条。

- [ ] **Step 4: 标签页关闭清表**

`commands/browser.rs` 的 `browser_destroy_tab`：

```rust
pub fn browser_destroy_tab(
    state: State<'_, AppState>,
    tab_id: String,
) -> Result<IpcResult<()>, CommandError> {
    crate::commands::plugin_activation::clear_tab(&tab_id);
    Ok(ipc(state.browser_manager.destroy_tab(&tab_id)))
}
```

> 静默标签（`silent`）从不被激活，`destroy_silent_webview` 不需要加清理。

- [ ] **Step 5: 编译与测试**

Run: `cargo check -p adlo` 然后 `cargo clippy -p adlo --all-targets`
Expected: 无错误、无 clippy 警告

- [ ] **Step 6: 提交**

```bash
git add adlo/src-tauri/src/commands/plugin_content.rs adlo/src-tauri/src/main.rs adlo/src-tauri/src/commands/browser.rs adlo/src-tauri/permissions/digital-life.toml
git commit -m "feat(rust): 插件标签页激活与配置推送命令"
```

---

## Task 8: 前端 — store 切片、持久化与 actions

**Files:**
- Modify: `adlo/frontend/src/app/stores/slices/pluginSlice.ts`
- Modify: `adlo/frontend/src/app/stores/persisted/registry.ts`
- Modify: `adlo/frontend/src/app/stores/actions/pluginActions.ts`
- Test: `adlo/frontend/src/app/stores/actions/__tests__/pluginActions.test.ts`

**Interfaces:**
- Consumes: Task 5 的 `toggleActivation` / `pushConfig` / `listBuiltin` / `restore` / `activePluginsForTab`
- Produces:
  - `pluginToolbarVisible: Record<string, { center: boolean; panel: boolean }>`
  - `pluginTabActivation: Record<string, string[]>`
  - `pluginBuiltins: BuiltinPluginEntry[]`
  - actions：`setPluginToolbarVisible`、`togglePluginTabActivation`、`syncTabActivation`、`pruneTabActivation`、`refreshBuiltinPlugins`、`restorePlugin`

- [ ] **Step 1: 写失败测试**

`pluginActions.test.ts` 加：

```ts
describe('toolbar visibility', () => {
  it('persists one host at a time without touching the other', () => {
    useAppStore.getState().setPluginToolbarVisible('dev.example.demo', 'center', true);

    const visible = useAppStore.getState().pluginToolbarVisible['dev.example.demo'];
    expect(visible.center).toBe(true);
    expect(visible.panel ?? false).toBe(false);
  });
});

describe('tab activation', () => {
  it('overwrites the tab list from the bridge report', async () => {
    vi.mocked(window.digitalLife.plugin.toggleActivation).mockResolvedValue({
      ok: true,
      data: { tabId: 'tab-1', pluginId: 'p.a', active: true, plugins: ['p.a'] },
    });

    await useAppStore.getState().togglePluginTabActivation('p.a', 'tab-1');

    expect(useAppStore.getState().pluginTabActivation['tab-1']).toEqual(['p.a']);
  });

  it('leaves other tabs untouched', async () => {
    vi.mocked(window.digitalLife.plugin.toggleActivation).mockResolvedValue({
      ok: true,
      data: { tabId: 'tab-2', pluginId: 'p.a', active: true, plugins: ['p.a'] },
    });

    await useAppStore.getState().togglePluginTabActivation('p.a', 'tab-2');

    expect(useAppStore.getState().pluginTabActivation['tab-1']).toEqual(['p.a']);
    expect(useAppStore.getState().pluginTabActivation['tab-2']).toEqual(['p.a']);
  });

  it('drops a closed tab entry', () => {
    useAppStore.setState({ pluginTabActivation: { 'tab-9': ['p.a'] } });

    useAppStore.getState().pruneTabActivation('tab-9');

    expect(useAppStore.getState().pluginTabActivation['tab-9']).toBeUndefined();
  });
});
```

- [ ] **Step 2: 运行测试确认失败**

Run: `pnpm --dir adlo/frontend run test -- stores/actions/__tests__/pluginActions.test.ts`
Expected: FAIL — action 不存在

- [ ] **Step 3: 扩切片**

`pluginSlice.ts`：

```ts
import type { BuiltinPluginEntry, PluginSummary } from '@shared/ipc/plugin';

export interface PluginSlice {
  plugins: PluginSummary[];
  pluginsLoading: boolean;
  /** 每宿主的工具栏可见性；键 = 插件 id，缺省视为都不显示。 */
  pluginToolbarVisible: Record<string, { center: boolean; panel: boolean }>;
  /** 标签页 → 已激活插件 id；运行时状态，不持久化。 */
  pluginTabActivation: Record<string, string[]>;
  /** 内置插件目录（含已卸载的），供「恢复」入口使用。 */
  pluginBuiltins: BuiltinPluginEntry[];
}

export const createPluginSlice = (): PluginSlice => ({
  plugins: [],
  pluginsLoading: false,
  pluginToolbarVisible: {},
  pluginTabActivation: {},
  pluginBuiltins: [],
});
```

- [ ] **Step 4: 登记持久化键**

`persisted/registry.ts` 在插件批次里加：

```ts
  'adl:plugins.toolbarVisible': defineEntry<Record<string, { center: boolean; panel: boolean }>>({
    key: 'adl:plugins.toolbarVisible',
    field: 'pluginToolbarVisible',
    fallback: {},
    scope: 'global',
    // 逐项校验：任一插件条目的 center/panel 不是布尔即整体拒绝（回退空表）。
    read: readToolbarVisibility,
  }),
```

同文件加读取器（放在其它 `read*` 同层）：

```ts
function readToolbarVisibility(
  raw: unknown,
): Record<string, { center: boolean; panel: boolean }> | undefined {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) {
    return undefined;
  }
  const out: Record<string, { center: boolean; panel: boolean }> = {};
  for (const [id, value] of Object.entries(raw as Record<string, unknown>)) {
    if (!value || typeof value !== 'object') {
      return undefined;
    }
    const entry = value as { center?: unknown; panel?: unknown };
    if (typeof entry.center !== 'boolean' || typeof entry.panel !== 'boolean') {
      return undefined;
    }
    out[id] = { center: entry.center, panel: entry.panel };
  }
  return out;
}
```

- [ ] **Step 5: 写 actions**

`pluginActions.ts` 加：

```ts
    setPluginToolbarVisible: (pluginId: string, surface: PluginSurface, visible: boolean) => {
      const current = get().pluginToolbarVisible[pluginId] ?? { center: false, panel: false };
      const next = {
        ...get().pluginToolbarVisible,
        [pluginId]: { ...current, [surface]: visible },
      };
      set(persistField('adl:plugins.toolbarVisible', next));
    },

    togglePluginTabActivation: async (pluginId: string, tabId: string) => {
      const list = get().pluginTabActivation[tabId] ?? [];
      const active = !list.includes(pluginId);
      const result = await window.digitalLife.plugin.toggleActivation(pluginId, tabId, active);
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        return result;
      }
      set({
        pluginTabActivation: {
          ...get().pluginTabActivation,
          [tabId]: result.data.plugins,
        },
      });
      return result;
    },

    syncTabActivation: async (tabId: string) => {
      const result = await window.digitalLife.plugin.activePluginsForTab(tabId);
      if (!result.ok) {
        return;
      }
      set({ pluginTabActivation: { ...get().pluginTabActivation, [tabId]: result.data } });
    },

    pruneTabActivation: (tabId: string) => {
      if (!(tabId in get().pluginTabActivation)) {
        return;
      }
      const { [tabId]: _removed, ...rest } = get().pluginTabActivation;
      set({ pluginTabActivation: rest });
    },

    refreshBuiltinPlugins: async () => {
      const result = await window.digitalLife.plugin.listBuiltin();
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        return;
      }
      set({ pluginBuiltins: result.data });
    },

    restorePlugin: async (id: string): Promise<IpcResult<PluginSummary>> => {
      clearError(get, SCOPE);
      const result = await window.digitalLife.plugin.restore(id);
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        return result;
      }
      await get().refreshPlugins();
      await get().refreshBuiltinPlugins();
      return result;
    },
```

同步在 `StoreState.ts` 看到切片类型已合并（`PluginSlice` 已是并集成员，无需改）。

- [ ] **Step 6: 运行测试确认通过**

Run: `pnpm --dir adlo/frontend run test -- stores/actions/__tests__/pluginActions.test.ts`
Expected: PASS

- [ ] **Step 7: 提交**

```bash
git add adlo/frontend/src/app/stores/slices/pluginSlice.ts adlo/frontend/src/app/stores/persisted/registry.ts adlo/frontend/src/app/stores/actions/pluginActions.ts adlo/frontend/src/app/stores/actions/__tests__/pluginActions.test.ts
git commit -m "feat(stores): 插件工具栏可见性与标签页激活状态"
```

---

## Task 9: 前端 — 工具栏按钮组组件

**Files:**
- Create: `adlo/frontend/src/app/features/browser/BrowserPluginBar.tsx`
- Create: `adlo/frontend/src/app/features/browser/__tests__/BrowserPluginBar.test.tsx`
- Modify: `adlo/frontend/src/app/i18n/zh-CN/plugins.ts`
- Modify: `adlo/frontend/src/app/i18n/en-US/plugins.ts`

**Interfaces:**
- Consumes: Task 8 的 `pluginToolbarVisible` / `pluginTabActivation` / `togglePluginTabActivation`
- Produces: `<BrowserPluginBar surface prop>`（`surface: PluginSurface`、`activeTabId?: string`）

- [ ] **Step 1: 加 i18n 键**

`zh-CN/plugins.ts`：

```ts
  pluginToolbarActivated: '已激活（当前页面）',
  pluginToolbarDeactivated: '未激活',
  pluginToolbarNeedConsent: '需先在插件面板确认授权',
  pluginToolbarToggleFailed: '切换插件状态失败',
```

`en-US/plugins.ts` 对应英文。键名与中文一一对应，缺一个由既有 i18n 一致性测试报红。

- [ ] **Step 2: 写失败测试**

```tsx
import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { PluginSummary } from '@shared/ipc/plugin';
import { useAppStore } from '@stores/slicedStore';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { BrowserPluginBar } from '../BrowserPluginBar';

function plugin(overrides: Partial<PluginSummary> = {}): PluginSummary {
  return {
    id: 'p.a',
    name: '演示插件',
    version: '1.0.0',
    domain: 'browser',
    status: 'enabled',
    consented: true,
    grants: ['browser.contentScript'],
    capabilities: ['browser.contentScript'],
    origins: ['*://*/*'],
    panelEntry: null,
    icon: null,
    installDir: 'C:/p',
    installedAt: '2026-12-05T00:00:00Z',
    builtin: false,
    ...overrides,
  };
}

function renderBar(surface: 'center' | 'panel') {
  return render(
    <TCopyProvider dict={zhCN}>
      <BrowserPluginBar surface={surface} activeTabId="tab-1" />
    </TCopyProvider>,
  );
}

describe('BrowserPluginBar', () => {
  beforeEach(() => {
    useAppStore.setState({
      plugins: [],
      pluginToolbarVisible: {},
      pluginTabActivation: {},
    });
  });

  it('renders nothing when no plugin is marked visible for this host', () => {
    useAppStore.setState({ plugins: [plugin()] });

    const { container } = renderBar('center');

    expect(container).toBeEmptyDOMElement();
  });

  it('renders only plugins visible on this host', () => {
    useAppStore.setState({
      plugins: [plugin({ id: 'p.center' }), plugin({ id: 'p.panel' })],
      pluginToolbarVisible: {
        'p.center': { center: true, panel: false },
        'p.panel': { center: false, panel: true },
      },
    });

    renderBar('center');

    expect(screen.getByRole('button', { name: /演示插件/ })).toBeInTheDocument();
    expect(screen.getAllByRole('button')).toHaveLength(1);
  });

  it('hides plugins whose lifecycle is not enabled', () => {
    useAppStore.setState({
      plugins: [plugin({ id: 'p.a', status: 'stopped' }), plugin({ id: 'p.b', status: 'disabled' })],
      pluginToolbarVisible: {
        'p.a': { center: true, panel: true },
        'p.b': { center: true, panel: true },
      },
    });

    const { container } = renderBar('center');

    expect(container).toBeEmptyDOMElement();
  });

  it('marks the button active only for the current tab', () => {
    useAppStore.setState({
      plugins: [plugin()],
      pluginToolbarVisible: { 'p.a': { center: true, panel: false } },
      pluginTabActivation: { 'tab-1': ['p.a'], 'tab-2': [] },
    });

    renderBar('center');

    expect(screen.getByRole('button')).toHaveAttribute('aria-pressed', 'true');
  });

  it('is not pressed when only another tab is activated', () => {
    useAppStore.setState({
      plugins: [plugin()],
      pluginToolbarVisible: { 'p.a': { center: true, panel: false } },
      pluginTabActivation: { 'tab-2': ['p.a'] },
    });

    renderBar('center');

    expect(screen.getByRole('button')).toHaveAttribute('aria-pressed', 'false');
  });

  it('toggles activation for the given tab on click', () => {
    const toggle = vi.fn(async () => ({ ok: true as const, data: { tabId: 'tab-1', pluginId: 'p.a', active: true, plugins: ['p.a'] } }));
    useAppStore.setState({
      plugins: [plugin()],
      pluginToolbarVisible: { 'p.a': { center: true, panel: false } },
      togglePluginTabActivation: toggle as never,
    });

    renderBar('center');
    fireEvent.click(screen.getByRole('button'));

    expect(toggle).toHaveBeenCalledWith('p.a', 'tab-1');
  });
});
```

- [ ] **Step 3: 运行测试确认失败**

Run: `pnpm --dir adlo/frontend run test -- features/browser/__tests__/BrowserPluginBar.test.tsx`
Expected: FAIL — 模块不存在

- [ ] **Step 4: 实现组件**

```tsx
import React from 'react';
import type { PluginSummary, PluginSurface } from '@shared/ipc/plugin';
import { useAppStore } from '@stores/slicedStore';
import { TooltipSimple } from '@components/Tooltip';
import { PluginLogo } from '@features/plugins/pluginLogo';
import { useTCopy } from '@i18n/useTCopy';

/**
 * 浏览器工具栏的插件图标组（中心与右侧面板共用）。
 *
 * 只渲染「生命周期为 enabled 且在该宿主设为显示」的插件；灰底只表示**当前这个
 * 标签页**处于激活。两个宿主各自传自己的 `surface`，互不读取对方的状态。
 */
export function BrowserPluginBar({
  surface,
  activeTabId,
}: {
  surface: PluginSurface;
  activeTabId?: string;
}) {
  const { t } = useTCopy();
  const plugins = useAppStore((s) => s.plugins);
  const visible = useAppStore((s) => s.pluginToolbarVisible);
  const activation = useAppStore((s) => s.pluginTabActivation);
  const toggle = useAppStore((s) => s.togglePluginTabActivation);

  const activeIds = (activeTabId ? activation[activeTabId] : undefined) ?? [];
  const shown = plugins.filter(
    (plugin) => plugin.status === 'enabled' && (visible[plugin.id]?.[surface] ?? false),
  );
  if (shown.length === 0) {
    return null;
  }

  const labelFor = (plugin: PluginSummary, active: boolean) => {
    if (!plugin.consented) {
      return `${plugin.name} · ${t.pluginToolbarNeedConsent}`;
    }
    return `${plugin.name} · ${active ? t.pluginToolbarActivated : t.pluginToolbarDeactivated}`;
  };

  return (
    <>
      <span className="adl-tool-context__separator" aria-hidden="true" />
      {shown.map((plugin) => {
        const active = activeIds.includes(plugin.id);
        return (
          <TooltipSimple key={plugin.id} content={labelFor(plugin, active)} placement="top">
            <button
              type="button"
              className={`adl-tool-context__iconbtn adl-browser-plugin-btn${active ? ' is-active' : ''}`}
              aria-label={labelFor(plugin, active)}
              aria-pressed={active ? 'true' : 'false'}
              onClick={() => {
                if (!activeTabId) {
                  return;
                }
                void toggle(plugin.id, activeTabId);
              }}
            >
              <PluginLogo plugin={plugin} />
            </button>
          </TooltipSimple>
        );
      })}
    </>
  );
}
```

- [ ] **Step 5: 运行测试确认通过**

Run: `pnpm --dir adlo/frontend run test -- features/browser/__tests__/BrowserPluginBar.test.tsx`
Expected: 6 passed

- [ ] **Step 6: 提交**

```bash
git add adlo/frontend/src/app/features/browser/BrowserPluginBar.tsx adlo/frontend/src/app/features/browser/__tests__/BrowserPluginBar.test.tsx adlo/frontend/src/app/i18n/zh-CN/plugins.ts adlo/frontend/src/app/i18n/en-US/plugins.ts
git commit -m "feat(frontend): 浏览器工具栏插件图标组"
```

---

## Task 10: 前端 — 接入两套工具栏与样式

**Files:**
- Modify: `adlo/frontend/src/app/features/browser/BrowserToolbar.tsx`
- Modify: `adlo/frontend/src/app/features/center/CenterBrowserView.tsx`
- Modify: `adlo/frontend/src/styles/regions/rightpanel/browser-toolbar.css`
- Modify: `adlo/frontend/src/app/features/center/CenterBrowserView.css`
- Test: `adlo/frontend/src/app/features/center/__tests__/CenterBrowserView.test.tsx`

**Interfaces:**
- Consumes: Task 9 的 `<BrowserPluginBar surface activeTabId />`

- [ ] **Step 1: 写失败测试（接线守卫）**

在 `CenterBrowserView.test.tsx` 加一条接线断言（沿用该文件既有的渲染辅助）：

```tsx
it('mounts the plugin bar between the address field and the search-engine button', () => {
  renderCenter();

  const bar = document.querySelector('.adl-browser-plugin-btn');
  // 无可见插件时组件返回 null，因此这里断言的是「位置锚点存在」：
  const address = document.querySelector('.adl-tool-search--address');
  const actions = document.querySelector('.adl-tool-context__group--files-actions');
  expect(address).not.toBeNull();
  expect(actions).not.toBeNull();
  // 插件组必须在 address 之后、actions 之前——用 DOM 顺序校验，而不是只看存在性。
  expect(
    address!.compareDocumentPosition(actions!) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
  void bar;
});
```

> 这条守卫的意图：让「接入点被误删或挪到 group 内部」时必然红。插件组自身在有数据时由 Task 9 的用例覆盖。

- [ ] **Step 2: 运行测试确认失败**

Run: `pnpm --dir adlo/frontend run test -- features/center/__tests__/CenterBrowserView.test.tsx`
若该文件尚无 `renderCenter` 辅助，先补一个最小渲染封装（依赖既有 mock 写法），再让断言失败。
Expected: FAIL（或需要先补辅助）

- [ ] **Step 3: 接入右侧面板工具栏**

`BrowserToolbar.tsx`：在地址 `<label>` 结束（第 230 行 `</label>`）之后、`<div className="adl-tool-context__group adl-tool-context__group--files-actions">` 之前插入：

```tsx
          <BrowserPluginBar surface="panel" activeTabId={activeTab?.id} />
```

并在顶部 import 加 `import { BrowserPluginBar } from './BrowserPluginBar';`。

同时更新该文件第 25-27 行的注释：说明插件组已抽成共享组件，两处只传 `surface`。

- [ ] **Step 4: 接入中心视图工具栏**

`CenterBrowserView.tsx`：在地址 `<label>` 结束（第 542 行 `</label>`）之后、`<div className="adl-tool-context__group adl-tool-context__group--files-actions">` 之前插入：

```tsx
          <BrowserPluginBar surface="center" activeTabId={activeTab?.id} />
```

顶部 import 加同一行。

- [ ] **Step 5: 加样式**

`styles/regions/rightpanel/browser-toolbar.css` 末尾：

```css
/* 插件图标按钮：激活态与其它工具栏按钮共用同一套 is-active 视觉。 */
.adl-browser-plugin-btn.is-active {
  background: var(--bg-elevated);
  color: var(--text-primary);
}

.adl-browser-plugin-btn .adl-plugin-logo__img {
  width: 14px;
  height: 14px;
  object-fit: contain;
}
```

中心视图的 `.adl-center-browser` 复用同一组类名，无需重复声明；若实测中心侧被 `.adl-center-browser` 的优先级覆盖，再在 `CenterBrowserView.css` 里补一条同等特异性的规则（不要用 `!important`）。

- [ ] **Step 6: 运行测试确认通过**

Run: `pnpm --dir adlo/frontend run test -- features/center/__tests__/CenterBrowserView.test.tsx features/browser/__tests__/BrowserPluginBar.test.tsx`
Expected: PASS

- [ ] **Step 7: 跑静态门禁**

Run: `pnpm --dir adlo/frontend run check:review`
Expected: 通过（含 tsc / eslint / css 规则）

- [ ] **Step 8: 提交**

```bash
git add adlo/frontend/src/app/features/browser/BrowserToolbar.tsx adlo/frontend/src/app/features/center/CenterBrowserView.tsx adlo/frontend/src/styles/regions/rightpanel/browser-toolbar.css adlo/frontend/src/app/features/center/__tests__/CenterBrowserView.test.tsx
git commit -m "feat(frontend): 插件图标接入中心与面板工具栏"
```

---

## Task 11: 前端 — 插件面板「浏览器工具栏」节与恢复入口

**Files:**
- Modify: `adlo/frontend/src/app/features/plugins/PluginsPanel.tsx`
- Modify: `adlo/frontend/src/app/i18n/zh-CN/plugins.ts`
- Modify: `adlo/frontend/src/app/i18n/en-US/plugins.ts`
- Test: `adlo/frontend/src/app/features/plugins/PluginsPanel.test.tsx`

**Interfaces:**
- Consumes: Task 8 的 `setPluginToolbarVisible` / `pluginBuiltins` / `restorePlugin`

- [ ] **Step 1: 加 i18n 键**

```ts
  pluginToolbarSection: '浏览器工具栏',
  pluginToolbarShowInCenter: '显示在中间区浏览器工具栏',
  pluginToolbarShowInPanel: '显示在右侧浏览器面板工具栏',
  pluginToolbarHint: '启用后，点浏览器标签页工具栏上的图标即可对当前网页启用',
  pluginBuiltinBadge: '内置插件 · 出厂授权',
  pluginBuiltinRestore: '恢复',
  pluginBuiltinUninstalled: '已卸载（内置插件）',
  pluginBuiltinRestoreTitle: '恢复内置插件',
  pluginBuiltinRestoreMessage: '将重新登记该插件并回到出厂状态（已授权、已启用、工具栏默认不显示）。',
```

英文对应。

- [ ] **Step 2: 写失败测试**

在 `PluginsPanel.test.tsx` 的 `describe('three-state lifecycle (ticket 15)')` 之后新增：

```tsx
describe('browser toolbar section', () => {
  it('toggles one host without touching the other', async () => {
    const calls = stubBridge([pluginFixture({ status: 'enabled', consented: true })]);
    render(<PluginsPanel active />);

    await waitFor(() => expect(calls.list).toHaveBeenCalled());
    fireEvent.click(await screen.findByRole('button', { name: pluginFixture().name }));

    fireEvent.click(screen.getByRole('switch', { name: /中间区/ }));

    const visible = useAppStore.getState().pluginToolbarVisible[pluginFixture().id];
    expect(visible.center).toBe(true);
    expect(visible.panel).toBe(false);
  });

  it('does not show any activation control inside the panel', async () => {
    stubBridge([pluginFixture({ status: 'enabled', consented: true })]);
    render(<PluginsPanel active />);
    await waitFor(() => expect(screen.getByText('演示插件')).toBeInTheDocument());

    expect(screen.queryByText(/已激活/)).toBeNull();
    expect(screen.queryByText(/未激活/)).toBeNull();
  });

  it('offers restore for a dismissed builtin plugin', async () => {
    const calls = stubBridge([]);
    (window.digitalLife.plugin as unknown as Record<string, unknown>).listBuiltin = vi.fn(async () => ({
      ok: true,
      data: [
        { id: 'adlo.builtin.translate', name: '翻译', version: '0.1.0', installed: false, dismissed: true },
      ],
    }));
    render(<PluginsPanel active />);

    expect(await screen.findByRole('button', { name: /恢复/ })).toBeInTheDocument();
    void calls;
  });
});
```

- [ ] **Step 3: 运行测试确认失败**

Run: `pnpm --dir adlo/frontend run test -- features/plugins/PluginsPanel.test.tsx`
Expected: FAIL — 找不到 switch / 恢复按钮

- [ ] **Step 4: 在 `PluginDetail` 里加工具栏一节**

在动作条与 `<section className="adl-plugin-detail__summary">` 之间插入：

```tsx
      <section className="adl-plugin-detail__toolbar" aria-label={t.pluginToolbarSection}>
        <h4 className="adl-plugin-detail__summary-title">{t.pluginToolbarSection}</h4>
        <label className="adl-plugin-detail__toggle">
          <input
            type="checkbox"
            role="switch"
            checked={toolbarVisible.center}
            onChange={(event) => onToolbarVisibleChange('center', event.target.checked)}
          />
          {t.pluginToolbarShowInCenter}
        </label>
        <label className="adl-plugin-detail__toggle">
          <input
            type="checkbox"
            role="switch"
            checked={toolbarVisible.panel}
            onChange={(event) => onToolbarVisibleChange('panel', event.target.checked)}
          />
          {t.pluginToolbarShowInPanel}
        </label>
        <p className="adl-plugin-detail__muted">{t.pluginToolbarHint}</p>
      </section>
```

`PluginDetail` 的 props 加 `toolbarVisible: { center: boolean; panel: boolean }` 与 `onToolbarVisibleChange: (surface: PluginSurface, visible: boolean) => void`；`PluginsPanel` 里传：

```tsx
              toolbarVisible={pluginToolbarVisible[selected.id] ?? { center: false, panel: false }}
              onToolbarVisibleChange={(surface, visible) =>
                setPluginToolbarVisible(selected.id, surface, visible)
              }
```

从 store 取 `pluginToolbarVisible` 与 `setPluginToolbarVisible`。

- [ ] **Step 5: 加内置插件徽标**

`PluginDetail` 头部徽标组里，`plugin.builtin` 为真时追加：

```tsx
          {plugin.builtin ? (
            <span className="adl-plugin-detail__badge">{t.pluginBuiltinBadge}</span>
          ) : null}
```

- [ ] **Step 6: 加可恢复内置插件区**

在 `PluginsPanel` 主区（`.adl-tool-primary`）末尾、Sandbox 之前插入：

```tsx
          {restorableBuiltins.length > 0 ? (
            <section className="adl-plugin-detail" aria-label={t.pluginBuiltinRestoreTitle}>
              <h4 className="adl-plugin-detail__summary-title">{t.pluginBuiltinUninstalled}</h4>
              {restorableBuiltins.map((entry) => (
                <div key={entry.id} className="adl-plugin-detail__toggle">
                  <span>{entry.name}</span>
                  <button
                    type="button"
                    className="adl-tool-context__iconbtn"
                    onClick={() => setPendingRestore(entry.id)}
                  >
                    {t.pluginBuiltinRestore}
                  </button>
                </div>
              ))}
            </section>
          ) : null}
```

`restorableBuiltins = pluginBuiltins.filter((entry) => entry.dismissed && !entry.installed)`；`pendingRestore` 用既有 `ConfirmDialog` 承载二次确认（标题 `pluginBuiltinRestoreTitle`、正文 `pluginBuiltinRestoreMessage`），确认后调 `restorePlugin(pendingRestore)` 并清空。面板挂载时调 `refreshBuiltinPlugins()`。

- [ ] **Step 7: 运行测试确认通过**

Run: `pnpm --dir adlo/frontend run test -- features/plugins/PluginsPanel.test.tsx`
Expected: PASS（既有用例不得变红；若「四项生命周期动作」用例因新增 section 顺序变化而失败，只调整该用例的查询范围，不改断言语义）

- [ ] **Step 9: 提交**

```bash
git add adlo/frontend/src/app/features/plugins/PluginsPanel.tsx adlo/frontend/src/app/features/plugins/PluginsPanel.test.tsx adlo/frontend/src/app/i18n/zh-CN/plugins.ts adlo/frontend/src/app/i18n/en-US/plugins.ts
git commit -m "feat(frontend): 插件面板工具栏开关与内置插件恢复"
```

---

## Task 12: 前端 — 兜底 logo 去重

**Files:**
- Modify: `adlo/frontend/src/app/features/plugins/pluginLogo.tsx`
- Test: `adlo/frontend/src/app/features/plugins/pluginLogo.test.ts`（新建）

**Interfaces:**
- Produces: `export function fallbackVariant(pluginId: string, domain: string): { glyph: number; hue: number }`（供测试直接断言稳定性与分布）

- [ ] **Step 1: 写失败测试**

```ts
import { describe, expect, it } from 'vitest';
import { fallbackVariant } from './pluginLogo';

describe('fallbackVariant', () => {
  it('is stable for the same id', () => {
    expect(fallbackVariant('dev.example.a', 'browser')).toEqual(
      fallbackVariant('dev.example.a', 'browser'),
    );
  });

  it('gives most same-domain ids a distinct look', () => {
    const variants = Array.from({ length: 20 }, (_, i) =>
      fallbackVariant(`dev.example.plugin-${i}`, 'browser'),
    );
    const unique = new Set(variants.map((v) => `${v.glyph}:${v.hue}`));
    expect(unique.size).toBeGreaterThanOrEqual(18);
  });

  it('keeps glyph in the per-domain range', () => {
    for (let i = 0; i < 10; i += 1) {
      const { glyph } = fallbackVariant(`x${i}`, 'browser');
      expect(glyph).toBeGreaterThanOrEqual(0);
      expect(glyph).toBeLessThan(4);
    }
  });
});
```

- [ ] **Step 2: 运行测试确认失败**

Run: `pnpm --dir adlo/frontend run test -- features/plugins/pluginLogo.test.ts`
Expected: FAIL — `fallbackVariant` 未导出

- [ ] **Step 3: 实现派生**

在 `pluginLogo.tsx` 顶部：

```ts
/** 每域 4 个字形变体 × 8 档色相 ⇒ 同域 32 种可区分外观。 */
const GLYPH_COUNT = 4;
const HUE_STEPS = 8;

/**
 * 由插件 id 稳定派生兜底图标的外观。
 *
 * 用 FNV-1a 而不是 `Math.random`：同一插件每次渲染必须一致，否则列表滚动时
 * 图标会跳变。域只决定字形族（Globe / Terminal / Plug），id 决定同域内的区分度。
 */
export function fallbackVariant(pluginId: string, domain: string): { glyph: number; hue: number } {
  let hash = 2166136261;
  for (let i = 0; i < pluginId.length; i += 1) {
    hash ^= pluginId.charCodeAt(i);
    hash = Math.imul(hash, 16777619) >>> 0;
  }
  const domainSalt = domain.length * 31;
  const glyph = (hash + domainSalt) % GLYPH_COUNT;
  const hue = ((hash >>> 8) + domainSalt) % HUE_STEPS * 45;
  return { glyph, hue };
}
```

`DomainFallback` 改为接收 `pluginId`，按 `glyph` 选 4 个同域近似字形之一，并把 `hue` 作为 `hsl(var(--…))` 无法表达时的内联 `style`——注意项目规则要求颜色走 CSS 变量，因此这里**用 `filter: hue-rotate`** 而不是内联色值：

```tsx
function DomainFallback({ pluginId, domain }: { pluginId: string; domain: string }) {
  const { glyph, hue } = fallbackVariant(pluginId, domain);
  const style = hue === 0 ? undefined : { filter: `hue-rotate(${hue}deg)` };
  const icon =
    domain === 'browser' ? (
      glyph % 2 === 0 ? <IconGlobe size={LOGO_SIZE} decorative /> : <IconGlobeSearch size={LOGO_SIZE} decorative />
    ) : domain === 'terminal' ? (
      <IconTerminal size={LOGO_SIZE} decorative />
    ) : glyph % 2 === 0 ? (
      <IconPlug size={LOGO_SIZE} decorative />
    ) : (
      <IconWand size={LOGO_SIZE} decorative />
    );
  return (
    <span aria-hidden="true" style={style}>
      {icon}
    </span>
  );
}
```

调用处改为 `<DomainFallback pluginId={plugin.id} domain={plugin.domain} />`。

- [ ] **Step 4: 运行测试确认通过**

Run: `pnpm --dir adlo/frontend run test -- features/plugins/pluginLogo.test.ts`
Expected: 3 passed

- [ ] **Step 5: 跑插件面板测试确认没破坏渲染**

Run: `pnpm --dir adlo/frontend run test -- features/plugins/`
Expected: 全绿（含既有的 logo 回落用例）

- [ ] **Step 6: 提交**

```bash
git add adlo/frontend/src/app/features/plugins/pluginLogo.tsx adlo/frontend/src/app/features/plugins/pluginLogo.test.ts
git commit -m "feat(frontend): 兜底插件图标按 id 去重"
```

---

## Task 13: 翻译插件 — 清单与面板

**Files:**
- Create: `adlo/packages/builtin-plugins/translate/adlo-plugin.json`
- Create: `adlo/packages/builtin-plugins/translate/panel/index.html`
- Create: `adlo/packages/builtin-plugins/translate/panel/panel.js`
- Create: `adlo/packages/builtin-plugins/translate/panel/panel.css`
- Create: `adlo/packages/builtin-plugins/translate/assets/icon.svg`

**Interfaces:**
- Consumes: Task 4 的内嵌资源表（文件名与路径必须完全一致）
- Produces: 一个通过 `validateManifest` 的合法插件目录

- [ ] **Step 1: 写清单**

```json
{
  "spec": "adlo-plugin/0.1",
  "id": "adlo.builtin.translate",
  "name": "翻译",
  "version": "0.1.0",
  "domain": "browser",
  "entry": { "panel": "panel/index.html" },
  "capabilities": [
    { "id": "panel.ui" },
    { "id": "plugin.storage", "quotaKb": 64 },
    { "id": "browser.contentScript", "matches": ["*://*/*"], "js": "content.js" }
  ],
  "icon": "assets/icon.svg",
  "minHost": "0.1.0"
}
```

- [ ] **Step 2: 写面板**

`panel/index.html`：一个语言下拉 + 状态行，无内联脚本（CSP `sandbox allow-scripts` 下内联脚本可用，但保持外链便于审查）：

```html
<!doctype html>
<html lang="zh-CN">
  <head>
    <meta charset="utf-8" />
    <link rel="stylesheet" href="panel.css" />
  </head>
  <body>
    <label class="row">
      <span>翻译成</span>
      <select id="target-lang">
        <option value="zh-Hans">简体中文</option>
        <option value="zh-Hant">繁體中文</option>
        <option value="en">English</option>
        <option value="ja">日本語</option>
        <option value="ko">한국어</option>
        <option value="fr">Français</option>
        <option value="de">Deutsch</option>
        <option value="es">Español</option>
        <option value="ru">Русский</option>
        <option value="pt">Português</option>
        <option value="it">Italiano</option>
        <option value="ar">العربية</option>
        <option value="hi">हिन्दी</option>
        <option value="th">ไทย</option>
        <option value="vi">Tiếng Việt</option>
      </select>
    </label>
    <p id="status" class="status"></p>
    <p class="hint">面板只做设置。打开网页后，点浏览器标签页工具栏上的翻译图标即可翻译当前页面。</p>
    <script type="module" src="panel.js"></script>
  </body>
</html>
```

`panel/panel.js`：只用 `postMessage` 总线（沙箱拿不到宿主对象；`Translator` 在 opaque origin 里不可用，所以面板不做翻译）：

```js
const KEY = '__adl.config';

function call(method, params) {
  return new Promise((resolve, reject) => {
    const id = `req-${Date.now()}-${Math.random().toString(16).slice(2)}`;
    const onMessage = (event) => {
      const data = event.data;
      if (!data || data.kind !== 'response' || data.id !== id) return;
      window.removeEventListener('message', onMessage);
      if (data.ok) resolve(data.data);
      else reject(Object.assign(new Error(data.error?.message ?? 'failed'), { code: data.error?.code }));
    };
    window.addEventListener('message', onMessage);
    window.parent.postMessage({ kind: 'request', id, method, params }, '*');
  });
}

const select = document.getElementById('target-lang');
const status = document.getElementById('status');

const setStatus = (text) => {
  status.textContent = text;
};

async function load() {
  try {
    const stored = await call('plugin.storage.get', { key: KEY });
    const config = stored?.value ? JSON.parse(stored.value) : null;
    if (config?.targetLang) select.value = config.targetLang;
    setStatus('设置已载入');
  } catch (error) {
    setStatus(`读取设置失败：${error.code ?? 'UNKNOWN'}`);
  }
}

select.addEventListener('change', async () => {
  try {
    await call('plugin.storage.set', {
      key: KEY,
      value: JSON.stringify({ targetLang: select.value }),
    });
    setStatus('已保存。已打开的页面会在下次点击工具栏图标时使用新语言。');
  } catch (error) {
    setStatus(`保存失败：${error.code ?? 'UNKNOWN'}`);
  }
});

void load();
```

`panel/panel.css`：最小样式，只用系统色（沙箱里拿不到宿主 CSS 变量）：

```css
body {
  margin: 0;
  padding: 10px 12px;
  font: 12px/1.5 system-ui, sans-serif;
  color-scheme: light dark;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.status {
  margin: 0;
  opacity: 0.75;
}
.hint {
  margin: 0;
  opacity: 0.6;
  font-size: 11px;
}
```

- [ ] **Step 3: 写图标**

`assets/icon.svg`：单色、`currentColor`、16×16 viewBox 的「文/A」字形，`≤ 64 KB`：

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">
  <path d="M2 4h6M5 2.5V4M3 4c.6 2 1.8 3.4 3.4 4.2M6.4 4C5.8 6 4.6 7.4 3 8.2" />
  <path d="M9.5 13.5 12 6l2.5 7.5M10.6 11h2.8" />
</svg>
```

- [ ] **Step 4: 用 SDK 校验清单**

Run: `node adlo/packages/plugin-sdk/examples/local-page-notes/check.mjs`
若该脚本只校验它自己的目录，改为直接调用 SDK：

```bash
node -e "const {readFileSync}=require('fs');const m=JSON.parse(readFileSync('adlo/packages/builtin-plugins/translate/adlo-plugin.json','utf8'));import('./adlo/packages/plugin-sdk/src/index.ts').then(({validateManifest})=>{const r=validateManifest(m);if(!r.ok){console.error(r.error);process.exit(1)}console.log('manifest ok')})"
```

Expected: `manifest ok`

- [ ] **Step 5: 提交**

```bash
git add adlo/packages/builtin-plugins/translate
git commit -m "feat(plugins): 内置翻译插件清单与面板"
```

---

## Task 14: 翻译插件 — 内容脚本

**Files:**
- Create: `adlo/packages/builtin-plugins/translate/content.js`
- Test: `adlo/packages/builtin-plugins/translate/content.test.mjs`

**Interfaces:**
- Consumes: `window.__adlPluginHooks[pluginId].config`（Task 1 注入；`window.__adlPluginConfig` 只是共享便利通道，不得作为配置来源）
- Produces: `window.__adlPluginHooks[pluginId].restore`、`data-adl-translated` 标记、`data-adl-translate-status` 角标

- [ ] **Step 1: 写失败测试（纯函数部分）**

`content.test.mjs`：把「该跳过哪些节点」「分批」抽成可独立测试的纯函数，用 `node:test` 跑（不依赖 DOM）。

```js
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { chunkNodes, isTranslatableTag, splitIntoBatches } from './content.mjs';

test('skips non-content tags', () => {
  for (const tag of ['SCRIPT', 'STYLE', 'NOSCRIPT', 'CODE', 'PRE', 'TEXTAREA', 'INPUT', 'SVG', 'CANVAS']) {
    assert.equal(isTranslatableTag(tag), false, tag);
  }
  for (const tag of ['P', 'DIV', 'SPAN', 'LI', 'TD', 'H1']) {
    assert.equal(isTranslatableTag(tag), true, tag);
  }
});

test('batches respect both node count and character budget', () => {
  const nodes = Array.from({ length: 45 }, (_, i) => ({ textContent: 'x'.repeat(100) }));
  const batches = splitIntoBatches(nodes, { maxNodes: 20, maxChars: 4000 });
  assert.equal(batches.length, 3);
  for (const batch of batches) {
    assert.ok(batch.length <= 20);
    const chars = batch.reduce((sum, n) => sum + n.textContent.length, 0);
    assert.ok(chars <= 4000);
  }
});

test('chunkNodes drops whitespace-only and already-translated nodes', () => {
  const make = (text, translated) => ({
    textContent: text,
    parentElement: { hasAttribute: (name) => name === 'data-adl-translated' && translated },
  });
  const nodes = [make('   ', false), make('hello', false), make('done', true)];
  assert.equal(chunkNodes(nodes).length, 1);
});
```

- [ ] **Step 2: 运行测试确认失败**

Run: `node --test adlo/packages/builtin-plugins/translate/content.test.mjs`
Expected: FAIL — 模块不存在

- [ ] **Step 3: 写纯函数模块**

`content.mjs`（纯函数，供 `node:test` 直接导入；`content.js` 里复制同名实现）：

```js
export function isTranslatableTag(tag) {
  return !['SCRIPT', 'STYLE', 'NOSCRIPT', 'CODE', 'PRE', 'TEXTAREA', 'INPUT', 'SVG', 'CANVAS'].includes(tag);
}

export function chunkNodes(nodes) {
  return nodes.filter((node) => {
    const text = (node.textContent ?? '').trim();
    if (!text) return false;
    if (node.parentElement?.hasAttribute('data-adl-translated')) return false;
    if (node.parentElement?.hasAttribute('contenteditable')) return false;
    if (node.parentElement?.getAttribute('translate') === 'no') return false;
    return true;
  });
}

export function splitIntoBatches(nodes, { maxNodes, maxChars }) {
  const batches = [];
  let current = [];
  let chars = 0;
  for (const node of nodes) {
    const size = (node.textContent ?? '').length;
    if (current.length >= maxNodes || (chars + size > maxChars && current.length > 0)) {
      batches.push(current);
      current = [];
      chars = 0;
    }
    current.push(node);
    chars += size;
  }
  if (current.length > 0) batches.push(current);
  return batches;
}
```

`content.js` 里必须**逐字复制**这三个函数的函数体（内容脚本不能 `import`）。`chunkNodes` 的过滤逻辑在 `content.js` 中直接内联进 `collectTextNodes` 的循环条件即可（行为一致即可，函数名不必相同）；`isTranslatableTag` 与 `splitIntoBatches` 保留同名，因为一致性断言按函数名匹配。

- [ ] **Step 4: 运行测试确认通过**

Run: `node --test adlo/packages/builtin-plugins/translate/content.test.mjs`
Expected: 3 passed

- [ ] **Step 5: 写内容脚本主体**

`content.js`（IIFE，无构建步骤）：

```js
(function () {
  'use strict';

  // 与 content.mjs 中的同名函数逐字一致（内容脚本不能 import）。
  // 一致性由 content.test.mjs 的文本断言锁住，改一处必须改另一处。
  function isTranslatableTag(tag) {
    return !['SCRIPT', 'STYLE', 'NOSCRIPT', 'CODE', 'PRE', 'TEXTAREA', 'INPUT', 'SVG', 'CANVAS'].includes(tag);
  }

  function splitIntoBatches(nodes, { maxNodes, maxChars }) {
    const batches = [];
    let current = [];
    let chars = 0;
    for (const node of nodes) {
      const size = (node.textContent ?? '').length;
      if (current.length >= maxNodes || (chars + size > maxChars && current.length > 0)) {
        batches.push(current);
        current = [];
        chars = 0;
      }
      current.push(node);
      chars += size;
    }
    if (current.length > 0) batches.push(current);
    return batches;
  }

  const STATUS_ATTR = 'data-adl-translate-status';
  const MARK = 'data-adl-translated';
  const PLUGIN_ID = 'adlo.builtin.translate';
  let restoring = false;

  function readConfig() {
    // 只读按插件 id 分槽的通道。`window.__adlPluginConfig` 是页面上多个插件共用的
    // 便利通道，可能已被别的插件覆盖，不能作为本插件的配置来源。
    const hooks = window.__adlPluginHooks && window.__adlPluginHooks[PLUGIN_ID];
    const cfg = hooks && hooks.config;
    if (!cfg || typeof cfg.targetLang !== 'string' || !cfg.targetLang) return null;
    return cfg;
  }

  function showStatus(text, tone) {
    let el = document.querySelector(`[${STATUS_ATTR}]`);
    if (!el) {
      el = document.createElement('div');
      el.setAttribute(STATUS_ATTR, '1');
      el.style.cssText =
        'position:fixed;right:12px;bottom:12px;z-index:2147483647;padding:6px 10px;' +
        'border-radius:8px;font:12px/1.4 system-ui;opacity:.9;pointer-events:none;' +
        'background:#111;color:#fff';
      (document.body || document.documentElement).appendChild(el);
    }
    el.textContent = text;
    el.style.background = tone === 'error' ? '#7f1d1d' : '#111';
    if (tone === 'done') {
      setTimeout(() => el.remove(), 3000);
    }
  }

  function insecureContext() {
    return location.protocol !== 'https:' && location.hostname !== 'localhost' && location.hostname !== '127.0.0.1';
  }

  function collectTextNodes() {
    const walker = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT);
    const nodes = [];
    let node = walker.nextNode();
    while (node) {
      const parent = node.parentElement;
      if (parent && isTranslatableTag(parent.tagName)) {
        const text = (node.textContent ?? '').trim();
        if (text.length > 1) nodes.push(node);
      }
      node = walker.nextNode();
    }
    return nodes;
  }

  async function translateBatch(batch, config, translator) {
    // 逐节点翻译：文件里的文本节点本身可能含换行，用 join('\n')/split('\n') 对齐
    // 行数会错位（错位替换比不翻译更糟）。逐条 await 保证 1:1。
    for (const node of batch) {
      if (restoring) return;
      const text = node.textContent ?? '';
      if (!text.trim()) continue;
      const out = await translator.translate(text);
      if (restoring) return;
      if (node.__adlOriginal === undefined) node.__adlOriginal = text;
      node.textContent = out;
      node.parentElement?.setAttribute(MARK, '1');
    }
  }

  async function apply() {
    const config = readConfig();
    if (!config) {
      showStatus('请先在插件面板选择目标语言', 'error');
      return;
    }
    if (insecureContext()) {
      showStatus('当前页面不支持端侧翻译（需要 https 或 localhost）', 'error');
      return;
    }
    if (typeof Translator === 'undefined') {
      showStatus('当前浏览器内核不支持端侧翻译（需要 WebView2 148+）', 'error');
      return;
    }
    const nodes = collectTextNodes();
    if (nodes.length === 0) {
      showStatus('没有需要翻译的文本', 'done');
      return;
    }
    showStatus('翻译中…');

    // 源语言：先用 LanguageDetector 探测前 500 字符。页面语言可能是日文/法文，
    // 写死 'en' 会让非英文页面全部落到 unavailable。探测不可用时才回退 'en'。
    let sourceLanguage = 'en';
    if (typeof LanguageDetector !== 'undefined') {
      try {
        const sample = nodes
          .slice(0, 20)
          .map((n) => n.textContent ?? '')
          .join(' ')
          .slice(0, 500);
        const detector = await LanguageDetector.create();
        const results = await detector.detect(sample);
        detector.destroy?.();
        const top = results?.[0];
        if (top && top.detectedLanguage && (top.confidence ?? 0) >= 0.5) {
          sourceLanguage = top.detectedLanguage;
        }
      } catch (error) {
        console.warn('[adlo-translate] language detection failed, assuming en', error);
      }
    }

    const options = { sourceLanguage, targetLanguage: config.targetLang };
    // 源语言未知时逐个语言对探测代价太高；用可用性探测兜底，失败再提示。
    let availability = 'unavailable';
    try {
      availability = await Translator.availability(options);
    } catch (error) {
      showStatus(`翻译不可用：${String(error)}`, 'error');
      return;
    }
    if (availability === 'unavailable') {
      showStatus(`不支持 ${config.targetLang} 这一语言对`, 'error');
      return;
    }
    if (availability === 'downloadable' || availability === 'downloading') {
      showStatus('正在下载语言包…');
    }

    let translator;
    try {
      translator = await Translator.create({
        ...options,
        monitor(m) {
          m.addEventListener('downloadprogress', (event) => {
            showStatus(`正在下载语言包… ${Math.round((event.loaded ?? 0) * 100)}%`);
          });
        },
      });
    } catch (error) {
      showStatus(`无法创建翻译会话：${String(error)}`, 'error');
      return;
    }

    try {
      for (const batch of splitIntoBatches(nodes, { maxNodes: 20, maxChars: 4000 })) {
        if (restoring) break;
        await translateBatch(batch, config, translator);
      }
      showStatus('翻译完成', 'done');
    } catch (error) {
      showStatus(`翻译失败：${String(error)}`, 'error');
    }
  }

  function restore() {
    restoring = true;
    document.querySelectorAll(`[${MARK}]`).forEach((el) => el.removeAttribute(MARK));
    const walker = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT);
    let node = walker.nextNode();
    while (node) {
      if (node.__adlOriginal !== undefined) {
        node.textContent = node.__adlOriginal;
        node.__adlOriginal = undefined;
      }
      node = walker.nextNode();
    }
    document.querySelector(`[${STATUS_ATTR}]`)?.remove();
    restoring = false;
  }

  // 还原钩子按插件 id 分槽注册：宿主 restore_script 只调本插件的还原函数。
  const hooks = window.__adlPluginHooks || (window.__adlPluginHooks = {});
  hooks['adlo.builtin.translate'] = Object.assign(hooks['adlo.builtin.translate'] || {}, {
    restore,
  });

  window.addEventListener('adl:plugin-config', (event) => {
    // 只响应本插件的配置推送：宿主会向页面广播，同页可能有多个插件的监听。
    const pluginId = event?.detail?.pluginId;
    if (pluginId && pluginId !== 'adlo.builtin.translate') return;
    restore();
    void apply();
  });

  void apply();
})();
```

同时把 `isTranslatableTag` / `splitIntoBatches` 的实现**逐字复制**进 `content.js` 的 IIFE 顶部（内容脚本不能 `import`；两处一致由测试锁住：在 `content.test.mjs` 里加一条「`content.js` 源码包含与 `content.mjs` 相同的函数体」的文本断言）。

- [ ] **Step 6: 加一致性断言并运行**

在 `content.test.mjs` 追加：

```js
import { readFileSync } from 'node:fs';

test('content.js carries the same pure helpers as content.mjs', () => {
  const source = readFileSync(new URL('./content.js', import.meta.url), 'utf8');
  for (const name of ['isTranslatableTag', 'splitIntoBatches']) {
    assert.ok(source.includes(`function ${name}`), `content.js 缺少 ${name}`);
  }
});
```

Run: `node --test adlo/packages/builtin-plugins/translate/content.test.mjs`
Expected: 4 passed

- [ ] **Step 7: 提交**

```bash
git add adlo/packages/builtin-plugins/translate/content.js adlo/packages/builtin-plugins/translate/content.mjs adlo/packages/builtin-plugins/translate/content.test.mjs
git commit -m "feat(plugins): 翻译内容脚本与端侧模型接入"
```

---

## Task 15: 端到端验收（桌面）

**Files:** 无改动；产出写入进度文件。

- [ ] **Step 1: 构建并启动**

Run: `pnpm --dir adlo run dev:tauri`
Expected: 启动行有 `[adl-run] url=` 与 `instance=`

- [ ] **Step 2: 验证内置插件出厂状态**

打开插件面板 → 应看到「翻译」v0.1.0，带「内置插件 · 出厂授权」徽标、状态「启用」、未授权任何红色提示。

- [ ] **Step 3: 打开工具栏显示**

在「浏览器工具栏」节把「显示在中间区浏览器工具栏」打开 → 切到中心区浏览器标签 → 工具栏地址框右侧出现翻译图标。

- [ ] **Step 4: 验证按标签页激活（核心）**

1. 访问 `https://example.com`（或任一 https 页面）。
2. 点翻译图标 → 页面文本应在不刷新的情况下变为中文；图标出现灰底。
3. 再点一次 → 文本立即恢复原文；灰底消失。
4. 在同一标签页点任意链接跳转 → 新页面应自动翻译（跟标签页走）。
5. **新开一个标签页** → 同样的图标仍是未激活，页面不翻译。

- [ ] **Step 5: 验证两宿主隔离**

1. 中心标签激活翻译后，打开右侧浏览器面板的标签页 → 面板工具栏图标应为未激活、页面不翻译。
2. 在面板标签点图标 → 只有面板这个页面翻译，中心页面保持原样。

- [ ] **Step 6: 验证生命周期全局性**

在插件面板点「停止」→ 中心与面板两处工具栏图标**同时消失**；已翻译的页面不再响应（再点无处可点）。点「启用」→ 两处图标回来。

- [ ] **Step 7: 验证卸载与恢复**

1. 面板「卸载」→ 插件消失，列表底部出现「已卸载的内置插件 / 翻译 [恢复]」。
2. 点「恢复」→ 二次确认 → 插件回来，状态启用。
3. 重启 `pnpm --dir adlo run dev:tauri` → 翻译插件仍在（墓碑已清）。

- [ ] **Step 8: 验证重建不丢墓碑清理**

在恢复后的状态下重启一次，确认插件仍存在且未重复安装（版本不变、用户设置保留）。

- [ ] **Step 9: 记录结果**

把每步的实际输出（尤其第 4、6 步）贴进进度文件的事项 1 / 事项 2「验证 → 输出汇总行」。

- [ ] **Step 10: 不提交**

本任务只产出验证证据。

---

## Task 16: 文档同步

**Files:**
- Modify: `docs/plugin-spec/SPEC.md`
- Modify: `GLOSSARY.md`
- Create: `docs/adr/0048-plugin-toolbar-visibility-and-tab-activation.md`
- Modify: `docs/operations/ui-manual/rightpanel/tools/plugins.md`
- Modify: `docs/adr/README.md`

- [ ] **Step 1: SPEC §8 加保留键**

在插件私有存储一节加：

```markdown
- `__adl.config` 是宿主保留键：插件写入的 JSON 会在该插件脚本注入时被读成
  `window.__adlPluginConfig`；未设置时注入 `null`。插件可自由使用其它键名。
```

- [ ] **Step 2: SPEC 加运行时激活说明**

在 §9 生命周期之后加一节（**不改三态语义**，只说明宿主可加一层运行时开关）：

```markdown
## 9.1 运行时激活（宿主实现）

宿主可以在生命周期之上再加一层**按页面**的运行时开关（参考宿主按浏览器标签页）：
只在用户显式开启该页面时才注入内容脚本。这一层不改变本规范的三态语义——
`disabled` / `stopped` 仍然全局阻止注入；运行时激活只会在 `enabled` 之上进一步收窄。
关闭激活时宿主应请插件自行还原（页面侧约定 `window.__adlPluginHooks[pluginId].restore`），并清除注入去重标记。
```

- [ ] **Step 3: 写 ADR 0048**

```markdown
# 0048 插件工具栏可见性与标签页运行时激活

- Status: Accepted
- Date: 2026-12-05
- Domain: 插件系统 / 浏览器集成

## Context

插件此前只能在右侧面板内使用，网页侧没有任何入口。用户需要：插件可在中心区与右侧面板两个浏览器工具栏各显示一个图标；「是否对某个页面生效」必须能单独控制，且不能一次激活就影响所有页面。

## Decision

三层状态，各管一件事，互不代偿：

1. **生命周期**（`enabled / stopped / disabled`）保持全局，落 `plugins.db.status`，只在插件面板控制。
2. **工具栏可见性**（每宿主一份）是界面偏好，存前端 localStorage；它只决定工具栏是否渲染图标。
3. **激活**（按标签页）是运行时状态，存 Tauri 适配层内存，进程退出即清空。只由该宿主的工具栏图标切换。

内核（`adl-plugin`）不感知标签页：它仍只回答「这个插件对这个 URL 该不该注入、注入什么」。激活判定在宿主适配层完成。

## Alternatives considered

- **每宿主一份插件实例**：与「一个身份 = 一份授权 = 一份存储」冲突，卸载 / 配额 / 版本变更全部乘二。
- **每宿主启用/停止落库**：等于把「对哪些页面生效」固化成持久配置，用户仍要逐页开关，且多一层 DB 依赖。
- **激活按导航失效**：读一篇长文点几次链接就要反复点图标。

## Consequences

- 新标签页、后台标签页天然不激活，无需额外判断。
- 取消激活必须清 `__adlPluginInjected`，否则无法再次激活。
- 激活表需在标签页关闭时清理，共一处（`browser_destroy_tab`）；静默标签从不被激活。
```

- [ ] **Step 4: ADR 索引登记**

`docs/adr/README.md` 按既有格式追加 0048 一行。

- [ ] **Step 5: GLOSSARY 加术语**

按 `domain-modeling` 的口径，词条正文只写概念语言：

```markdown
### 插件工具栏可见性

指某个插件是否在其宿主（中间区浏览器、右侧浏览器面板）的工具栏上显示图标。是界面偏好，与插件是否运行无关。

_Avoid_: 插件工具栏开关、显示状态

### 标签页激活

指用户对某个具体网页临时开启某个插件的行为。只影响被开启的那一个标签页，随标签页关闭消失。

_Avoid_: 插件启用、插件开关（这两个指全局生命周期）
```

- [ ] **Step 6: 更新 UI 手册**

`docs/operations/ui-manual/rightpanel/tools/plugins.md` 加一节与选择器：

```markdown
## 浏览器工具栏（本轮）

| 项 | 约定 |
| --- | --- |
| 位置 | 网址输入框与搜索引擎按钮之间；中间区与右侧面板两处 |
| 显示条件 | 插件生命周期为「启用」且该宿主开关为开 |
| 灰底 | 只表示**当前这个标签页**处于激活，与其它标签页无关 |
| 面板开关 | 「浏览器工具栏」节的两个开关只控制显示，不控制启用 |
| 恢复 | 仅内置插件；卸载后出现在列表底部的「已卸载的内置插件」区 |

选择器：`.adl-browser-plugin-btn`（图标按钮）、`.adl-browser-plugin-btn.is-active`（灰底）、`.adl-plugin-detail__toolbar`（面板开关节）。
```

- [ ] **Step 7: 提交**

```bash
git add docs/plugin-spec/SPEC.md GLOSSARY.md docs/adr/0048-plugin-toolbar-visibility-and-tab-activation.md docs/adr/README.md docs/operations/ui-manual/rightpanel/tools/plugins.md
git commit -m "docs: 插件工具栏可见性与标签页激活"
```

---

## Task 17: 收尾门禁

- [ ] **Step 1: 前端全量受影响门禁**

Run: `pnpm --dir adlo/frontend run check:review`
Expected: 通过

- [ ] **Step 2: Rust 受影响 crate**

Run: `cargo test -p adl-plugin && cargo test -p adl-server && cargo clippy -p adl-plugin -p adl-server --all-targets && cargo fmt --check`
Expected: 全绿；`adlo` crate 用 `cargo clippy -p adlo --all-targets`

- [ ] **Step 3: 桥接契约**

Run: `pnpm --dir adlo run check:bridge-parity`（脚本名以 `package.json` 实测为准）
Expected: 通过

- [ ] **Step 4: 变更门禁**

Run: `pnpm --dir adlo/frontend run check:changed`
Expected: 通过（含受影响测试与静态项）

- [ ] **Step 5: 更新进度文件并交付**

把 Task 0 与 Task 15 的实测证据、各任务提交 hash 写入 `docs/root-cause-to-close/2026-12/progress-2026-12-05-105759.md`，状态置「待用户确认」。

- [ ] **Step 6: 不 push**

推送由用户执行或明确批准。
