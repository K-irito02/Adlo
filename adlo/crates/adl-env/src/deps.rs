//! Canonical environment dependency descriptors.
//!
//! The descriptor table is `frontend/src/shared/env-deps.json`, included at
//! compile time and shared with the frontend via a direct JSON import. Each
//! descriptor declares capabilities (source modes, hosted install location,
//! baseline field, installability, versionless signal, wire shape, copy keys,
//! runbook); providers keep their own detection/install implementations.

use std::collections::HashSet;
use std::sync::LazyLock;

use adl_errors::AppError;
use serde::{Deserialize, Deserializer, Serialize};

use crate::SourceMode;

const DESCRIPTORS_JSON: &str = include_str!("../../../frontend/src/shared/env-deps.json");

/// Wire shape of a dependency section in `EnvStatus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WireShape {
    /// A `DependencyState` section (`meetsBaseline` is a boolean).
    Dependency,
    /// A probe section (`netprobe`).
    Probe,
}

/// Settings-group block a dependency row renders in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DepBlock {
    Runtime,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostedInstall {
    pub name: String,
    pub marker: String,
}

/// Deserialize a nullable field while still requiring the key to be present
/// (serde otherwise treats a missing `Option` field as `None`).
fn nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DepDescriptor {
    pub key: String,
    pub ui_key: String,
    pub wire_shape: WireShape,
    #[serde(deserialize_with = "nullable")]
    pub block: Option<DepBlock>,
    pub label_key: String,
    pub desc_key: String,
    pub hint_key: String,
    pub missing_status_key: String,
    #[serde(deserialize_with = "nullable")]
    pub official_url: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub official_link_key: Option<String>,
    pub source_modes: Vec<SourceMode>,
    pub installable: bool,
    pub versionless: bool,
    #[serde(deserialize_with = "nullable")]
    pub baseline_field: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub hosted: Option<HostedInstall>,
    pub runbook: String,
    pub detectable: bool,
    pub recheckable: bool,
}

impl DepDescriptor {
    fn supports_mode(&self, mode: SourceMode) -> bool {
        self.source_modes.contains(&mode)
    }

    /// Whether a hosted install root exists for this dependency (`host` source mode).
    pub fn supports_host(&self) -> bool {
        self.supports_mode(SourceMode::Host)
    }

    /// Whether the user can supply an explicit executable path (`custom` source mode).
    pub fn supports_custom_path(&self) -> bool {
        self.supports_mode(SourceMode::Custom)
    }

    /// Whether the UI exposes a source switcher for this dependency.
    pub(crate) fn is_operable(&self) -> bool {
        self.supports_host() || self.supports_custom_path()
    }
}

fn validate_descriptors(descriptors: &[DepDescriptor]) -> Result<(), String> {
    if descriptors.is_empty() {
        return Err("env dependency manifest: expected a non-empty array".into());
    }
    let mut keys = HashSet::new();
    let mut ui_keys = HashSet::new();
    for descriptor in descriptors {
        if descriptor.key.is_empty() || descriptor.ui_key.is_empty() {
            return Err("env dependency manifest: key and uiKey must be non-empty".into());
        }
        if !keys.insert(descriptor.key.as_str()) {
            return Err(format!("env dependency manifest: duplicate key {}", descriptor.key));
        }
        if !ui_keys.insert(descriptor.ui_key.as_str()) {
            return Err(format!("env dependency manifest: duplicate uiKey {}", descriptor.ui_key));
        }
        if descriptor.source_modes.is_empty() {
            return Err(format!("{}: sourceModes must not be empty", descriptor.key));
        }
        for (index, mode) in descriptor.source_modes.iter().enumerate() {
            if descriptor.source_modes[..index].contains(mode) {
                return Err(format!("{}: duplicate source mode", descriptor.key));
            }
        }
        if descriptor.hosted.is_some() != descriptor.supports_host() {
            return Err(format!("{}: hosted presence must match host source mode", descriptor.key));
        }
        if descriptor.official_url.is_some() != descriptor.official_link_key.is_some() {
            return Err(format!(
                "{}: officialUrl and officialLinkKey must be paired",
                descriptor.key
            ));
        }
        if descriptor.installable
            && (descriptor.hosted.is_none() || descriptor.wire_shape != WireShape::Dependency)
        {
            return Err(format!(
                "{}: installable requires a hosted dependency section",
                descriptor.key
            ));
        }
        if (descriptor.wire_shape == WireShape::Dependency) != descriptor.block.is_some() {
            return Err(format!(
                "{}: dependency sections need a display block; probes do not",
                descriptor.key
            ));
        }
        if descriptor.wire_shape == WireShape::Dependency
            && descriptor.versionless != descriptor.baseline_field.is_none()
        {
            return Err(format!("{}: versionless must match a null baselineField", descriptor.key));
        }
        if descriptor.wire_shape == WireShape::Probe
            && (descriptor.baseline_field.is_some() || descriptor.recheckable)
        {
            return Err(format!(
                "{}: probes cannot carry a baseline or be rechecked",
                descriptor.key
            ));
        }
    }
    Ok(())
}

