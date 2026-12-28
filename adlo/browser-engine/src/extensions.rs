//! Extension wire snapshot types (ported from OpenCode `extensions/mod.rs`, MIT).
//! The MV3 extension host itself is ported with the CEF OSR slice.
#![allow(dead_code)]

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtensionActionSnapshot {
    pub ext_id: String,
    pub name: String,
    pub version: String,
    pub title: String,
    pub popup: Option<String>,
    pub options: Option<String>,
    pub icon: Option<String>,
    pub badge_text: String,
    pub badge_color: Option<String>,
    pub badge_text_color: Option<String>,
    pub enabled: bool,
}

/// One verified unpacked extension registered with the engine host.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtensionManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub action: Option<ExtensionActionSnapshot>,
}

/// Permissions the extension host currently recognizes (MV3 subset).
pub const KNOWN_PERMISSIONS: &[&str] =
    &["tabs", "storage", "notifications", "scripting", "activeTab", "alarms"];

/// Validate a Chromium extension id: 32 lowercase letters in `a..=p`.
pub fn validate_extension_id(id: &str) -> Result<(), String> {
    if id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b)) {
        Ok(())
    } else {
        Err(format!("invalid extension id: {id}"))
    }
}

/// Validate an extension's requested permissions against the known allowlist.
pub fn validate_permissions(permissions: &[String]) -> Result<(), String> {
    for permission in permissions {
        if !KNOWN_PERMISSIONS.contains(&permission.as_str()) {
            return Err(format!("unknown extension permission: {permission}"));
        }
    }
    Ok(())
}

/// In-memory extension registry (MV3 host state comes with the CEF extension
/// host slice; this owns listing/unregistering snapshots for `EngineMsg::ExtensionsState`).
#[derive(Debug, Default)]
pub struct ExtensionRegistry {
    extensions: std::collections::BTreeMap<String, ExtensionManifest>,
}

impl ExtensionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, manifest: ExtensionManifest) -> bool {
        if validate_extension_id(&manifest.id).is_err()
            || manifest.version.trim().is_empty()
            || self.extensions.contains_key(&manifest.id)
        {
            return false;
        }
        if validate_permissions(&manifest.permissions).is_err() {
            return false;
        }
        self.extensions.insert(manifest.id.clone(), manifest);
        true
    }

    pub fn unregister(&mut self, ext_id: &str) -> bool {
        self.extensions.remove(ext_id).is_some()
    }

    pub fn get(&self, ext_id: &str) -> Option<&ExtensionManifest> {
        self.extensions.get(ext_id)
    }

    pub fn len(&self) -> usize {
        self.extensions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.extensions.is_empty()
    }

    pub fn actions(&self) -> Vec<ExtensionActionSnapshot> {
        self.extensions.values().filter_map(|manifest| manifest.action.clone()).collect()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ShimMetrics {
    pub sw_boots: u64,
    pub sw_attach_to_resume_us: Vec<u64>,
    pub sw_shim_eval_us: Vec<u64>,
    pub page_boots: u64,
    pub page_attach_to_resume_us: Vec<u64>,
    pub page_shim_eval_us: Vec<u64>,
    pub rpc_calls: u64,
    pub sw_restarts: u64,
    #[serde(default)]
    pub sw_uncaught_exceptions: u64,
    #[serde(default)]
    pub sw_exception_samples: Vec<String>,
    #[serde(default)]
    pub sw_wakes: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(id: &str) -> ExtensionManifest {
        ExtensionManifest {
            id: id.into(),
            name: "Demo".into(),
            version: "1.0.0".into(),
            permissions: vec!["tabs".into()],
            action: Some(ExtensionActionSnapshot {
                ext_id: id.into(),
                name: "Demo".into(),
                version: "1.0.0".into(),
                title: "Demo".into(),
                popup: None,
                options: None,
                icon: None,
                badge_text: String::new(),
                badge_color: None,
                badge_text_color: None,
                enabled: true,
            }),
        }
    }

    #[test]
    fn extension_id_must_be_32_chromium_letters() {
        let valid = "abcdefghijklmnopabcdefghijklmnop";
        assert!(validate_extension_id(valid).is_ok());
        assert!(validate_extension_id("ext-a").is_err());
        assert!(validate_extension_id("ABCDEFGHIJKLMNOPABCDEFGHIJKLMNOP").is_err());
        let mut registry = ExtensionRegistry::new();
        let mut bad = manifest("ext-a");
        bad.id = "ext-a".into();
        assert!(!registry.register(bad));
        let mut ok = manifest(valid);
        ok.action.as_mut().unwrap().ext_id = valid.into();
        assert!(registry.register(ok));
    }

    const ID_A: &str = "abcdefghijklmnopabcdefghijklmnop";

    #[test]
    fn registry_registers_lists_and_unregisters_extensions() {
        let mut registry = ExtensionRegistry::new();
        assert!(registry.is_empty());
        assert!(registry.register(manifest(ID_A)));
        assert!(!registry.register(manifest(ID_A)));
        assert!(!registry.register(manifest("")));
        assert_eq!(registry.len(), 1);
        assert_eq!(registry.actions().len(), 1);
        assert_eq!(registry.get(ID_A).unwrap().name, "Demo");
        assert!(registry.unregister(ID_A));
        assert!(!registry.unregister(ID_A));
        assert!(registry.is_empty());
    }

    #[test]
    fn registry_rejects_unknown_permissions() {
        let mut registry = ExtensionRegistry::new();
        let mut bad = manifest("abcdefghijklmnopabcdefghijklmnop");
        bad.permissions = vec!["<all_urls>".into()];
        assert!(!registry.register(bad));
        assert!(registry.is_empty());
        assert!(validate_permissions(&["tabs".into(), "storage".into()]).is_ok());
        assert!(validate_permissions(&["bogus".into()]).is_err());
    }
}
