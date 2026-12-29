//! Adlo Browser Engine wrapper entrypoint (CEF OSR sidecar).
//!
//! Pins the engine identity/protocol revision to the same baseline as
//! `env-baseline.json` and `env-deps.json`. With feature `cef`,
//! `--cef-smoke` drives a real offscreen CEF browser (initialize → open tab →
//! pump message loop → report OSR paint callbacks). The socket host loop still
//! wires the same `cef_runtime` primitives (see `NOTICE.md`).

mod browser_data;
#[cfg(feature = "cef")]
mod cef_runtime;
mod downloads;
mod engine_state;
mod extensions;
#[allow(dead_code)] // dead-code-allow: protocol helpers used by feature-gated paths and tests
mod protocol;
mod server;
#[cfg(all(windows, feature = "cef"))]
mod shared_texture_readback;
mod wire;

const ENGINE_BIN_NAME: &str = "adlo-browser-engine";
const ENGINE_REVISION: u32 = 77;
const CEF_VERSION: &str = "158.0.7";
const CEF_BUILD: &str = "158.1.0";
const ENGINE_VERSION: &str = "158.0.7-77";
const REQUIRED_BUNDLE_FILES: &[&str] = &[
    "Adlo Browser Engine/adlo-browser-engine.exe",
    "Adlo Browser Engine/adlo-browser-engine.dll",
    "Adlo Browser Engine/chrome_elf.dll",
    "Adlo Browser Engine/libcef.dll",
    "Adlo Browser Engine/dxcompiler.dll",
    "Adlo Browser Engine/resources.pak",
    "Adlo Browser Engine/icudtl.dat",
    "Adlo Browser Engine/chrome_200_percent.pak",
    "Adlo Browser Engine/v8_context_snapshot.bin",
    "Adlo Browser Engine/chrome_100_percent.pak",
    "Adlo Browser Engine/CREDITS.html",
    "Adlo Browser Engine/LICENSE.txt",
];

fn describe_json() -> String {
    serde_json::json!({
        "name": "Adlo Browser Engine",
        "engine_revision": ENGINE_REVISION,
        "cef_version": CEF_VERSION,
        "cef_build": CEF_BUILD,
        "version": ENGINE_VERSION,
    })
    .to_string()
}

fn missing_bundle_files(stage_dir: &std::path::Path) -> Vec<&'static str> {
    REQUIRED_BUNDLE_FILES.iter().copied().filter(|rel| !stage_dir.join(rel).is_file()).collect()
}

fn verify_stage_json(stage_dir: &std::path::Path) -> String {
    let missing = missing_bundle_files(stage_dir);
    serde_json::json!({
        "stage": stage_dir.display().to_string(),
        "ok": missing.is_empty(),
        "missing": missing,
    })
    .to_string()
}