/// Parse and validate a descriptor manifest (tests also feed synthetic fixtures).
fn parse_descriptors(json: &str) -> Result<Vec<DepDescriptor>, String> {
    let descriptors: Vec<DepDescriptor> =
        serde_json::from_str(json).map_err(|error| error.to_string())?;
    validate_descriptors(&descriptors)?;
    Ok(descriptors)
}

static DESCRIPTORS: LazyLock<Vec<DepDescriptor>> = LazyLock::new(|| {
    parse_descriptors(DESCRIPTORS_JSON).expect("env-deps.json descriptor manifest must be valid")
});

static KEYS: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| DESCRIPTORS.iter().map(|descriptor| descriptor.key.as_str()).collect());

/// All dependency descriptors in canonical order.
pub fn all() -> &'static [DepDescriptor] {
    DESCRIPTORS.as_slice()
}

/// Canonical dependency keys in manifest order.
pub fn keys() -> &'static [&'static str] {
    KEYS.as_slice()
}

fn by_key(key: &str) -> Option<&'static DepDescriptor> {
    DESCRIPTORS.iter().find(|descriptor| descriptor.key == key)
}

/// Look up a descriptor or fail with the same `InvalidInput` wording as
/// config/handler dep validation (`unknown env dependency: <dep>`).
pub fn require(key: &str) -> Result<&'static DepDescriptor, AppError> {
    by_key(key).ok_or_else(|| AppError::InvalidInput(format!("unknown env dependency: {key}")))
}

#[cfg(test)]
mod tests {
    use super::{DepBlock, WireShape, all, by_key, keys, parse_descriptors, require};
    use crate::SourceMode;
    use crate::providers::{bash, cef, git, node};

    const EXPECTED_FIELDS: [&str; 18] = [
        "baselineField",
        "block",
        "descKey",
        "detectable",
        "hintKey",
        "hosted",
        "installable",
        "key",
        "labelKey",
        "missingStatusKey",
        "officialLinkKey",
        "officialUrl",
        "recheckable",
        "runbook",
        "sourceModes",
        "uiKey",
        "versionless",
        "wireShape",
    ];

    #[test]
    fn manifest_declares_seven_dependencies_in_canonical_order() {
        assert_eq!(keys(), ["node", "git", "bash", "cef", "webview2", "adlserver", "netprobe"]);
        assert_eq!(all().len(), 7);
        assert!(require("bogus").is_err());
        assert_eq!(require("netprobe").unwrap().key, "netprobe");
    }

    #[test]
    fn every_descriptor_carries_every_manifest_field() {
        let raw: serde_json::Value = serde_json::from_str(super::DESCRIPTORS_JSON).unwrap();
        let rows = raw.as_array().expect("descriptor array");
        assert_eq!(rows.len(), all().len());
        for row in rows {
            let object = row.as_object().expect("descriptor object");
            let mut actual: Vec<&str> = object.keys().map(String::as_str).collect();
            actual.sort_unstable();
            let mut expected = EXPECTED_FIELDS.to_vec();
            expected.sort_unstable();
            assert_eq!(actual, expected, "descriptor field set drifted");
        }
    }

