//! Links the pinned official libghostty-vt 1.1.0 Windows x64 DLL/import library
//! and copies the runtime DLL beside the built binary and its test executables.

use std::env;
use std::fs;
use std::path::PathBuf;

const RUNTIME_DIR: &str = "../../src-tauri/resources/libghostty-vt/x64";
const IMPORT_LIB: &str = "ghostty-vt.lib";
const RUNTIME_DLL: &str = "ghostty-vt.dll";

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let asset_dir = manifest_dir.join(RUNTIME_DIR);
    let import_lib = asset_dir.join(IMPORT_LIB);
    let dll = asset_dir.join(RUNTIME_DLL);

    assert!(
        import_lib.is_file(),
        "missing pinned libghostty-vt import library: {}",
        import_lib.display()
    );
    assert!(dll.is_file(), "missing pinned libghostty-vt runtime DLL: {}", dll.display());

    println!("cargo:rerun-if-changed={}", import_lib.display());
    println!("cargo:rerun-if-changed={}", dll.display());
    println!("cargo:rustc-link-search=native={}", asset_dir.display());
    println!("cargo:rustc-link-lib=dylib=ghostty-vt");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    assert_eq!(
        (target_os.as_str(), target_env.as_str()),
        ("windows", "msvc"),
        "libghostty-vt prebuilt assets are currently pinned for x86_64-pc-windows-msvc only"
    );

    // OUT_DIR = <target>/<profile>/build/<pkg>-<hash>/out
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let profile_dir = out_dir
        .ancestors()
        .nth(3)
        .expect("OUT_DIR must live under target/<profile>/build/<pkg>/out");
    for dest_dir in [profile_dir.to_path_buf(), profile_dir.join("deps")] {
        if dest_dir.is_dir() {
            copy_if_changed(&dll, &dest_dir.join(RUNTIME_DLL));
        }
    }
    // adl-server binary lives in profile_dir/resources/... at runtime for bundled
    // resources; copy beside the debug/release executables as well.
    copy_beside_profile_exe(&dll, profile_dir);
}

fn copy_if_changed(src: &std::path::Path, dst: &std::path::Path) {
    let same = fs::metadata(src)
        .ok()
        .zip(fs::metadata(dst).ok())
        .is_some_and(|(s, d)| s.len() == d.len() && s.modified().ok() == d.modified().ok());
    if !same {
        fs::copy(src, dst).unwrap_or_else(|error| {
            panic!("failed to copy {} -> {}: {error}", src.display(), dst.display())
        });
    }
}

fn copy_beside_profile_exe(src: &std::path::Path, profile_dir: &std::path::Path) {
    copy_if_changed(src, &profile_dir.join(RUNTIME_DLL));
}
