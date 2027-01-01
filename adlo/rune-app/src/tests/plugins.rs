use super::support::*;
use crate::app::state::{AppState, ToolId};
use crate::app::update::{Action, Effect, update};
use adlo_protocol::{PluginBuiltin, PluginStatus, PluginSummary};

fn plugin(
    id: &str,
    name: &str,
    status: PluginStatus,
    capabilities: &[&str],
    grants: &[&str],
) -> PluginSummary {
    PluginSummary {
        id: id.to_string(),
        name: name.to_string(),
        version: "1.0.0".to_string(),
        description: Some(format!("{name} description")),
        author: Some("Adlo".to_string()),
        status,
        capabilities: capabilities.iter().map(|value| value.to_string()).collect(),
        grants: grants.iter().map(|value| value.to_string()).collect(),
        consented: true,
        origins: Vec::new(),
        category: None,
        panel_entry: capabilities
            .contains(&"panel.ui")
            .then(|| "panel/index.html".to_string()),
        icon: None,
        source_path: format!("E:/sources/{id}"),
        installed_path: format!("E:/data/plugins/{id}"),
        builtin: false,
        tombstone: false,
        installed_at: "1".to_string(),
        error: None,
    }
}

fn loaded_state(plugins: Vec<PluginSummary>, builtins: Vec<PluginBuiltin>) -> AppState {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    state.shell.active_tool = ToolId::Plugins;
    state.plugins.loaded = true;
    state.plugins.plugins = plugins;
    state.plugins.builtins = builtins;
    state
}

fn tiny_png() -> Vec<u8> {
    let image = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        2,
        2,
        image::Rgba([220, 40, 40, 255]),
    ));
    let mut buffer = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut buffer, image::ImageFormat::Png)
        .unwrap();
    buffer.into_inner()
}

#[test]
fn r7a_plugins_panel_opens_via_select_tool_and_renders_grouped_list() {
    let mut state = AppState::new(Some("http://127.0.0.1:9".into()), None);
    let effects = update(&mut state, Action::SelectTool(ToolId::Plugins));
    assert_eq!(state.shell.active_tool, ToolId::Plugins);
    let generation = state.plugins.list_generation;
    assert!(
        effects.iter().any(
            |effect| matches!(effect, Effect::FetchPlugins { generation: g } if *g == generation)
        ),
        "opening the Plugins tool must fetch the plugin list: {effects:?}"
    );
    assert!(state.plugins.loading);

    let alpha = plugin(
        "dev.example.alpha",
        "Alpha",
        PluginStatus::Enabled,
        &["panel.ui", "plugin.storage"],
        &["panel.ui"],
    );
    let beta = plugin(
        "dev.example.beta",
        "Beta",
        PluginStatus::Stopped,
        &["panel.ui"],
        &[],
    );
    let effects = update(
        &mut state,
        Action::PluginListLoaded {
            plugins: vec![beta, alpha],
            builtins: Vec::new(),
            generation,
        },
    );
    assert!(effects.is_empty());
    assert!(state.plugins.loaded && !state.plugins.loading);
    let grouped = state.plugins.grouped_plugins();
    assert_eq!(grouped.len(), 1);
    assert_eq!(grouped[0].0, "default");
    let ids: Vec<&str> = grouped[0].1.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(ids, ["dev.example.alpha", "dev.example.beta"]);

    let mut rt = runtime(state, 1280.0, 800.0);
    for key in [
        "plugins-panel",
        "plugins-toolbar",
        "plugins-nav-toggle",
        "plugin-import",
        "plugin-refresh",
        "plugins-navigator",
        "plugins-navigator-header",
        "plugins-list",
        "plugins-group-default",
        "plugins-group-default-header",
        "plugin-row-dev.example.alpha",
        "plugin-row-dev.example.beta",
        "plugins-main",
    ] {
        assert!(rt.find(key).is_some(), "missing plugins key: {key}");
    }

    click(&mut rt, "plugin-row-dev.example.alpha");
    assert_eq!(
        rt.state.plugins.selected.as_deref(),
        Some("dev.example.alpha")
    );
    for key in [
        "plugin-detail",
        "plugin-detail-name",
        "plugin-detail-id",
        "plugin-detail-version",
        "plugin-detail-author",
        "plugin-detail-source",
        "plugin-detail-installed",
        "plugin-detail-description",
        "plugin-detail-status",
        "plugin-lifecycle",
        "plugin-status-enabled",
        "plugin-status-stopped",
        "plugin-status-disabled",
        "plugin-capabilities",
        "plugin-grant-panel.ui",
        "plugin-grant-plugin.storage",
        "plugin-sandbox-ready",
        "plugin-sandbox-entry",
        "plugin-panel-open",
        "plugin-storage-clear",
        "plugin-uninstall",
    ] {
        assert!(rt.find(key).is_some(), "missing plugin detail key: {key}");
    }
    let tree = rt.accessibility_tree();
    let grant = a11y_node(&tree, "plugin-grant-panel.ui");
    assert_eq!(grant.toggled(), Some(rune::a11y::Toggled::True));
    let storage = a11y_node(&tree, "plugin-grant-plugin.storage");
    assert_eq!(storage.toggled(), Some(rune::a11y::Toggled::False));

    click(&mut rt, "plugins-nav-toggle");
    assert!(rt.state.plugins.navigator_collapsed);
    assert!(rt.find("plugins-navigator").is_none());
    assert!(rt.find("plugins-toolbar").is_some());
    click(&mut rt, "plugins-nav-toggle");
    assert!(rt.find("plugins-navigator").is_some());
}