    #[test]
    fn descriptor_capabilities_match_expected_table() {
        struct Expected {
            key: &'static str,
            ui_key: &'static str,
            wire_shape: WireShape,
            block: Option<DepBlock>,
            source_modes: &'static [SourceMode],
            installable: bool,
            versionless: bool,
            baseline_field: Option<&'static str>,
            hosted: Option<(&'static str, &'static str)>,
            runbook: &'static str,
            official_url: Option<&'static str>,
            official_link_key: Option<&'static str>,
            label_key: &'static str,
            detectable: bool,
            recheckable: bool,
        }
        let all_modes =
            &[SourceMode::Auto, SourceMode::System, SourceMode::Host, SourceMode::Custom][..];
        let base_modes = &[SourceMode::Auto, SourceMode::System][..];
        let expected = [
            Expected {
                key: "node",
                ui_key: "node",
                wire_shape: WireShape::Dependency,
                block: Some(DepBlock::Runtime),
                source_modes: all_modes,
                installable: true,
                versionless: false,
                baseline_field: Some("node.stable"),
                hosted: Some(("env-hosted/node", "node.exe")),
                runbook: "env-node",
                official_url: Some("https://nodejs.org/"),
                official_link_key: Some("environmentOfficialSite"),
                label_key: "environmentDepNode",
                detectable: true,
                recheckable: true,
            },
            Expected {
                key: "git",
                ui_key: "git",
                wire_shape: WireShape::Dependency,
                block: Some(DepBlock::Runtime),
                source_modes: all_modes,
                installable: true,
                versionless: false,
                baseline_field: Some("git.stable"),
                hosted: Some(("env-hosted/git", "cmd/git.exe")),
                runbook: "env-git-bash",
                official_url: Some("https://git-scm.com/"),
                official_link_key: Some("environmentOfficialSite"),
                label_key: "environmentDepGit",
                detectable: true,
                recheckable: true,
            },
            Expected {
                key: "bash",
                ui_key: "bash",
                wire_shape: WireShape::Dependency,
                block: Some(DepBlock::Runtime),
                source_modes: all_modes,
                installable: false,
                versionless: true,
                baseline_field: None,
                hosted: Some(("env-hosted/git", "bin/bash.exe")),
                runbook: "env-git-bash",
                official_url: Some("https://git-scm.com/"),
                official_link_key: Some("environmentOfficialSite"),
                label_key: "environmentDepBash",
                detectable: true,
                recheckable: true,
            },
            Expected {
                key: "cef",
                ui_key: "cef",
                wire_shape: WireShape::Dependency,
                block: Some(DepBlock::Runtime),
                source_modes: &[SourceMode::Host][..],
                installable: true,
                versionless: false,
                baseline_field: Some("cef.version"),
                hosted: Some(("env-hosted/cef", "Adlo Browser Engine/adlo-browser-engine.exe")),
                runbook: "env-cef",
                official_url: Some("https://github.com/anomalyco/cef-builds"),
                official_link_key: Some("environmentOfficialSite"),
                label_key: "environmentDepCef",
                detectable: true,
                recheckable: true,
            },
            Expected {
                key: "webview2",
                ui_key: "webview2",
                wire_shape: WireShape::Dependency,
                block: Some(DepBlock::System),
                source_modes: base_modes,
                installable: false,
                versionless: false,
                baseline_field: Some("webview2.minimum"),
                hosted: None,
                runbook: "env-webview2",
                official_url: Some("https://developer.microsoft.com/microsoft-edge/webview2/"),
                official_link_key: Some("environmentWebview2DownloadPage"),
                label_key: "environmentDepWebview2",
                detectable: true,
                recheckable: true,
            },
            Expected {
                key: "adlserver",
                ui_key: "adlserver",
                wire_shape: WireShape::Dependency,
                block: Some(DepBlock::System),
                source_modes: base_modes,
                installable: false,
                versionless: true,
                baseline_field: None,
                hosted: None,
                runbook: "env-adlserver",
                official_url: None,
                official_link_key: None,
                label_key: "environmentDepAdlserver",
                detectable: true,
                recheckable: true,
            },
            Expected {
                key: "netprobe",
                ui_key: "net",
                wire_shape: WireShape::Probe,
                block: None,
                source_modes: base_modes,
                installable: false,
                versionless: true,
                baseline_field: None,
                hosted: None,
                runbook: "env-net-download",
                official_url: None,
                official_link_key: None,
                label_key: "environmentDepNet",
                detectable: true,
                recheckable: false,
            },
        ];
        assert_eq!(all().len(), expected.len());
        for (descriptor, want) in all().iter().zip(expected.iter()) {
            assert_eq!(descriptor.key, want.key);
            assert_eq!(descriptor.ui_key, want.ui_key);
            assert_eq!(descriptor.wire_shape, want.wire_shape);
            assert_eq!(descriptor.block, want.block);
            assert_eq!(descriptor.source_modes, want.source_modes);
            assert_eq!(descriptor.installable, want.installable);
            assert_eq!(descriptor.versionless, want.versionless);
            assert_eq!(descriptor.baseline_field.as_deref(), want.baseline_field);
            assert_eq!(
                descriptor.hosted.as_ref().map(|h| (h.name.as_str(), h.marker.as_str())),
                want.hosted
            );
            assert_eq!(descriptor.runbook, want.runbook);
            assert_eq!(descriptor.official_url.as_deref(), want.official_url);
            assert_eq!(descriptor.official_link_key.as_deref(), want.official_link_key);
            assert_eq!(descriptor.label_key, want.label_key);
            assert_eq!(descriptor.detectable, want.detectable);
            assert_eq!(descriptor.recheckable, want.recheckable);
            assert!(descriptor.is_operable() == want.source_modes.contains(&SourceMode::Host));
        }
        assert!(by_key("node").unwrap().supports_custom_path());
        assert!(!by_key("netprobe").unwrap().supports_host());
    }

