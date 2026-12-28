//! Adlo Browser Engine wrapper entrypoint (CEF OSR sidecar).
//!
//! Skeleton for Slice 3: pins the engine identity/protocol revision to the same
//! baseline as `env-baseline.json` and `env-deps.json`. The CEF bindings and
//! OSR host loop are ported from OpenCode's MIT `apps/browser-engine` in the
//! next slice (see `NOTICE.md`).

const ENGINE_BIN_NAME: &str = "adlo-browser-engine";
const ENGINE_REVISION: u32 = 77;
const CEF_VERSION: &str = "158.0.7";
const CEF_BUILD: &str = "158.1.0";
const ENGINE_VERSION: &str = "158.0.7-77";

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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--describe") {
        println!("{}", describe_json());
        return;
    }
    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("{ENGINE_BIN_NAME} {ENGINE_VERSION}");
        return;
    }
    eprintln!(
        "{ENGINE_BIN_NAME} {ENGINE_VERSION}: CEF OSR host loop is not implemented yet (Slice 3 port pending)"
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
}
