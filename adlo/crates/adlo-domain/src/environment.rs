//! Fixed environment dependency descriptors, CEF baseline constants and pure
//! source resolution rules.

use adlo_protocol::{EnvDepStatus, EnvStatusKind, SourceMode};

/// The single CEF distribution build paired with this Adlo release.
pub const CEF_BASELINE: &str = "158.1.0";
/// Files that must exist in a usable Adlo Browser Engine distribution. Paths
/// are relative to the CEF distribution root.
pub const CEF_REQUIRED_FILES: [&str; 12] = [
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

/// Descriptive metadata for one dependency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DepSpec {
    pub key: &'static str,
    pub baseline: &'static str,
    pub label_key: &'static str,
    /// Relative directory under the data root for host-managed copies.
    pub hosted_dir: &'static str,
    pub installable: bool,
}

/// The fixed six dependencies in wizard order.
pub const DEPS: [DepSpec; 6] = [
    DepSpec {
        key: "node",
        baseline: "24.22.1",
        label_key: "env.node",
        hosted_dir: "env-hosted/node",
        installable: true,
    },
    DepSpec {
        key: "git",
        baseline: "2.56.0",
        label_key: "env.git",
        hosted_dir: "env-hosted/git",
        installable: true,
    },
    DepSpec {
        key: "bash",
        baseline: "",
        label_key: "env.bash",
        hosted_dir: "env-hosted/bash",
        installable: true,
    },
    DepSpec {
        key: "cef",
        baseline: CEF_BASELINE,
        label_key: "env.cef",
        hosted_dir: "env-hosted/cef",
        installable: true,
    },
    DepSpec {
        key: "dsh",
        baseline: "",
        label_key: "env.dsh",
        hosted_dir: "env-hosted/dsh",
        installable: true,
    },
    DepSpec {
        key: "opencode",
        baseline: "",
        label_key: "env.opencode",
        hosted_dir: "env-hosted/opencode",
        installable: true,
    },
];

/// Look up a dependency descriptor.
pub fn spec(key: &str) -> Option<&'static DepSpec> {
    DEPS.iter().find(|spec| spec.key == key)
}

/// Whether `key` names one of the fixed six dependencies.
pub fn is_known_dep(key: &str) -> bool {
    spec(key).is_some()
}

/// Every dependency accepts the four source modes.
pub fn supported_modes(_key: &str) -> Vec<SourceMode> {
    vec![
        SourceMode::Auto,
        SourceMode::System,
        SourceMode::Host,
        SourceMode::Custom,
    ]
}

/// Outcome of probing one concrete source candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub source: SourceMode,
    pub available: bool,
    pub meets_baseline: bool,
    pub version: Option<String>,
    pub path: Option<String>,
    pub error: Option<String>,
    /// A configured candidate that exists but is invalid (bad path, missing
    /// CEF assets, unreadable executable). Missing means simply not installed.
    pub invalid: bool,
}

impl Candidate {
    pub fn missing(source: SourceMode, reason: impl Into<String>) -> Self {
        Self {
            source,
            available: false,
            meets_baseline: false,
            version: None,
            path: None,
            error: Some(reason.into()),
            invalid: false,
        }
    }

    pub fn invalid(
        source: SourceMode,
        path: Option<String>,
        version: Option<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            source,
            available: false,
            meets_baseline: false,
            version,
            path,
            error: Some(reason.into()),
            invalid: true,
        }
    }

    pub fn found(
        source: SourceMode,
        version: Option<String>,
        path: String,
        meets_baseline: bool,
    ) -> Self {
        Self {
            source,
            available: true,
            meets_baseline,
            version,
            path: Some(path),
            error: None,
            invalid: false,
        }
    }
}

/// Result of applying source priority/non-fallback rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolution {
    pub status: EnvStatusKind,
    pub effective: Option<SourceMode>,
    pub candidate: Option<Candidate>,
    pub error: Option<String>,
}

fn ready(candidate: Candidate) -> Resolution {
    Resolution {
        status: EnvStatusKind::Ready,
        effective: Some(candidate.source),
        candidate: Some(candidate),
        error: None,
    }
}

fn outdated(candidate: Candidate, baseline: &str) -> Resolution {
    let version = candidate
        .version
        .clone()
        .unwrap_or_else(|| "unknown".into());
    Resolution {
        status: EnvStatusKind::Outdated,
        effective: Some(candidate.source),
        error: Some(format!(
            "version {version} is older than required baseline {baseline}"
        )),
        candidate: Some(candidate),
    }
}