#[test]
fn r7a_plugins_actions_dispatch_real_effects_and_guards() {
    let id = "dev.example.demo";
    let base_plugin = plugin(
        id,
        "Demo",
        PluginStatus::Disabled,
        &["panel.ui", "plugin.storage"],
        &[],
    );
    let mut state = loaded_state(vec![base_plugin.clone()], Vec::new());
    state.plugins.selected = Some(id.to_string());

    // Lifecycle: pending blocks duplicate submissions; server response clears it.
    let effects = update(
        &mut state,
        Action::PluginSetStatus {
            id: id.to_string(),
            status: PluginStatus::Enabled,
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::PluginSetStatus { id: got, status: PluginStatus::Enabled }] if got == id
    ));
    assert!(state.plugins.pending("status"));
    assert!(
        update(
            &mut state,
            Action::PluginSetStatus {
                id: id.to_string(),
                status: PluginStatus::Stopped,
            }
        )
        .is_empty(),
        "a pending lifecycle request must not dispatch twice"
    );
    let mut enabled = base_plugin.clone();
    enabled.status = PluginStatus::Enabled;
    update(&mut state, Action::PluginStatusChanged(enabled.clone()));
    assert_eq!(
        state.plugins.plugin(id).unwrap().status,
        PluginStatus::Enabled
    );
    assert!(!state.plugins.pending("status"));
    assert!(
        state
            .toasts
            .iter()
            .any(|toast| toast.kind == crate::app::state::ToastKind::Success)
    );

    // Grants: immediate server save, response updates the summary.
    let effects = update(
        &mut state,
        Action::PluginSetGrants {
            id: id.to_string(),
            grants: vec!["panel.ui".to_string(), "plugin.storage".to_string()],
        },
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::PluginSetGrants { id: got, grants }] if got == id && grants.len() == 2
    ));
    assert!(state.plugins.pending("grants"));
    let mut granted = enabled.clone();
    granted.grants = vec!["panel.ui".to_string(), "plugin.storage".to_string()];
    update(&mut state, Action::PluginGrantsChanged(granted));
    assert_eq!(
        state.plugins.plugin(id).unwrap().grants,
        ["panel.ui", "plugin.storage"]
    );
    assert!(!state.plugins.pending("grants"));

    // Clear-data confirmation flow.
    assert!(update(&mut state, Action::PluginClearDataRequested(id.to_string())).is_empty());
    assert_eq!(state.plugins.confirm_clear.as_deref(), Some(id));
    assert!(update(&mut state, Action::PluginClearDataCancelled).is_empty());
    assert!(state.plugins.confirm_clear.is_none());
    update(&mut state, Action::PluginClearDataRequested(id.to_string()));
    let effects = update(&mut state, Action::PluginClearDataConfirmed);
    assert!(matches!(
        effects.as_slice(),
        [Effect::PluginStorageClear { id: got }] if got == id
    ));
    assert!(state.plugins.confirm_clear.is_none());
    assert!(state.plugins.pending("storage-clear"));
    update(
        &mut state,
        Action::PluginStorageCleared {
            id: id.to_string(),
            removed: 2,
        },
    );
    assert!(!state.plugins.pending("storage-clear"));
    assert!(
        state.plugins.plugin(id).is_some(),
        "clearing data keeps the plugin"
    );

    // Uninstall confirmation flow removes the plugin after server success.
    update(&mut state, Action::PluginUninstallRequested(id.to_string()));
    assert_eq!(state.plugins.confirm_uninstall.as_deref(), Some(id));
    update(&mut state, Action::PluginUninstallCancelled);
    assert!(state.plugins.confirm_uninstall.is_none());
    update(&mut state, Action::PluginUninstallRequested(id.to_string()));
    let effects = update(&mut state, Action::PluginUninstallConfirmed);
    assert!(matches!(
        effects.as_slice(),
        [Effect::PluginUninstall { id: got }] if got == id
    ));
    assert!(state.plugins.pending("uninstall"));
    update(&mut state, Action::PluginUninstalled(id.to_string()));
    assert!(state.plugins.plugins.is_empty());
    assert!(state.plugins.selected.is_none());
    assert!(!state.plugins.pending("uninstall"));

    // Server action failures land in the panel error and a toast.
    update(
        &mut state,
        Action::PluginActionFailed {
            id: Some(id.to_string()),
            operation: "status".to_string(),
            message: "status failed".to_string(),
        },
    );
    assert_eq!(state.plugins.action_error.as_deref(), Some("status failed"));
    assert!(
        state
            .toasts
            .iter()
            .any(|toast| toast.kind == crate::app::state::ToastKind::Error
                && toast.text == "status failed")
    );

    // Import dispatches a real effect and requeues/rejects double clicks.
    let source = "E:/plugins/sample".to_string();
    let effects = update(&mut state, Action::PluginImport(source.clone()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::PluginImport { source_path }] if *source_path == source
    ));
    assert!(state.plugins.import_pending);
    assert!(update(&mut state, Action::PluginImport(source.clone())).is_empty());
    let imported = plugin(
        "dev.example.sample",
        "Sample",
        PluginStatus::Disabled,
        &["panel.ui"],
        &[],
    );
    update(&mut state, Action::PluginImported(imported.clone()));
    assert!(!state.plugins.import_pending);
    assert_eq!(
        state.plugins.selected.as_deref(),
        Some(imported.id.as_str())
    );
    assert!(state.plugins.plugin(&imported.id).is_some());

    // Import failure clears pending and records the error.
    update(&mut state, Action::PluginImport(source.clone()));
    update(
        &mut state,
        Action::PluginImportFailed("manifest broken".into()),
    );
    assert!(!state.plugins.import_pending);
    assert_eq!(
        state.plugins.action_error.as_deref(),
        Some("manifest broken")
    );

    // Refresh generations: stale responses are ignored.
    let effects = update(&mut state, Action::PluginRefresh);
    let new_generation = state.plugins.list_generation;
    assert!(matches!(
        effects.as_slice(),
        [Effect::FetchPlugins { generation }] if *generation == new_generation
    ));
    assert!(state.plugins.loading);
    update(
        &mut state,
        Action::PluginListLoaded {
            plugins: vec![],
            builtins: vec![],
            generation: new_generation.wrapping_sub(1),
        },
    );
    assert!(
        !state.plugins.plugins.is_empty(),
        "stale list response must be ignored"
    );
    update(
        &mut state,
        Action::PluginListFailed {
            message: "unavailable: plugin registry unavailable".into(),
            generation: new_generation,
        },
    );
    assert_eq!(
        state.plugins.unavailable.as_deref(),
        Some("unavailable: plugin registry unavailable")
    );
    assert!(state.plugins.error.is_none());

    // Offline state rejects actions without launching effects.
    let mut offline = AppState::new(None, None);
    assert!(
        update(
            &mut offline,
            Action::PluginSetGrants {
                id: id.to_string(),
                grants: vec![],
            }
        )
        .is_empty()
    );
    assert!(offline.plugins.action_error.is_some());
    assert!(update(&mut offline, Action::PluginImport("E:/x".into())).is_empty());
    assert!(offline.plugins.action_error.is_some());
}

