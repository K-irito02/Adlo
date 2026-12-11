//! 外挂 ConPTY 接线的源码锁。
//!
//! 这条链路横跨「vendored rust-pty 补丁」与「workspace 路由 + 打包资源」两处，
//! 每处都是链路保持可用的必要条件，而普通行为测试发现不了它们的静默还原。
//! 因此对源码文件做文本断言：改动或删除时应先让本用例变红，而不是等打包后
//! 才发现终端退回 in-box conhost 重绘（TUI 残影问题重新出现）。
//!
//! - vendored `conpty.rs` 仍暴露加载入口并从 DLL 取三个入口点；
//! - `adl-pty` 真的调用了它（不是只把函数留在库里）；
//! - workspace 仍把 `rust-pty` 指向本地副本（删掉 `[patch.crates-io]` 会静默回上游）；
//! - 打包清单仍随包分发 `conpty.dll` 与同目录的 `OpenConsole.exe`。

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
    // 三个调用点必须走同一份函数指针（外挂 HPCON 不能交给 in-box 释放/调整）。
    assert_eq!(
        conpty.matches("match conpty_api()").count(),
        3,
        "new/close/resize must all dispatch through the same resolved conpty API"
    );
}

#[test]
fn adl_pty_installs_the_loader_before_spawning() {
    let wiring = include_str!("../src/conpty_library.rs");
    assert!(wiring.contains("rust_pty::set_conpty_library"), "adl-pty no longer installs the DLL");
    let spawn_site = include_str!("../src/rust_pty_impl.rs");
    assert!(
        spawn_site.contains("ensure_conpty_library()"),
        "PTY spawn must install the out-of-box conpty.dll before creating a session"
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
