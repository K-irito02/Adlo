use crate::app::state::{AppState, BootstrapData, ToolId};
use crate::app::update::{Action, Effect, link_open_mode, update};
use crate::features::browser::BrowserOpenMode;
use adlo_protocol::{
    BrowserDefaultOpenLocation, EnvStatusResponse, HealthResponse, LinkOpenMethod, Preferences,
    UiState, WizardState,
};

fn bootstrap_for(preferences: Preferences) -> BootstrapData {
    BootstrapData {
        health: HealthResponse {
            ok: true,
            protocol_version: adlo_protocol::PROTOCOL_VERSION,
            version: "test".into(),
            port: 9,
            data_dir: "fixture".into(),
        },
        preferences,
        env: EnvStatusResponse {
            deps: Vec::new(),
            tasks: Vec::new(),
            wizard: WizardState::default(),
        },
        ui_state: UiState::default(),
    }
}

#[test]
fn r29_open_method_mapping_and_external_open_uses_default_location() {
    assert_eq!(
        link_open_mode(LinkOpenMethod::Middle),
        BrowserOpenMode::Center
    );
    assert_eq!(
        link_open_mode(LinkOpenMethod::Panel),
        BrowserOpenMode::NewTab
    );

    let mut center = AppState::new(Some("http://127.0.0.1:9".into()), None);
    center.pending_external_open = Some("https://example.com/from-os".into());
    let effects = update(
        &mut center,
        Action::BootstrapLoaded(bootstrap_for(Preferences::default())),
    );
    let (url, center_id) = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserCreateTab {
                request,
                center_tab_id,
            } => Some((request.url.clone(), center_tab_id.clone())),
            _ => None,
        })
        .expect("center external open creates a center browser tab");
    assert_eq!(url.as_deref(), Some("https://example.com/from-os"));
    assert!(
        center_id.is_some(),
        "default center location binds center tab"
    );
    assert!(center.pending_external_open.is_none());

    let mut panel = AppState::new(Some("http://127.0.0.1:9".into()), None);
    panel.pending_external_open = Some("https://example.com/in-panel".into());
    let preferences = Preferences {
        browser_default_open_location: BrowserDefaultOpenLocation::Panel,
        ..Preferences::default()
    };
    let effects = update(
        &mut panel,
        Action::BootstrapLoaded(bootstrap_for(preferences)),
    );
    let (url, center_id) = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::BrowserCreateTab {
                request,
                center_tab_id,
            } => Some((request.url.clone(), center_tab_id.clone())),
            _ => None,
        })
        .expect("panel external open creates a panel browser tab");
    assert_eq!(url.as_deref(), Some("https://example.com/in-panel"));
    assert!(center_id.is_none());
    assert_eq!(panel.shell.active_tool, ToolId::Browser);
    assert!(panel.pending_external_open.is_none());
}