#[test]
fn r7a_plugins_ui_actions_confirm_uninstall_and_restore() {
    let id = "dev.example.demo";
    let mut demo = plugin(
        id,
        "Demo",
        PluginStatus::Disabled,
        &["panel.ui", "plugin.storage"],
        &[],
    );
    demo.description = Some("Demo detail".into());
    let mut state = loaded_state(vec![demo], Vec::new());
    state.plugins.selected = Some(id.to_string());
    let mut rt = runtime(state, 1280.0, 1400.0);

    click(&mut rt, "plugin-status-enabled");
    assert!(rt.state.plugins.pending("status"));

    // Server response completes lifecycle and clears pending.
    let mut enabled = rt.state.plugins.plugin(id).unwrap().clone();
    enabled.status = PluginStatus::Enabled;
    rt.update(|state, _| {
        update(state, Action::PluginStatusChanged(enabled));
    });
    rt.frame(0.0);
    assert!(!rt.state.plugins.pending("status"));

    click(&mut rt, "plugin-grant-plugin.storage");
    assert!(rt.state.plugins.pending("grants"));
    assert!(
        rt.state.plugins.plugin(id).unwrap().grants.is_empty(),
        "grants wait for the authoritative server response"
    );
    let mut granted = rt.state.plugins.plugin(id).unwrap().clone();
    granted.grants = vec!["plugin.storage".to_string()];
    rt.update(|state, _| {
        update(state, Action::PluginGrantsChanged(granted));
    });
    rt.frame(0.0);
    let tree = rt.accessibility_tree();
    assert_eq!(
        a11y_node(&tree, "plugin-grant-plugin.storage").toggled(),
        Some(rune::a11y::Toggled::True)
    );

    // Clear data confirmation is inline and waits for explicit confirm.
    click(&mut rt, "plugin-storage-clear");
    assert!(rt.find("plugin-storage-clear-confirm").is_some());
    click(&mut rt, "plugin-storage-clear-cancel");
    assert!(rt.state.plugins.confirm_clear.is_none());
    assert!(rt.find("plugin-storage-clear-confirm").is_none());
    click(&mut rt, "plugin-storage-clear");
    click(&mut rt, "plugin-storage-clear-confirm-button");
    assert!(rt.state.plugins.pending("storage-clear"));
    rt.update(|state, _| {
        update(
            state,
            Action::PluginStorageCleared {
                id: id.to_string(),
                removed: 4,
            },
        );
    });
    rt.frame(0.0);
    assert!(!rt.state.plugins.pending("storage-clear"));

    // Uninstall confirmation cancels cleanly and only dispatches on confirm.
    click(&mut rt, "plugin-uninstall");
    assert!(rt.find("plugin-uninstall-confirm").is_some());
    click(&mut rt, "plugin-uninstall-cancel");
    assert!(rt.state.plugins.confirm_uninstall.is_none());
    assert!(rt.find("plugin-uninstall-confirm").is_none());
    click(&mut rt, "plugin-uninstall");
    click(&mut rt, "plugin-uninstall-confirm-button");
    assert!(rt.state.plugins.pending("uninstall"));
    rt.update(|state, _| {
        update(state, Action::PluginUninstalled(id.to_string()));
    });
    rt.frame(0.0);
    assert!(rt.state.plugins.plugins.is_empty());
    assert!(rt.find("plugins-empty").is_some());

    // Built-in tombstones remain selectable and expose restore; no fake runtime.
    let mut tomb = AppState::new(Some("http://127.0.0.1:9".into()), None);
    tomb.shell.active_tool = ToolId::Plugins;
    tomb.plugins.loaded = true;
    tomb.plugins.builtins = vec![PluginBuiltin {
        id: "adlo.builtin.translate".to_string(),
        name: "翻译".to_string(),
        version: "0.1.0".to_string(),
        installed: false,
        dismissed: true,
    }];
    let mut rt = runtime(tomb, 1280.0, 800.0);
    assert!(rt.find("plugin-tombstone-adlo.builtin.translate").is_some());
    assert!(rt.find("plugins-empty").is_none());
    click(&mut rt, "plugin-tombstone-adlo.builtin.translate");
    assert_eq!(
        rt.state.plugins.selected.as_deref(),
        Some("adlo.builtin.translate")
    );
    assert!(rt.find("plugin-detail").is_some());
    assert!(rt.find("plugin-restore").is_some());
    assert!(rt.find("plugin-detail-description").is_some());

    let restored = plugin(
        "adlo.builtin.translate",
        "翻译",
        PluginStatus::Enabled,
        &["panel.ui"],
        &["panel.ui"],
    );
    let effects = update(
        &mut rt.state,
        Action::PluginRestore("adlo.builtin.translate".into()),
    );
    assert!(matches!(
        effects.as_slice(),
        [Effect::PluginRestore { id }] if id == "adlo.builtin.translate"
    ));
    let mut restored = restored;
    restored.builtin = true;
    update(&mut rt.state, Action::PluginRestored(restored));
    assert_eq!(
        rt.state.plugins.selected.as_deref(),
        Some("adlo.builtin.translate")
    );
    assert!(rt.state.plugins.builtins[0].installed);
    assert!(!rt.state.plugins.builtins[0].dismissed);
}

