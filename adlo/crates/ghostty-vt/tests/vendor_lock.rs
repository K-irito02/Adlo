use std::path::{Path, PathBuf};

const DLL_SHA256: &str = "ee214517b438c068ef941d7c60cba24b92df00bc61b5810118756c66bac040a1";
const LIB_SHA256: &str = "937450db3857c0aa3adb11d0fc88ac54b9c3ee48b42410c6beb85d728627c493";

fn resource_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources/libghostty-vt")
}

fn macro_body<'a>(hooks: &'a str, name: &str) -> &'a str {
    let marker = format!("!macro {name}");
    let start = hooks.find(&marker).unwrap_or_else(|| panic!("missing installer macro {name}"));
    let rest = &hooks[start..];
    let end =
        rest.find("!macroend").unwrap_or_else(|| panic!("unterminated installer macro {name}"));
    &rest[..end]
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
fn manifest_and_install_hook_ship_the_runtime_dll() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let conf = std::fs::read_to_string(workspace.join("src-tauri/tauri.conf.json"))
        .expect("tauri.conf.json");
    assert!(conf.contains("resources/libghostty-vt/x64/ghostty-vt.dll"));
    assert!(conf.contains("resources/libghostty-vt/x64/LICENSE"));
    let hooks =
        std::fs::read_to_string(workspace.join("src-tauri/installer-hooks.nsh")).expect("hooks");
    let postinstall = macro_body(&hooks, "NSIS_HOOK_POSTINSTALL");
    assert!(
        postinstall.contains(
            "CopyFiles /SILENT \"$INSTDIR\\resources\\libghostty-vt\\x64\\ghostty-vt.dll\" \"$INSTDIR\\ghostty-vt.dll\""
        ),
        "POSTINSTALL must copy the runtime DLL beside adl-server.exe"
    );
    let preuninstall = macro_body(&hooks, "NSIS_HOOK_PREUNINSTALL");
    assert!(
        preuninstall.contains("Delete \"$INSTDIR\\ghostty-vt.dll\""),
        "PREUNINSTALL must remove the runtime DLL"
    );
    assert!(macro_body(&hooks, "NSIS_HOOK_PREINSTALL").contains("adl-server.exe"));
    let notices = std::fs::read_to_string(
        workspace.join("frontend/src/app/features/about/thirdPartyNotices.ts"),
    )
    .expect("notices");
    assert!(notices.contains("name: 'libghostty-vt'"));
    assert!(notices.contains("aboutNoticeLibghosttyVt"));
}