    #[test]
    fn hosted_metadata_matches_provider_constants() {
        for descriptor in all() {
            let expected = match descriptor.key.as_str() {
                "node" => Some((node::HOSTED_NAME, node::MARKER_REL)),
                "git" => Some((git::HOSTED_NAME, git::MARKER_REL)),
                "bash" => Some((git::HOSTED_NAME, bash::HOSTED_MARKER_REL)),
                "cef" => Some((cef::HOSTED_NAME, cef::MARKER_REL)),
                _ => None,
            };
            let actual = descriptor
                .hosted
                .as_ref()
                .map(|hosted| (hosted.name.as_str(), hosted.marker.as_str()));
            assert_eq!(actual, expected, "hosted metadata drifted for {}", descriptor.key);
        }
    }

    #[test]
    fn baseline_fields_resolve_in_bundled_resource() {
        let baseline: serde_json::Value =
            serde_json::from_str(include_str!("../../../src-tauri/resources/env-baseline.json"))
                .expect("bundled env-baseline.json parses");
        for descriptor in all() {
            match descriptor.baseline_field.as_deref() {
                Some(field) => {
                    let (section, key) = field.split_once('.').unwrap_or_else(|| {
                        panic!("{}: baselineField must be section.key", descriptor.key)
                    });
                    assert!(
                        baseline
                            .get(section)
                            .and_then(|value| value.get(key))
                            .and_then(serde_json::Value::as_str)
                            .is_some(),
                        "{}: baselineField {field} missing from env-baseline.json",
                        descriptor.key
                    );
                },
                None => assert!(
                    descriptor.versionless,
                    "{}: missing baselineField requires versionless",
                    descriptor.key
                ),
            }
        }
    }

    #[test]
    fn synthetic_manifest_accepts_a_new_dependency_and_rejects_drift() {
        let raw: serde_json::Value = serde_json::from_str(super::DESCRIPTORS_JSON).unwrap();
        let mut rows = raw.as_array().cloned().unwrap();
        let mut extra = rows[0].clone();
        extra["key"] = serde_json::json!("deno");
        extra["uiKey"] = serde_json::json!("deno");
        extra["labelKey"] = serde_json::json!("environmentDepDeno");
        extra["hosted"] = serde_json::json!({
            "name": "env-hosted/deno",
            "marker": "deno.exe"
        });
        rows.push(extra.clone());
        let parsed = parse_descriptors(&serde_json::to_string(&rows).unwrap()).expect("new dep");
        assert!(parsed.iter().any(|descriptor| descriptor.key == "deno"));
        let added = parsed.iter().find(|descriptor| descriptor.key == "deno").unwrap();
        assert_eq!(added.ui_key, "deno");
        assert!(added.supports_host());

        let mut missing_field = extra.clone();
        missing_field.as_object_mut().unwrap().remove("hosted");
        rows.pop();
        rows.push(missing_field);
        let err = parse_descriptors(&serde_json::to_string(&rows).unwrap())
            .expect_err("missing nullable field must fail");
        assert!(err.contains("hosted"), "unexpected error: {err}");

        let mut duplicate = rows.clone();
        duplicate.pop();
        duplicate.push(rows[0].clone());
        let err = parse_descriptors(&serde_json::to_string(&duplicate).unwrap())
            .expect_err("duplicate key must fail");
        assert!(err.contains("duplicate key"), "unexpected error: {err}");
    }
}