#[test]
fn r7a_plugins_empty_offline_loading_error_and_unavailable_states() {
    // Offline (no server configured) shows a truthful unavailable state.
    let mut offline = AppState::new(None, None);
    let effects = update(&mut offline, Action::SelectTool(ToolId::Plugins));
    assert!(effects.is_empty(), "offline must not spawn fetch effects");
    assert!(offline.plugins.unavailable.is_some());
    let rt = runtime(offline, 1280.0, 800.0);
    assert!(rt.find("plugins-unavailable").is_some());
    assert!(rt.find("plugins-retry").is_none());
    assert!(rt.find("plugins-empty").is_none());
    assert!(rt.find("plugins-panel").is_some());
    assert!(rt.find("plugin-import").is_some());

    // Loading state.
    let loading = AppState::new(Some("http://127.0.0.1:9".into()), None);
    let mut rt = runtime(loading, 1280.0, 800.0);
    click(&mut rt, "tool-tab-plugins");
    assert!(rt.state.plugins.loading);
    assert!(rt.find("plugins-loading").is_some());

    // Loaded empty list.
    let empty = loaded_state(Vec::new(), Vec::new());
    let rt = runtime(empty, 1280.0, 800.0);
    assert!(rt.find("plugins-empty").is_some());
    assert!(rt.find("plugin-row-dev.example.demo").is_none());

    // List error plus retry.
    let mut errored = loaded_state(Vec::new(), Vec::new());
    errored.plugins.error = Some("storage: database locked".into());
    let mut rt = runtime(errored, 1280.0, 800.0);
    assert!(rt.find("plugins-error").is_some());
    assert!(rt.find("plugins-retry").is_some());
    let before = rt.state.plugins.list_generation;
    click(&mut rt, "plugins-retry");
    assert_eq!(rt.state.plugins.list_generation, before + 1);
    assert!(rt.state.plugins.loading);
    assert!(rt.state.plugins.error.is_none());

    // Server-marked unavailable state keeps a retry entry when online.
    let mut unavailable = loaded_state(Vec::new(), Vec::new());
    unavailable.plugins.unavailable = Some("unavailable: plugin registry unavailable".into());
    let rt = runtime(unavailable, 1280.0, 800.0);
    assert!(rt.find("plugins-unavailable").is_some());
    assert!(rt.find("plugins-retry").is_some());
}

