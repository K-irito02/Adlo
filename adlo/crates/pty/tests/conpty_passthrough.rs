//! 外挂 ConPTY 接线的源码锁。
//!
//! 这条链路横跨「vendored rust-pty 补丁」与「workspace 路由 + 打包资源」两处，
//! 每处都是链路保持可用的必要条件，而普通行为测试发现不了它们的静默还原。
//! 因此对源码文件做文本断言：改动或删除时应先让本用例变红，而不是等打包后
//! 才发现终端退回 in-box conhost 重绘（TUI 残影问题重新出现）。
//!
//! - vendored `conpty.rs` 仍暴露加载入口并从 DLL 取三个入口点；
//! - `adl-pty` 在第一次 `NativePtySystem::spawn` **之前**调用它（不是只把函数留在库里）；
//! - workspace 仍把 `rust-pty` 指向本地副本（删掉 `[patch.crates-io]` 会让编译失败，
//!   因为上游没有 `set_conpty_library`——静默面是安装调用被挪走而 patch 还在）；
//! - 打包清单仍随包分发 `conpty.dll` 与同目录的 `OpenConsole.exe`；
//! - resize 前 reader 仍调用 vendored adapter 提供的 pending read 排空 helper。

use std::path::Path;

#[test]
fn vendored_rust_pty_keeps_out_of_box_conpty_loader() {
    let conpty = include_str!("../../rust-pty/src/windows/conpty.rs");
    assert!(
        conpty.contains("pub fn set_conpty_library"),
        "vendored conpty.rs lost the out-of-box loader entry point"
    );
    for export in ["CreatePseudoConsole", "ClosePseudoConsole", "ResizePseudoConsole"] {
        assert!(
            conpty.contains(&format!("windows_sys::s!(\"{export}\")")),
            "vendored conpty.rs no longer resolves {export} from the loaded library"
        );
    }
    // 同源保证是结构性的：只在创建时解析全局实现并记在 ConPty 上，close/resize
    // 只用该字段（外挂 HPCON 不能交给 in-box 释放/调整，反之亦然）。
    assert_eq!(
        conpty.matches("let api = conpty_api();").count(),
        1,
        "only ConPty::new may resolve the process-global conpty API"
    );
    assert_eq!(
        conpty.matches("match self.api").count(),
        2,
        "close and resize must dispatch through the implementation captured at creation"
    );
    assert!(
        conpty.contains("api: Option<&'static ConptyApi>"),
        "ConPty must capture the creating implementation"
    );
}

#[test]
fn adl_pty_installs_the_loader_before_spawning() {
    let wiring = include_str!("../src/conpty_library.rs");
    assert!(wiring.contains("rust_pty::set_conpty_library"), "adl-pty no longer installs the DLL");
    let spawn_site = include_str!("../src/rust_pty_impl.rs");
    let install = spawn_site
        .find("ensure_conpty_library()")
        .expect("PTY spawn must install the out-of-box conpty.dll");
    let spawn = spawn_site
        .find("NativePtySystem::spawn")
        .expect("PTY spawn site must still call NativePtySystem::spawn");
    // 顺序即安全前提：首个 HPCON 创建前安装，否则它会被 in-box 创建、却被外挂实现关闭。
    assert!(
        install < spawn,
        "install the conpty.dll before NativePtySystem::spawn creates the first console"
    );
}

#[test]
fn vendored_async_adapter_exposes_pending_read_drain_for_resize() {
    let adapter = include_str!("../../rust-pty/src/windows/async_adapter.rs");
    for needle in [
        "pub fn take_ready_read",
        "pub fn read_in_progress",
        "pub fn output_bytes_available",
        "pub fn read_available_now",
    ] {
        assert!(
            adapter.contains(needle),
            "vendored async_adapter.rs lost resize-boundary helper `{needle}`"
        );
    }
    let reader = include_str!("../src/session_manager.rs");
    for needle in [
        "async fn drain_before_resize",
        "drain_before_resize(m, emitter.as_ref(), &sid).await",
        "source.take_ready_result()",
        "source.is_read_in_flight()",
        "source.has_buffered_output()",
        "source.read_buffered_now()",
    ] {
        assert!(reader.contains(needle), "session_manager.rs resize drain lost `{needle}`");
    }
    let drain_call = reader
        .find("drain_before_resize(m, emitter.as_ref(), &sid).await")
        .expect("reader resize path must call drain_before_resize");
    let resize_call = reader
        .find("m.resize(WindowSize::new(cols, rows))")
        .expect("reader resize path must still apply PTY resize");
    assert!(
        drain_call < resize_call,
        "drain_before_resize must run before m.resize in the reader resize path"
    );
}

#[test]
fn workspace_routes_rust_pty_to_the_vendored_copy() {
    let manifest = include_str!("../../../Cargo.toml");
    assert!(
        manifest.contains("rust-pty = { path = \"crates/rust-pty\" }"),
        "workspace no longer patches rust-pty to the vendored fork"
    );
}

#[test]
fn bundle_ships_the_conpty_dll_with_its_host() {
    let conf = include_str!("../../../src-tauri/tauri.conf.json");
    for file in ["conpty.dll", "OpenConsole.exe"] {
        assert!(
            conf.contains(&format!("resources/conpty/x64/{file}")),
            "tauri.conf.json no longer bundles resources/conpty/x64/{file}"
        );
    }
    // conpty.dll 从自身目录启动 OpenConsole.exe：两者必须一起入库。
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources/conpty/x64");
    for file in ["conpty.dll", "OpenConsole.exe"] {
        assert!(
            dir.join(file).is_file(),
            "missing bundled conpty asset: {}",
            dir.join(file).display()
        );
    }
}