fn unavailable(candidate: Candidate) -> Resolution {
    Resolution {
        status: if candidate.invalid {
            EnvStatusKind::Invalid
        } else {
            EnvStatusKind::Missing
        },
        effective: None,
        error: candidate
            .error
            .clone()
            .or_else(|| Some("dependency is not installed".into())),
        candidate: Some(candidate),
    }
}

fn resolve_one(candidate: Candidate, baseline: &str) -> Resolution {
    if !candidate.available {
        return unavailable(candidate);
    }
    if !candidate.meets_baseline {
        return outdated(candidate, baseline);
    }
    ready(candidate)
}

/// Apply the source rules.
///
/// * `auto` checks host, then system, then custom and returns the first ready
///   candidate. This is the only mode allowed to fall through to a lower
///   priority candidate.
/// * `system`, `host` and `custom` inspect only their own candidate. Missing or
///   invalid candidates never silently fall back; `ready` requires the baseline.
pub fn resolve(
    mode: SourceMode,
    host: Candidate,
    system: Candidate,
    custom: Candidate,
    baseline: &str,
) -> Resolution {
    match mode {
        SourceMode::Auto => {
            let candidates = [host, system, custom];
            for candidate in candidates.iter().cloned() {
                if candidate.available && candidate.meets_baseline {
                    return ready(candidate);
                }
            }
            if let Some(candidate) = candidates.iter().find(|candidate| candidate.available) {
                return outdated(candidate.clone(), baseline);
            }
            if let Some(candidate) = candidates.iter().find(|candidate| candidate.invalid) {
                return unavailable(candidate.clone());
            }
            let reasons = candidates
                .iter()
                .filter_map(|candidate| candidate.error.clone())
                .collect::<Vec<_>>()
                .join("; ");
            unavailable(Candidate::missing(
                SourceMode::Auto,
                if reasons.is_empty() {
                    "not found in host, system or custom sources".into()
                } else {
                    reasons
                },
            ))
        }
        SourceMode::Host => resolve_one(host, baseline),
        SourceMode::System => resolve_one(system, baseline),
        SourceMode::Custom => resolve_one(custom, baseline),
    }
}

/// Build a wire status from a resolution, preserving the selected mode.
pub fn to_status(
    spec: &DepSpec,
    mode: SourceMode,
    custom_path: Option<String>,
    resolution: Resolution,
) -> EnvDepStatus {
    let candidate = resolution.candidate.as_ref();
    EnvDepStatus {
        key: spec.key.to_string(),
        version: candidate.and_then(|candidate| candidate.version.clone()),
        baseline: spec.baseline.to_string(),
        status: resolution.status,
        effective: resolution.effective,
        mode,
        supported_modes: supported_modes(spec.key),
        path: candidate.and_then(|candidate| candidate.path.clone()),
        error: resolution.error,
        custom_path,
    }
}

fn numeric_parts(value: &str) -> Vec<u64> {
    value
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['.', '-', '+', ' '])
        .take_while(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
        .filter_map(|part| part.parse::<u64>().ok())
        .collect()
}

/// Compare dotted numeric versions (`v24.22.1`, `158.1.0`). A full semantic
/// version is not required because CEF builds and some tools use non-semver
/// dotted versions.
pub fn compare_version(actual: &str, baseline: &str) -> std::cmp::Ordering {
    let left = numeric_parts(actual);
    let right = numeric_parts(baseline);
    for index in 0..left.len().max(right.len()) {
        let a = left.get(index).copied().unwrap_or(0);
        let b = right.get(index).copied().unwrap_or(0);
        match a.cmp(&b) {
            std::cmp::Ordering::Equal => {}
            other => return other,
        }
    }
    std::cmp::Ordering::Equal
}

