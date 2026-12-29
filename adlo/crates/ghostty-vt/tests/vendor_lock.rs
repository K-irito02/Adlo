use std::path::{Path, PathBuf};

const DLL_SHA256: &str = "ee214517b438c068ef941d7c60cba24b92df00bc61b5810118756c66bac040a1";
const LIB_SHA256: &str = "937450db3857c0aa3adb11d0fc88ac54b9c3ee48b42410c6beb85d728627c493";

fn resource_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/libghostty-vt")
}

fn sha256_file(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    hex::encode(digest)
}

#[test]
fn pinned_runtime_assets_match_checksums_and_manifest() {
    let root = resource_dir();
    let x64 = root.join("x64");
    for file in ["ghostty-vt.dll", "ghostty-vt.lib", "LICENSE", "README.md", "include/ghostty/vt.h"]
    {
        assert!(x64.join(file).is_file(), "missing pinned asset: {file}");
    }
    assert_eq!(sha256_file(&x64.join("ghostty-vt.dll")), DLL_SHA256);
    assert_eq!(sha256_file(&x64.join("ghostty-vt.lib")), LIB_SHA256);
    let license = std::fs::read_to_string(x64.join("LICENSE")).expect("license");
    assert!(license.contains("MIT License"));
    assert!(license.contains("Mitchell Hashimoto"));
    let vendored = std::fs::read_to_string(root.join("VENDORED.md")).expect("VENDORED.md");
    assert!(vendored.contains("60682358c929102311e06f73581359bbf2f14deeb6aa146ceb56d013755a2d7c"));
    assert!(vendored.contains("libghostty-vt 1.1.0"));
    assert!(vendored.contains(DLL_SHA256), "VENDORED.md must record the pinned DLL hash");
    assert!(vendored.contains(LIB_SHA256), "VENDORED.md must record the pinned lib hash");
}

#[test]
fn rune_packaging_ships_the_runtime_dll_beside_the_server() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let package_script = std::fs::read_to_string(workspace.join("scripts/package-rune.mjs"))
        .expect("package script");
    assert!(
        package_script.contains("\"resources\""),
        "package-rune.mjs must stage the shared resources directory"
    );
    assert!(
        package_script.contains("ghostty-vt.dll"),
        "package-rune.mjs must copy ghostty-vt.dll beside adl-server.exe"
    );
    let nsis_script = std::fs::read_to_string(workspace.join("scripts/package-rune-nsis.mjs"))
        .expect("nsis script");
    assert!(nsis_script.contains("ghostty-vt.dll"), "installer must ship ghostty-vt.dll");
    assert!(nsis_script.contains("resources"), "installer must ship resources/");
    let notices = std::fs::read_to_string(workspace.join("rune-app/src/i18n_catalog.rs"))
        .expect("rune notices catalog");
    assert!(notices.contains("aboutNoticeLibghosttyVt"));
    let license = resource_dir().join("x64/LICENSE");
    assert!(license.is_file(), "missing libghostty-vt LICENSE at {}", license.display());
}