#[test]
fn r7a_plugins_icon_asset_loads_and_falls_back_truthfully() {
    let mut demo = plugin(
        "dev.example.icon",
        "Icon Plugin",
        PluginStatus::Enabled,
        &["panel.ui"],
        &["panel.ui"],
    );
    demo.icon = Some("assets/icon.png".into());
    let mut state = loaded_state(vec![demo.clone()], Vec::new());

    let effects = update(&mut state, Action::PluginSelect(demo.id.clone()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::FetchPluginIcon { id, path }] if id == &demo.id && path == "assets/icon.png"
    ));
    assert!(state.plugins.icon_requested.contains(&demo.id));
    assert!(
        update(&mut state, Action::PluginSelect(demo.id.clone())).is_empty(),
        "the same icon asset is only fetched once"
    );

    let bytes = tiny_png();
    update(
        &mut state,
        Action::PluginIconLoaded {
            id: demo.id.clone(),
            bytes: bytes.clone(),
        },
    );
    assert!(state.plugins.icons.contains_key(&demo.id));
    assert!(!state.plugins.icon_requested.contains(&demo.id));
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("plugin-icon").is_some());
    assert!(rt.find("plugin-icon-fallback").is_none());

    // Fetch failure falls back to the generic plug icon without a retry loop.
    let mut failed = plugin(
        "dev.example.broken",
        "Broken Icon",
        PluginStatus::Disabled,
        &["panel.ui"],
        &[],
    );
    failed.icon = Some("assets/missing.png".into());
    let mut state = loaded_state(vec![failed.clone()], Vec::new());
    let effects = update(&mut state, Action::PluginSelect(failed.id.clone()));
    assert!(matches!(
        effects.as_slice(),
        [Effect::FetchPluginIcon { id, .. }] if id == &failed.id
    ));
    update(
        &mut state,
        Action::PluginIconFailed {
            id: failed.id.clone(),
        },
    );
    assert!(state.plugins.icon_failed.contains(&failed.id));
    assert!(update(&mut state, Action::PluginSelect(failed.id.clone())).is_empty());
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("plugin-icon-fallback").is_some());
    assert!(rt.find("plugin-icon").is_none());

    // Undecodable asset bytes also keep the generic fallback.
    let mut state = loaded_state(vec![demo.clone()], Vec::new());
    update(&mut state, Action::PluginSelect(demo.id.clone()));
    update(
        &mut state,
        Action::PluginIconLoaded {
            id: demo.id.clone(),
            bytes: b"not a png".to_vec(),
        },
    );
    assert!(state.plugins.icon_failed.contains(&demo.id));
    let rt = runtime(state, 1280.0, 800.0);
    assert!(rt.find("plugin-icon-fallback").is_some());
}

