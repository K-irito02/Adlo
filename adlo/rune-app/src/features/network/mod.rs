//! Network settings state and pure config mapping (R6a/R8).

pub mod view;

use adlo_protocol::{
    DownloadSourceConfig, DownloadSourceMode, DownloadSourceStatus, Language, ProxyConfig,
    ProxyMode, SourceProbeErrorKind, SourceTestResult,
};
use rune::TextEdit;

use crate::i18n::{format_t, t};

pub const NPMJS_URL: &str = "https://registry.npmjs.org";
pub const NPMMIRROR_URL: &str = "https://registry.npmmirror.com";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NetworkSourceChoice {
    #[default]
    Auto,
    NpmJs,
    Npmmirror,
    Custom,
}

impl NetworkSourceChoice {
    pub const ALL: [NetworkSourceChoice; 4] = [
        NetworkSourceChoice::Auto,
        NetworkSourceChoice::NpmJs,
        NetworkSourceChoice::Npmmirror,
        NetworkSourceChoice::Custom,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::NpmJs => "npmjs",
            Self::Npmmirror => "npmmirror",
            Self::Custom => "custom",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Auto => "network.source.auto",
            Self::NpmJs => "network.source.npmjs",
            Self::Npmmirror => "network.source.npmmirror",
            Self::Custom => "network.source.custom",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NetworkResetKind {
    #[default]
    All,
    Source,
    Proxy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkDraft {
    pub source_choice: NetworkSourceChoice,
    pub custom_url: String,
    pub proxy_mode: ProxyMode,
    pub http_proxy: String,
    pub https_proxy: String,
    pub no_proxy: String,
}

impl NetworkDraft {
    pub fn from_config(config: &DownloadSourceConfig) -> Self {
        let source_choice = match config.source_mode {
            DownloadSourceMode::Auto => NetworkSourceChoice::Auto,
            DownloadSourceMode::Manual => {
                if config.npm_registry == NPMJS_URL {
                    NetworkSourceChoice::NpmJs
                } else if config.npm_registry == NPMMIRROR_URL {
                    NetworkSourceChoice::Npmmirror
                } else {
                    NetworkSourceChoice::Custom
                }
            }
        };
        Self {
            source_choice,
            custom_url: if source_choice == NetworkSourceChoice::Custom {
                config.npm_registry.clone()
            } else {
                String::new()
            },
            proxy_mode: config.proxy.mode,
            http_proxy: config.proxy.http_proxy.clone().unwrap_or_default(),
            https_proxy: config.proxy.https_proxy.clone().unwrap_or_default(),
            no_proxy: config.proxy.no_proxy.clone().unwrap_or_default(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct NetworkPendingSave {
    pub previous: NetworkDraft,
    pub submitted: NetworkDraft,
}

pub struct NetworkUiState {
    pub loaded: bool,
    pub loading: bool,
    pub saving: bool,
    pub testing: bool,
    pub error: Option<String>,
    pub save_error: Option<String>,
    pub test_error: Option<String>,
    pub status: Option<DownloadSourceStatus>,
    pub load_generation: u64,
    pub source_choice: NetworkSourceChoice,
    pub custom_url: TextEdit,
    pub proxy_mode: ProxyMode,
    pub http_proxy: TextEdit,
    pub https_proxy: TextEdit,
    pub no_proxy: TextEdit,
    pub test_result: Option<SourceTestResult>,
    pub pending_save: Option<NetworkPendingSave>,
}

impl Default for NetworkUiState {
    fn default() -> Self {
        Self {
            loaded: false,
            loading: false,
            saving: false,
            testing: false,
            error: None,
            save_error: None,
            test_error: None,
            status: None,
            load_generation: 0,
            source_choice: NetworkSourceChoice::Auto,
            custom_url: TextEdit::new(""),
            proxy_mode: ProxyMode::Auto,
            http_proxy: TextEdit::new(""),
            https_proxy: TextEdit::new(""),
            no_proxy: TextEdit::new(""),
            test_result: None,
            pending_save: None,
        }
    }
}

impl NetworkUiState {
    pub fn draft(&self) -> NetworkDraft {
        NetworkDraft {
            source_choice: self.source_choice,
            custom_url: self.custom_url.text.clone(),
            proxy_mode: self.proxy_mode,
            http_proxy: self.http_proxy.text.clone(),
            https_proxy: self.https_proxy.text.clone(),
            no_proxy: self.no_proxy.text.clone(),
        }
    }

    pub fn apply_draft(&mut self, draft: &NetworkDraft) {
        self.source_choice = draft.source_choice;
        self.custom_url = TextEdit::new(&draft.custom_url);
        self.proxy_mode = draft.proxy_mode;
        self.http_proxy = TextEdit::new(&draft.http_proxy);
        self.https_proxy = TextEdit::new(&draft.https_proxy);
        self.no_proxy = TextEdit::new(&draft.no_proxy);
    }

    pub fn seed_from_status(&mut self) {
        if let Some(status) = &self.status {
            let draft = NetworkDraft::from_config(&status.config);
            self.apply_draft(&draft);
        }
    }

    pub fn is_dirty(&self) -> bool {
        let Some(status) = &self.status else {
            return false;
        };
        self.draft() != NetworkDraft::from_config(&status.config)
    }

    pub fn build_config(&self) -> Result<DownloadSourceConfig, &'static str> {
        let base = self
            .status
            .as_ref()
            .map(|status| status.config.clone())
            .unwrap_or_default();
        let mut config = base;
        match self.source_choice {
            NetworkSourceChoice::Auto => {
                config.source_mode = DownloadSourceMode::Auto;
                if config.npm_registry.trim().is_empty() {
                    config.npm_registry = NPMJS_URL.to_string();
                }
            }
            NetworkSourceChoice::NpmJs => {
                config.source_mode = DownloadSourceMode::Manual;
                config.npm_registry = NPMJS_URL.to_string();
            }
            NetworkSourceChoice::Npmmirror => {
                config.source_mode = DownloadSourceMode::Manual;
                config.npm_registry = NPMMIRROR_URL.to_string();
            }
            NetworkSourceChoice::Custom => {
                let url = self.custom_url.text.trim();
                validate_custom_url(url)?;
                config.source_mode = DownloadSourceMode::Manual;
                config.npm_registry = url.to_string();
            }
        }
        config.proxy = match self.proxy_mode {
            ProxyMode::Manual => ProxyConfig {
                mode: ProxyMode::Manual,
                http_proxy: non_empty(&self.http_proxy.text),
                https_proxy: non_empty(&self.https_proxy.text),
                no_proxy: non_empty(&self.no_proxy.text),
            },
            mode => ProxyConfig {
                mode,
                http_proxy: None,
                https_proxy: None,
                no_proxy: None,
            },
        };
        Ok(config)
    }

    pub fn reset_config(&self, reset: NetworkResetKind) -> DownloadSourceConfig {
        let mut config = self
            .status
            .as_ref()
            .map(|status| status.config.clone())
            .unwrap_or_default();
        if matches!(reset, NetworkResetKind::All | NetworkResetKind::Source) {
            config.source_mode = DownloadSourceMode::Auto;
            config.npm_registry = NPMJS_URL.to_string();
        }
        if matches!(reset, NetworkResetKind::All | NetworkResetKind::Proxy) {
            config.proxy = ProxyConfig::default();
        }
        config
    }

    pub fn reset_draft(&mut self, reset: NetworkResetKind) {
        if matches!(reset, NetworkResetKind::All | NetworkResetKind::Source) {
            self.source_choice = NetworkSourceChoice::Auto;
            self.custom_url = TextEdit::new("");
        }
        if matches!(reset, NetworkResetKind::All | NetworkResetKind::Proxy) {
            self.proxy_mode = ProxyMode::Auto;
            self.http_proxy = TextEdit::new("");
            self.https_proxy = TextEdit::new("");
            self.no_proxy = TextEdit::new("");
        }
    }

    pub fn test_url(&self) -> Result<String, &'static str> {
        match self.source_choice {
            NetworkSourceChoice::Auto => {
                let registry = self
                    .status
                    .as_ref()
                    .map(|status| status.config.npm_registry.trim().to_string())
                    .unwrap_or_default();
                if registry.is_empty() {
                    Ok(NPMJS_URL.to_string())
                } else {
                    Ok(registry)
                }
            }
            NetworkSourceChoice::NpmJs => Ok(NPMJS_URL.to_string()),
            NetworkSourceChoice::Npmmirror => Ok(NPMMIRROR_URL.to_string()),
            NetworkSourceChoice::Custom => {
                let url = self.custom_url.text.trim();
                validate_custom_url(url)?;
                Ok(url.to_string())
            }
        }
    }

    pub fn source_note(&self, language: Language) -> Option<String> {
        let status = self.status.as_ref()?;
        let registry = status.config.npm_registry.trim();
        let label = registry_label(language, registry);
        match status.config.source_mode {
            DownloadSourceMode::Auto => Some(format_t(
                language,
                "network.source.resolved",
                &[("value", &label)],
            )),
            DownloadSourceMode::Manual => Some(format_t(
                language,
                "network.source.manualInUse",
                &[("value", &label)],
            )),
        }
    }

    pub fn proxy_note(&self, language: Language) -> Option<String> {
        let status = self.status.as_ref()?;
        match status.config.proxy.mode {
            ProxyMode::None => Some(t(language, "network.proxy.noneNote").to_string()),
            ProxyMode::Manual => Some(t(language, "network.proxy.manualNote").to_string()),
            ProxyMode::Auto => {
                let health = &status.proxy_effective;
                if health.auto_fallback {
                    let endpoint = usable_proxy(health.endpoint.as_deref());
                    Some(match endpoint {
                        Some(proxy) => {
                            format_t(language, "network.proxy.autoFallback", &[("proxy", proxy)])
                        }
                        None => t(language, "network.proxy.autoInvalid").to_string(),
                    })
                } else if let Some(endpoint) = usable_proxy(health.endpoint.as_deref()) {
                    Some(format_t(
                        language,
                        "network.proxy.resolved",
                        &[("proxy", endpoint)],
                    ))
                } else {
                    Some(t(language, "network.proxy.autoDirect").to_string())
                }
            }
        }
    }
}

fn non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn validate_custom_url(raw: &str) -> Result<(), &'static str> {
    let value = raw.trim();
    if value.is_empty() {
        return Err("network.error.customRequired");
    }
    let rest = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"))
        .ok_or("network.error.customInvalid")?;
    let authority = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .trim();
    if authority.is_empty()
        || authority.starts_with(':')
        || authority.chars().any(char::is_whitespace)
    {
        return Err("network.error.customInvalid");
    }
    Ok(())
}

pub fn registry_label(language: Language, registry: &str) -> String {
    match registry.trim().trim_end_matches('/') {
        NPMJS_URL => t(language, "network.source.npmjs").to_string(),
        NPMMIRROR_URL => t(language, "network.source.npmmirror").to_string(),
        other => other.to_string(),
    }
}

fn usable_proxy(endpoint: Option<&str>) -> Option<&str> {
    endpoint.filter(|value| !value.is_empty() && *value != "<unparseable>")
}

pub fn describe_test_error(language: Language, result: &SourceTestResult) -> String {
    match result.error_kind {
        Some(SourceProbeErrorKind::ProxyUnreachable) => {
            let proxy = result.proxy.as_deref().unwrap_or("?");
            format_t(
                language,
                "network.test.errorProxyUnreachable",
                &[("proxy", proxy)],
            )
        }
        Some(SourceProbeErrorKind::Http) => {
            let status = result
                .http_status
                .map(|value| value.to_string())
                .unwrap_or_else(|| "?".to_string());
            format_t(language, "network.test.errorHttp", &[("status", &status)])
        }
        Some(SourceProbeErrorKind::Network) => match result.proxy.as_deref() {
            Some(proxy) => format_t(language, "network.test.errorViaProxy", &[("proxy", proxy)]),
            None => t(language, "network.test.errorNetwork").to_string(),
        },
        Some(SourceProbeErrorKind::Unknown) | None => result
            .error
            .clone()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| t(language, "network.test.errorUnknown").to_string()),
    }
}

pub fn describe_test_result(language: Language, result: &SourceTestResult) -> String {
    if result.reachable {
        let latency = result
            .latency_ms
            .map(|value| value.to_string())
            .unwrap_or_else(|| "-".to_string());
        format_t(language, "network.test.success", &[("latency", &latency)])
    } else {
        let error = describe_test_error(language, result);
        format_t(language, "network.test.failed", &[("error", &error)])
    }
}