fn main() {
    #[cfg(feature = "cef")]
    if let Some(code) = cef_runtime::maybe_handle_subprocess() {
        std::process::exit(code);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--describe") {
        println!("{}", describe_json());
        return;
    }
    #[cfg(feature = "cef")]
    if args.iter().any(|arg| arg == "--cef-selftest") {
        let hash = cef_runtime::api_hash();
        let args_ok = cef_runtime::args_constructible();
        println!("{}", serde_json::json!({ "cef_api_hash": hash, "args_ok": args_ok }));
        return;
    }
    #[cfg(feature = "cef")]
    if let Some(pos) = args.iter().position(|arg| arg == "--cef-smoke") {
        let url = args
            .get(pos + 1)
            .cloned()
            .unwrap_or_else(|| "data:text/html,<h1>Adlo CEF OSR smoke</h1>".to_string());
        let profile = args
            .get(pos + 2)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("adlo-cef-smoke"));
        let timeout_ms = args.get(pos + 3).and_then(|value| value.parse().ok()).unwrap_or(10_000);
        match cef_runtime::osr_smoke(&profile, &url, timeout_ms) {
            Ok(report) => {
                println!("{report}");
                return;
            },
            Err(error) => {
                eprintln!("--cef-smoke failed: {error}");
                std::process::exit(1);
            },
        }
    }
    if let Some(pos) = args.iter().position(|arg| arg == "--verify-stage") {
        let Some(dir) = args.get(pos + 1) else {
            eprintln!("--verify-stage requires a directory");
            std::process::exit(2);
        };
        let path = std::path::PathBuf::from(dir);
        let report = verify_stage_json(&path);
        println!("{report}");
        if !missing_bundle_files(&path).is_empty() {
            std::process::exit(1);
        }
        return;
    }
    if let Some(pos) = args.iter().position(|arg| arg == "--listen") {
        let Some(path) = args.get(pos + 1) else {
            eprintln!("--listen requires a socket path");
            std::process::exit(2);
        };
        #[cfg(feature = "cef")]
        {
            if std::env::var_os("ADLO_CEF_SOFTWARE").is_some() {
                cef_runtime::set_software_compositing(true);
            }
            let profile = args
                .iter()
                .position(|arg| arg == "--profile")
                .and_then(|profile_pos| args.get(profile_pos + 1))
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| std::env::temp_dir().join("adlo-browser-engine-profile"));
            let extensions: Vec<std::path::PathBuf> = args
                .iter()
                .enumerate()
                .filter_map(|(index, arg)| {
                    (arg == "--extension")
                        .then(|| args.get(index + 1))
                        .flatten()
                        .map(std::path::PathBuf::from)
                })
                .collect();
            if let Err(error) = cef_runtime::serve_socket_with_cef(
                std::path::Path::new(path),
                &profile,
                &extensions,
            ) {
                eprintln!("--listen failed: {error}");
                std::process::exit(1);
            }
            return;
        }
        #[cfg(not(feature = "cef"))]
        {
            if let Err(error) =
                server::serve_socket(std::path::Path::new(path), server::EngineInfo::default())
            {
                eprintln!("--listen failed: {error}");
                std::process::exit(1);
            }
            return;
        }
    }
    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("{ENGINE_BIN_NAME} {ENGINE_VERSION}");
        return;
    }
    eprintln!(
        "{ENGINE_BIN_NAME} {ENGINE_VERSION}: CEF OSR sidecar ready (use --listen --profile <dir>)"
    );
    std::process::exit(2);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_matches_bundled_env_baseline() {
        let raw = include_str!("../../src-tauri/resources/env-baseline.json");
        let baseline: serde_json::Value = serde_json::from_str(raw).expect("baseline json");
        let cef = &baseline["cef"];
        assert_eq!(cef["version"].as_str(), Some(CEF_VERSION));
        assert_eq!(cef["engine_revision"].as_u64(), Some(u64::from(ENGINE_REVISION)));
        assert_eq!(cef["cef_build"].as_str(), Some(CEF_BUILD));
        assert_eq!(ENGINE_VERSION, format!("{CEF_VERSION}-{ENGINE_REVISION}"));
    }

    #[test]
    fn describe_json_exposes_engine_identity() {
        let value: serde_json::Value = serde_json::from_str(&describe_json()).expect("json");
        assert_eq!(value["name"], "Adlo Browser Engine");
        assert_eq!(value["engine_revision"], 77);
        assert_eq!(value["version"], "158.0.7-77");
    }

    #[test]
    fn verify_stage_reports_missing_and_complete_bundles() {
        let root = std::env::temp_dir().join(format!(
            "adl-engine-stage-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        ));
        let bundle = root.join("Adlo Browser Engine");
        std::fs::create_dir_all(&bundle).expect("mkdir");
        for rel in REQUIRED_BUNDLE_FILES {
            let name = rel.trim_start_matches("Adlo Browser Engine/");
            std::fs::write(bundle.join(name), b"x").expect("write");
        }
        let ok: serde_json::Value = serde_json::from_str(&verify_stage_json(&root)).expect("json");
        assert_eq!(ok["ok"], true);
        std::fs::remove_file(bundle.join("libcef.dll")).expect("remove");
        let bad: serde_json::Value = serde_json::from_str(&verify_stage_json(&root)).expect("json");
        assert_eq!(bad["ok"], false);
        assert!(bad["missing"].as_array().is_some_and(|a| a.len() == 1));
        let _ = std::fs::remove_dir_all(&root);
    }
}