#[test]
fn r7c_plugin_panel_open_creates_real_center_browser_tab_when_eligible() {
    let demo = plugin(
        "dev.example.demo",
        "Demo",
        PluginStatus::Enabled,
        &["panel.ui", "browser.contentScript"],
        &["panel.ui", "browser.contentScript"],
    );
    let mut state = loaded_state(vec![demo.clone()], Vec::new());
    let effects = update(&mut state, Action::PluginOpenPanel(demo.id.clone()));
    assert!(
        state
            .shell
            .center_tabs
            .iter()
            .any(|tab| tab.kind == crate::app::state::CenterTabKind::Browser),
        "open panel creates a real center browser tab"
    );
    assert!(matches!(
        effects.iter().find(|effect| matches!(effect, Effect::BrowserCreateTab { .. })),
        Some(Effect::BrowserCreateTab { request, .. })
            if request.url.as_deref().is_some_and(|url| url.contains("/api/v1/plugin/panel-host?id=dev.example.demo"))
    ));

    let ungranted = plugin(
        "dev.example.ungranted",
        "Ungranted",
        PluginStatus::Enabled,
        &["panel.ui"],
        &[],
    );
    let mut denied = loaded_state(vec![ungranted.clone()], Vec::new());
    let effects = update(&mut denied, Action::PluginOpenPanel(ungranted.id.clone()));
    assert!(effects.is_empty(), "missing panel.ui grant blocks opening");
    assert!(
        !denied
            .shell
            .center_tabs
            .iter()
            .any(|tab| tab.kind == crate::app::state::CenterTabKind::Browser)
    );
}
