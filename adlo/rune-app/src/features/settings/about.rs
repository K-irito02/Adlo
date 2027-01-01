//! About page facts: links, license text and the curated third-party list for
//! the dependencies shipped by the new Rust/Rune application.

pub const ABOUT_REPOSITORY_URL: &str = "https://github.com/K-irito02/Adlo";
pub const ABOUT_GITEE_URL: &str = "https://gitee.com/K_irito/Adlo";
pub const ABOUT_ISSUES_URL: &str = "https://github.com/K-irito02/Adlo/issues";
pub const ABOUT_GITEE_ISSUES_URL: &str = "https://gitee.com/K_irito/Adlo/issues";

/// MIT license text, kept verbatim (legal text is not translated).
pub const MIT_LICENSE_TEXT: &str = r#"MIT License

Copyright (c) 2026 K-irito02

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
"#;

/// One third-party notice entry (curated concise summary of direct runtime
/// dependencies in `adlo/Cargo.lock`; licenses follow upstream declarations).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoticeEntry {
    pub name: &'static str,
    pub version: &'static str,
    pub license: &'static str,
    pub note: &'static str,
}

/// Curated third-party notices checked in with the new architecture.
pub const THIRD_PARTY_NOTICES: &[NoticeEntry] = &[
    NoticeEntry {
        name: "Rune",
        version: "git 2327e704",
        license: "Apache-2.0 / MIT",
        note: "Native Rust UI runtime and widget library powering the Adlo shell.",
    },
    NoticeEntry {
        name: "rune-kit",
        version: "git 2327e704",
        license: "Apache-2.0 / MIT",
        note: "Rune component kit used for menus and tables.",
    },
    NoticeEntry {
        name: "tokio",
        version: "1.55",
        license: "MIT",
        note: "Asynchronous runtime used by adlo-server.",
    },
    NoticeEntry {
        name: "axum",
        version: "0.7",
        license: "MIT",
        note: "HTTP and WebSocket server routing for the local adlo-server.",
    },
    NoticeEntry {
        name: "reqwest",
        version: "0.13",
        license: "Apache-2.0 / MIT",
        note: "HTTP client for the Rune frontend and environment tooling.",
    },
    NoticeEntry {
        name: "tokio-tungstenite",
        version: "0.24",
        license: "MIT",
        note: "WebSocket transport for server event envelopes.",
    },
    NoticeEntry {
        name: "serde / serde_json",
        version: "1",
        license: "Apache-2.0 / MIT",
        note: "Serialization for protocol DTOs and persisted configuration files.",
    },
    NoticeEntry {
        name: "thiserror",
        version: "2",
        license: "Apache-2.0 / MIT",
        note: "Typed error definitions in the domain layer.",
    },
    NoticeEntry {
        name: "image",
        version: "0.25",
        license: "Apache-2.0 / MIT",
        note: "Clipboard and media image decoding.",
    },
    NoticeEntry {
        name: "regex",
        version: "1",
        license: "Apache-2.0 / MIT",
        note: "Search and pattern matching in files and clipboard history.",
    },
    NoticeEntry {
        name: "semver",
        version: "1",
        license: "Apache-2.0 / MIT",
        note: "Version comparison for update decisions and tool requirements.",
    },
    NoticeEntry {
        name: "dirs",
        version: "5",
        license: "Apache-2.0 / MIT",
        note: "Platform data and home directory resolution.",
    },
    NoticeEntry {
        name: "url",
        version: "2",
        license: "Apache-2.0 / MIT",
        note: "URL parsing for external link opening and browser safety checks.",
    },
    NoticeEntry {
        name: "uuid",
        version: "1",
        license: "Apache-2.0 / MIT",
        note: "Stable identifiers for persisted entities.",
    },
    NoticeEntry {
        name: "sha2 / hex",
        version: "0.10 / 0.4",
        license: "Apache-2.0 / MIT",
        note: "Content digests for clipboard history and downloads.",
    },
    NoticeEntry {
        name: "flate2 / tar / zip",
        version: "1 / 0.4 / 2",
        license: "Apache-2.0 / MIT",
        note: "Archive extraction for environment dependency provisioning.",
    },
    NoticeEntry {
        name: "sysinfo",
        version: "0.39",
        license: "MIT",
        note: "CPU, memory, disk and network readings for the leftbar monitor.",
    },
    NoticeEntry {
        name: "notify",
        version: "7",
        license: "CC0-1.0",
        note: "Workspace filesystem change notifications.",
    },
    NoticeEntry {
        name: "rust-pty",
        version: "0.6",
        license: "MIT",
        note: "Pseudo-terminal sessions for the integrated terminal.",
    },
    NoticeEntry {
        name: "rusqlite / r2d2_sqlite",
        version: "0.39 / 0.34",
        license: "MIT",
        note: "Plugin storage and embedded SQLite access.",
    },
    NoticeEntry {
        name: "clipboard-win",
        version: "5.4",
        license: "Apache-2.0 / MIT",
        note: "Windows clipboard history integration.",
    },
    NoticeEntry {
        name: "blink / Bklit UI, Devicons, Lucide",
        version: "ported assets",
        license: "MIT / ISC",
        note: "Bundled icon and chart assets; third-party marks belong to their owners.",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn license_text_matches_legacy_mit_document() {
        assert!(MIT_LICENSE_TEXT.starts_with("MIT License\n\nCopyright (c) 2026 K-irito02"));
        assert!(MIT_LICENSE_TEXT.contains("THE SOFTWARE IS PROVIDED \"AS IS\""));
        assert!(MIT_LICENSE_TEXT.ends_with("SOFTWARE.\n"));
    }

    #[test]
    fn curated_notices_are_non_empty_and_cover_core_runtime() {
        assert!(THIRD_PARTY_NOTICES.len() >= 15);
        assert!(THIRD_PARTY_NOTICES.iter().any(|entry| entry.name == "Rune"));
        assert!(
            THIRD_PARTY_NOTICES
                .iter()
                .any(|entry| entry.name == "serde / serde_json")
        );
        assert!(
            THIRD_PARTY_NOTICES
                .iter()
                .all(|entry| !entry.name.is_empty() && !entry.license.is_empty())
        );
    }
}