/// Whether a version meets a baseline. An empty baseline means versionless and
/// any present value is acceptable.
pub fn meets_baseline(actual: &str, baseline: &str) -> bool {
    if baseline.trim().is_empty() {
        return true;
    }
    !numeric_parts(actual).is_empty()
        && compare_version(actual, baseline) != std::cmp::Ordering::Less
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(source: SourceMode, version: &str) -> Candidate {
        Candidate::found(
            source,
            Some(version.into()),
            format!("/{source:?}/{version}"),
            true,
        )
    }

    fn missing(source: SourceMode) -> Candidate {
        Candidate::missing(source, format!("{source:?} source is not installed"))
    }

    #[test]
    fn fixed_six_dependencies_are_in_wizard_order() {
        assert_eq!(
            DEPS.iter().map(|spec| spec.key).collect::<Vec<_>>(),
            ["node", "git", "bash", "cef", "dsh", "opencode"]
        );
        assert_eq!(spec("cef").unwrap().baseline, "158.1.0");
        assert_eq!(CEF_REQUIRED_FILES.len(), 12);
        let removed = ["web", "view2"].concat();
        assert!(!is_known_dep(&removed));
    }

    #[test]
    fn auto_prefers_host_then_system_then_custom() {
        let host = found(SourceMode::Host, "24.22.1");
        let system = found(SourceMode::System, "24.22.1");
        let custom = found(SourceMode::Custom, "24.22.1");
        let result = resolve(SourceMode::Auto, host, system, custom, "24.22.1");
        assert_eq!(result.effective, Some(SourceMode::Host));
        assert_eq!(result.status, EnvStatusKind::Ready);

        let result = resolve(
            SourceMode::Auto,
            missing(SourceMode::Host),
            found(SourceMode::System, "24.22.1"),
            found(SourceMode::Custom, "24.22.1"),
            "24.22.1",
        );
        assert_eq!(result.effective, Some(SourceMode::System));
    }

    #[test]
    fn auto_uses_custom_only_after_the_first_two_miss() {
        let result = resolve(
            SourceMode::Auto,
            missing(SourceMode::Host),
            missing(SourceMode::System),
            found(SourceMode::Custom, "24.22.1"),
            "24.22.1",
        );
        assert_eq!(result.effective, Some(SourceMode::Custom));
        assert_eq!(result.status, EnvStatusKind::Ready);
    }

    #[test]
    fn explicit_modes_never_fall_back() {
        let result = resolve(
            SourceMode::System,
            found(SourceMode::Host, "24.22.1"),
            missing(SourceMode::System),
            found(SourceMode::Custom, "24.22.1"),
            "24.22.1",
        );
        assert_eq!(result.effective, None);
        assert_eq!(result.status, EnvStatusKind::Missing);

        let result = resolve(
            SourceMode::Host,
            missing(SourceMode::Host),
            found(SourceMode::System, "24.22.1"),
            found(SourceMode::Custom, "24.22.1"),
            "24.22.1",
        );
        assert_eq!(result.effective, None);
        assert_eq!(result.status, EnvStatusKind::Missing);

        let invalid_custom = Candidate::invalid(
            SourceMode::Custom,
            Some("C:/bad".into()),
            None,
            "not a file",
        );
        let result = resolve(
            SourceMode::Custom,
            missing(SourceMode::Host),
            found(SourceMode::System, "24.22.1"),
            invalid_custom,
            "24.22.1",
        );
        assert_eq!(result.effective, None);
        assert_eq!(result.status, EnvStatusKind::Invalid);
    }

    #[test]
    fn outdated_candidate_is_not_ready_and_auto_continues_search() {
        let old = Candidate::found(
            SourceMode::Host,
            Some("22.0.0".into()),
            "/host/node".into(),
            false,
        );
        let result = resolve(
            SourceMode::Host,
            old.clone(),
            missing(SourceMode::System),
            missing(SourceMode::Custom),
            "24.22.1",
        );
        assert_eq!(result.status, EnvStatusKind::Outdated);
        assert_eq!(result.effective, Some(SourceMode::Host));
        let result = resolve(
            SourceMode::Auto,
            old,
            found(SourceMode::System, "24.22.1"),
            missing(SourceMode::Custom),
            "24.22.1",
        );
        assert_eq!(result.status, EnvStatusKind::Ready);
        assert_eq!(result.effective, Some(SourceMode::System));
    }

    #[test]
    fn version_baseline_comparison_handles_v_prefix_and_non_semver_cef() {
        assert!(meets_baseline("v24.22.1", "24.22.1"));
        assert!(!meets_baseline("v24.21.9", "24.22.1"));
        assert!(meets_baseline("158.1.0", "158.1.0"));
        assert!(!meets_baseline("158.0.9", "158.1.0"));
        assert!(meets_baseline("anything", ""));
        assert!(!meets_baseline("", "24.22.1"));
        assert_eq!(
            compare_version("2.56.0.windows.1", "2.56.0"),
            std::cmp::Ordering::Equal
        );
    }
}
