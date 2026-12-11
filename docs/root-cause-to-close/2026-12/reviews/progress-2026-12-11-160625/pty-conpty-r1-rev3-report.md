## 范围

- scope：pty-conpty；phase：r1；rev：3。
- 快照：`C:\Users\31432\AppData\Local\Temp\opencode\review-diffs-r1-rev1`（`manifest-r1-rev3.md`，base `6162f58`，本 scope 30 个文件）。只读 rev3 全量 diff；rev2 报告仅用于核对上轮 finding 编号与措辞。
- 本 scope 内 rev3 唯一变更：`adlo/crates/rust-pty/VENDORED.md`。对 rev2/rev3 两套快照逐文件比对 SHA-256（本 scope 全部 `*-r1-rev2.diff` vs `*-r1-rev3.diff`），只有该文件哈希不同；其余 29 个文件（`conpty.rs`、`conpty_library.rs`、`rust_pty_impl.rs`、`conpty_passthrough.rs`、两个 `VENDORED` 之外的 vendored 源码、`Cargo.toml`/`Cargo.lock`、`tauri.conf.json`、两个二进制）与 rev2 逐字节相同，故 rev2 对它们的结论继续有效、不存在「改了代码但快照没体现」的面。
- 只读复核：未跑测试套件、未跑 cargo；未启动 dev server / 浏览器 / 端口；未使用 `git diff/log/show`；未改源码，只写本报告。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（low，`crates/rust-pty/VENDORED.md` 补丁 1 描述旧结构）已关闭。** 逐句对照最终代码：
  - 类型名：`VENDORED.md:24`「进程级 `OnceLock<ConptyApi>`」= `conpty.rs:38` `static CONPTY_API: OnceLock<ConptyApi>`。旧的 `OnceLock<Option<ConptyApi>>` 写法已不存在。
  - 捕获结构：`VENDORED.md:29-32`「`ConPty::new` 在创建时解析一次实现并存入 `api: Option<&'static ConptyApi>` 字段，`close`/`resize` 只用该字段」= `conpty.rs:182` 唯一一处 `let api = conpty_api();`、`:223-224` `api` 入结构体、`:135` 字段声明、`:247` 与 `:305` 两处 `match self.api`。旧的「在 `new` / `close` / `resize` 三处统一 `match conpty_api()`」已删除。
  - 语义后果：`VENDORED.md:30-32`「安装晚于某个 HPCON 创建也不会让该句柄跨实现释放/调整」由上述结构直接成立；`conpty_passthrough.rs:31-44` 把「`let api = conpty_api();` 计数 1」「`match self.api` 计数 2」「字段类型为 `api: Option<&'static ConptyApi>`」写成断言，即文档承诺的正是门禁锁住的结构，两者不再互相矛盾。
  - 安装语义：`VENDORED.md:34`「已安装时 `set_conpty_library` 直接返回 `Ok(())`，不再加载第二个模块」= `conpty.rs:76-80` 早退分支（先 `CONPTY_API.get().is_some()` 再 `Ok(())`）。
  - 失败语义：`VENDORED.md:33`「加载失败时不安装并返回 `ConptyLibraryError`」= `conpty.rs:83-85`（`?` 传播，未 `set`）与 `:95-100`、`:105-111`；宿主侧回退见 `conpty_library.rs:84-90`。
  - `dwFlags`：`VENDORED.md:36`「保持 0，并在 `new()` 处注释原因」= `conpty.rs:184-188` 注释 + `:196`/`:203` 实参 `0`。
- **附加核对（本轮重点）**
  - 旧结构残留：全仓 `grep "conpty_api"` 只剩 `conpty.rs` 的定义（`:120-122`）、`new` 的一处调用（`:182`）与源码锁文本（`conpty_passthrough.rs:32`）；`grep "OnceLock<ConptyApi>"`/`"match self.api"` 只命中代码与源码锁。`VENDORED.md` 全文已无「三处统一 `match conpty_api()`」「`OnceLock<Option<ConptyApi>>`」或等价表述；其中 `:60` 的「对上述三处做文本断言」指「接线」一节的前三个 bullet（路由 / 安装点 / 资源），与测试四个用例一一对应，不是结构描述，无误导。
  - 补丁 1 之外逐句相符：补丁 2 的 `pub use conpty::{…, ConptyLibraryError, set_conpty_library}` = `windows.rs:42`，crate 根重导出 = `lib.rs:63`；补丁 3 的「非 workspace 成员」= `adlo/Cargo.toml:3-31` 的显式 members 不含 `crates/rust-pty`，「路由」= `:109-112`，「当前 `Cargo.lock` 无 `proptest`」= 全表零命中，「`autotests = false`」= `crates/rust-pty/Cargo.toml:21`，「发布包未附 LICENSE」= 该目录无 LICENSE/COPYING 文件。
  - 「同步上游的做法」第 3 步 `cargo test -p adl-pty` 与包名一致（`crates/pty/Cargo.toml:2` `name = "adl-pty"`），且该包确有 `tests/conpty_passthrough.rs` 与 `conpty_library` 单测。
  - 变更面判定：rev3 只改文档文本，未触碰任何被源码锁断言的字符串所在文件，因此本次修复不可能引入结构回归；`conpty.rs` 与 `conpty_passthrough.rs` 与 rev2 逐字节相同，rev2 的 F1–F4 关闭结论继续成立。

## 新增发现

- 无。

## 记录不修

- `VENDORED.md:66-67` 的「同步上游的做法」第 2 步 grep 清单仍只有三项目标（`set_conpty_library`、`ConptyLibraryError`、无 `[dev-dependencies]`），没有单列上轮建议的「`match self.api` 计数 2 / `conpty_api()` 一次」。不构成缺陷：第 3 步 `cargo test -p adl-pty` 会跑 `conpty_passthrough.rs:31-44`，捕获结构与计数由测试而非 grep 锁定；补丁 1 正文也已写明「只用该字段」。
- `conpty_library.rs:9-10`「`set_conpty_library` 在进程内只解析一次并在三个调用点共用同一份函数指针」仍是「解析点 + 使用点」的合并表述（实际解析在 `new` 一次、三个调用点共用同一实例）。事实仍成立，非错误注释；rev2 已记录，按「不影响行为、可随下次编辑收紧」保留。
- `conpty.rs:76-77`「Lateral consoles keep the implementation captured at creation」措辞仍费解（rev2 已记录），但语义正确（先创建的控制台保留创建时的实现），不涉及事实错误。
- `conpty.rs:129-134` 字段文档最后一句「Reading the process-global API at call time would only be safe while no console exists at installation」是设计理由而非可测断言（rev2 已记录）。
- 源码锁对文本形态敏感（`"let api = conpty_api();"`、`"match self.api"`、字段类型字面量）；这是源码锁的既定取舍，错误信息已写明契约（rev2 已记录）。
- vendored `unix/*` 与 `windows.rs`/`child.rs`/`async_adapter.rs` 等未打补丁区的英文绝对化措辞沿用 `claims-ack-r1-rev3.md` 的论证（上游原文、本仓未改），不重复计。
- 本 scope 其余文件（含 `resources/conpty/VENDORED.md` 与两个二进制的大小/SHA-256/Authenticode 声明）与 rev2 逐字节相同，rev2/rev1 的复核结论继续有效。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
