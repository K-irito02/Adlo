## 范围

- scope：rust-harness
- phase：r1
- rev：3
- 审阅文件（scope ownership 全部 3 个；rev3 diff 与当前源码逐行对照）：
  - `adlo/crates/download-source/src/lib.rs`（字段文档:27-33、`Default`:36-50、默认值用例:724-735）
  - `adlo/crates/server/src/handlers/harness.rs`（`managed_terminal_env`:403-483、`refresh_managed_bins`:702-815、`source_status_inner`:1065-1107、`save_isolated_session_db`:1132-1153、测试模块:1355-1469）
  - `adlo/crates/server/src/router.rs:157`（路由改名）
- 只读上下文（不产出 finding）：`adlo/crates/pty/src/managed_bins.rs:80-94`（`user_value_blocks_injection` / `is_forced_managed_key`）、`adlo/crates/pty/src/rust_pty_impl.rs:40-50`（注入落地）、`adlo/crates/harness-version/src/lib.rs:818-857`（`resolve_effective_source`）、`adlo/frontend/src/httpBridge.ts:1286`（消费者路径/字段名核对）。
- 未运行任何测试 / 门禁 / dev server；未占用端口、未留下进程（纯读码 + 删除性推演）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

### F2(low) 「开关=库」写成事实 → **已关闭**

- 两处点名位置都已改为条件表述：
  - `download-source/src/lib.rs:31`：「开=**默认**走本应用自己的库（用户已在环境里显式设置 `OPENCODE_DB` 时以用户值为准）」。
  - `harness.rs:707-708`：「只由 `opencode_isolated_session_db` 决定**默认**用哪一份库（开=本应用独立库；用户已在环境里显式设置 `OPENCODE_DB` 时仍以用户值为准）」。
- 证据（链路核对，不只看文案）：`rust_pty_impl.rs:43-49` 对非强制键调用 `user_value_blocks_injection(std::env::var_os(&key))`，用户非空值时不覆盖；`managed_bins.rs:92-94` 的强制键集合只有 `XDG_DATA_HOME` / `XDG_STATE_HOME` / `OPENCODE_DISABLE_AUTOUPDATE`，**不含** `OPENCODE_DB` → 注释的「以用户值为准」与实现一致。
- 同段另一句「只要版本来源解析为宿主托管，新终端会话就使用该版本」也可证实：`refresh_managed_bins` 的 `installed`（728-730）是 `resolve_effective_source` 的 `has_host` 入参，`Host` ⇒ `installed` ⇒ `selected` 必为 `Some` ⇒ `line` 必为 `Some`（726-736），`dirs` 必非空并经 `terminal_path_from` 注入 PATH，与本轮删除 `injection_enabled` 后的实现相符（不是残留旧语义）。

### F3(low) `XDG_CONFIG_HOME` 归因错误 → **已关闭**

- 两处归因都已重写，且不再声称由 `Global.home` 派生配置目录：
  - 函数注释 `harness.rs:415-418`：「`XDG_CONFIG_HOME` 显式固定到真实用户配置目录，保证配置与认证不随 home 重定向漂移」。
  - 行内注释 `harness.rs:445-446`：「home 被重定向后不能再依赖默认配置目录：显式把 `XDG_CONFIG_HOME` 固定到真实用户配置目录，保证用户的 opencode 配置/认证仍然可用」。
- 与最终代码对照（451-471）：先 `std::env::var_os("XDG_CONFIG_HOME")`（沿用用户已有值）→ 否则 `real_home/.config`（`OPENCODE_ORIGINAL_HOME`/`USERPROFILE`/`HOME`/`HOMEDRIVE+HOMEPATH`）→ 都解析不到时回退 `managed/config` 并 `tracing::warn!`。主路径「固定到真实用户配置目录」成立，兜底分支有告警（见「记录不修」第 3 条）。
- 职责边界也正确：`update_home_dir`（108-111）与 443-444 保留的 `Global.home` 说法只用于 `/update` 安装法（`Path.home`），不再牵扯配置目录。

### F4(low) 「恒注入」清单含条件注入的 `OPENCODE_GIT_BASH_PATH` → **已关闭**

- `harness.rs:419` 已拆成独立句：「另外，找到 Git Bash 时还会注入 `OPENCODE_GIT_BASH_PATH`（缺失则不注入）」；「恒注入」组（415-418）只保留 `OPENCODE_TEST_HOME` / `XDG_CONFIG_HOME` / `XDG_CACHE_HOME`。
- 与最终代码对照：三项在 v2 分支无条件 push（447-450 / 471 / 474）；`OPENCODE_GIT_BASH_PATH` 只在 `if let Some(wrapper) = git_bash_wrapper`（475-480）时 push，而 `git_bash_wrapper` 仅由 `resolve_git_bash` 命中时赋值（760-771，缺失只记 debug 日志）。分组与实现逐句一致。

## 新增发现

- 无。

本轮新增/改写的注释逐句回扫结论（无新的绝对措辞）：

- 「**恒注入**（与数据隔离无关）」：v2 分支 447-474 三项无条件 push，成立。
- 「只在宿主托管版本生效时调用」：`active` 仅在 `EffectiveSource::Host` + `selected` + `line` 时取 `Some`（733-736），`env` 只由 `active` 派生（783-792），成立。
- 「`OPENCODE_DB`：仅在开启独立会话库时注入」：432-435，成立。
- 「关闭时沿用用户值」（`XDG_DATA_HOME` / `XDG_STATE_HOME`）：关闭时不 push（437-442），继承进程环境，成立。
- 测试标题/注释与断言一致：`refresh_managed_bins_injects_version_without_isolating_session_db`（1355-1391）、`source_status_exposes_isolated_session_db`（1393-1409）、`managed_env_switches_session_db_isolation_by_flag`（1411-1469）的标题承诺均有会变红的断言；用例内注释（1360 / 1367 / 1381 / 1416 / 1427 / 1432 / 1457）与相邻断言相符。

## 记录不修

- （预存，rev2 已记，本轮未触碰）`harness.rs:451` 的 `OPENCODE_ORIGINAL_HOME` 全仓仍只有读取方；已确认零生产者（全仓 grep 仅此 1 处），属无效兜底分支，不影响行为与文案事实。
- （预存，不在本轮 diff，rev2 已记）`adlo/crates/pty/src/managed_bins.rs:3-4` 模块注释仍写「把对应版本的 bin 目录与数据隔离变量一起登记」；开关关闭后 env 可能只含非隔离变量。文件不属本轮 rev3 变更。
- （防御路径）`XDG_CONFIG_HOME` 无法解析真实 home 时回退 `managed/config` 并 warn（461-470），注释只描述了主路径「固定到真实用户配置目录」，未提兜底；该分支仅在环境异常时触发且不静默，主路径文案与代码一致，故不判需修复。
- （风格，rev2 已记）`harness.rs:415-421` 仍逐项复述变量清单，违简报 §5.8「可枚举清单不复述」的建议；不影响正确性。
- （预存，rev2 已记）`refresh_managed_bins:718-720` 配置加载失败仍静默按默认值继续（隔离降为关），非本轮引入。
- （观察）`managed_env_switches_session_db_isolation_by_flag` 的 Git Bash 分支只以 `Some(wrapper)` 调用（1434 / 1459），未覆盖 `None`；F4 只是注释措辞修正，`if let Some` 的缺失分支无需测试锁定。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
