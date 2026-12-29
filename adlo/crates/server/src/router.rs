use crate::ServerState;
use crate::handlers::{self, health};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{get, post};

async fn cors_layer(request: axum::http::Request<Body>, next: Next) -> Response<Body> {
    let is_preflight = request.method() == Method::OPTIONS;
    let mut response = if is_preflight {
        let mut resp = Response::new(Body::empty());
        *resp.status_mut() = StatusCode::OK;
        resp
    } else {
        next.run(request).await
    };
    let headers = response.headers_mut();
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, header::HeaderValue::from_static("*"));
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        header::HeaderValue::from_static("GET, POST, PATCH, DELETE, OPTIONS"),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        header::HeaderValue::from_static(
            "content-type, last-event-id, x-ci-access-token, authorization",
        ),
    );
    // 媒体端点用 `x-adl-mtime-ms` 做外部变更比对；跨源（浏览器模式）读取必须显式暴露。
    headers.insert(
        header::ACCESS_CONTROL_EXPOSE_HEADERS,
        header::HeaderValue::from_static("x-adl-mtime-ms, content-range, accept-ranges"),
    );
    response
}

pub fn app_router(_state: ServerState) -> Router<ServerState> {
    Router::new()
        .route("/health", get(health::health))
        // Plugin domain（APS 内核；桌面与浏览器模式共用同一登记表）
        .route("/plugin/list", get(handlers::plugin::list))
        .route("/plugin/import", post(handlers::plugin::import))
        .route("/plugin-asset", get(handlers::plugin::asset))
        .route("/plugin/local-spec", get(handlers::plugin::local_spec))
        .route("/plugin/status", post(handlers::plugin::set_status))
        .route("/plugin/grants", post(handlers::plugin::set_grants))
        .route("/plugin/uninstall", post(handlers::plugin::uninstall))
        .route("/plugin/storage/get", post(handlers::plugin::storage_get))
        .route("/plugin/storage/set", post(handlers::plugin::storage_set))
        .route("/plugin/storage/delete", post(handlers::plugin::storage_delete))
        .route("/plugin/storage/clear", post(handlers::plugin::storage_clear))
        .route("/plugin/content-scripts", post(handlers::plugin::content_scripts))
        .route("/plugin/builtin", get(handlers::plugin::list_builtin))
        .route("/plugin/restore", post(handlers::plugin::restore))
        // Translation domain（端侧离线翻译；桌面与浏览器模式共用端点）
        .route("/translate/status", get(handlers::translate::status))
        .route("/translate/install", post(handlers::translate::install))
        .route("/translate/run", post(handlers::translate::run))
        .route("/translate/uninstall", post(handlers::translate::uninstall))
        .route("/translate/source", post(handlers::translate::set_source))
        .route("/translate/purge", post(handlers::translate::purge))
        // App / preferences domain (browser-mode mirror of the shell app commands)
        .route("/app/info", get(handlers::app::get_info))
        .route("/app/preferences", post(handlers::app::update_preferences))
        .route("/app/log-settings", post(handlers::app::apply_log_settings))
        .route("/app/host-env", post(handlers::app::sync_host_env))
        // Workspace domain
        .route("/workspace/open", post(handlers::workspace::open))
        .route("/workspace/add", post(handlers::workspace::add))
        .route("/workspace/current", get(handlers::workspace::get_current))
        .route("/workspace/clear-current", post(handlers::workspace::clear_current))
        .route("/workspace/file", post(handlers::workspace::create_file))
        .route("/workspace/update-file", post(handlers::workspace::update_file))
        .route("/workspace/folder", post(handlers::workspace::create_folder))
        .route("/workspace/read", post(handlers::workspace::read_file))
        // 媒体流式端点（事项 7）：Range 读取，`<img>/<audio>/<video>` 直接用，不再 base64。
        .route("/workspace/media", get(handlers::workspace::stream_media))
        .route("/workspace/change-preview", post(handlers::workspace::get_change_preview))
        .route("/workspace/tree", post(handlers::workspace::list_tree))
        .route("/workspace/tree-children", post(handlers::workspace::list_tree_children))
        .route("/workspace/search", post(handlers::workspace::search))
        .route("/workspace/search-file-names", post(handlers::workspace::search_file_names))
        .route("/workspace/search-in-files", post(handlers::workspace::search_in_files))
        .route("/workspace/outline", post(handlers::workspace::outline))
        .route("/workspace/editor-dirty-paths", post(handlers::workspace::set_editor_dirty_paths))
        .route("/workspace/emit-file-changed", post(handlers::workspace::emit_file_changed))
        .route("/workspace/rename", post(handlers::workspace::rename_file))
        .route("/workspace/delete", post(handlers::workspace::delete_file))
        .route("/workspace/duplicate", post(handlers::workspace::duplicate_file))
        .route("/workspace/absolute-path", post(handlers::workspace::get_absolute_path))
        .route("/workspace/move", post(handlers::workspace::move_file))
        .route("/workspace/move-across", post(handlers::workspace::move_file_across))
        .route("/workspace/copy-across", post(handlers::workspace::copy_file_across))
        // Snapshot domain
        .route("/snapshot/create", post(handlers::snapshot::create))
        .route("/snapshot/list", post(handlers::snapshot::list))
        .route("/snapshot/revert", post(handlers::snapshot::revert))
        .route("/snapshot/prune", post(handlers::snapshot::prune))
        // Patch domain
        .route("/patch/:patch_set_id", get(handlers::patch::get_patch_set))
        .route("/patch/hunk-decision", post(handlers::patch::set_hunk_decision))
        .route("/patch/apply", post(handlers::patch::apply_patch_set))
        .route("/patch/rollback", post(handlers::patch::rollback_patch_set))
        // Durable-session domain
        .route("/durable/register", post(handlers::durable::register))
        .route("/durable/heartbeat", post(handlers::durable::heartbeat))
        .route("/durable/crashed", post(handlers::durable::crashed))
        .route("/durable/recover", post(handlers::durable::recover))
        // Reference domain
        .route("/reference/list", post(handlers::reference::list))
        .route("/reference/add", post(handlers::reference::add))
        .route("/reference/remove", post(handlers::reference::remove))
        // Retrieval domain
        .route("/retrieval/status", get(handlers::retrieval::get_status))
        .route("/retrieval/rebuild", post(handlers::retrieval::rebuild_index))
        // Clipboard domain
        .route("/clipboard/list", get(handlers::clipboard::list))
        .route("/clipboard/remove", post(handlers::clipboard::remove))
        .route("/clipboard/clear", post(handlers::clipboard::clear))
        .route("/clipboard/write", post(handlers::clipboard::write))
        .route("/clipboard/update", post(handlers::clipboard::update))
        .route("/clipboard/thumb/:filename", get(handlers::clipboard::thumb))
        .route("/clipboard/image/:filename", get(handlers::clipboard::image))
        .route("/clipboard/html/:filename", get(handlers::clipboard::html))
        .route("/clipboard/rtf/:filename", get(handlers::clipboard::rtf))
        .route("/clipboard/export", get(handlers::clipboard::export))
        // System-monitor domain
        .route("/sysmon/snapshot", get(handlers::system_monitor::snapshot))
        // Dsh-harness domain
        .route("/dsh/open", post(handlers::dsh::open))
        .route("/dsh/restart", post(handlers::dsh::restart))
        .route("/dsh/get-version-status", post(handlers::dsh::get_version_status))
        .route("/dsh/update", post(handlers::dsh::update))
        .route("/dsh/revert", post(handlers::dsh::revert))
        .route("/dsh/uninstall", post(handlers::dsh::uninstall))
        .route("/dsh/reinstall", post(handlers::dsh::reinstall))
        .route("/dsh/version-catalog", post(handlers::dsh::get_version_catalog))
        .route("/dsh/install-version", post(handlers::dsh::install_version))
        .route("/dsh/version-task", post(handlers::dsh::get_version_task))
        .route("/dsh/cancel-version-task", post(handlers::dsh::cancel_version_task))
        .route("/dsh/source-status", post(handlers::dsh::get_source_status))
        .route("/dsh/settings-snapshot", post(handlers::dsh::get_settings_snapshot))
        .route("/dsh/running", post(handlers::dsh::get_running))
        .route("/dsh/source-config", post(handlers::dsh::save_source_config))
        .route("/dsh/test-source", post(handlers::dsh::test_source))
        // OpenCode CLI harness domain (通用 harness 版本内核)
        .route("/opencode/get-version-status", post(handlers::harness::get_version_status))
        .route("/opencode/version-catalog", post(handlers::harness::get_version_catalog))
        .route("/opencode/install-version", post(handlers::harness::install_version))
        .route("/opencode/update", post(handlers::harness::update))
        .route("/opencode/revert", post(handlers::harness::revert))
        .route("/opencode/uninstall", post(handlers::harness::uninstall))
        .route("/opencode/reinstall", post(handlers::harness::reinstall))
        .route("/opencode/version-task", post(handlers::harness::get_version_task))
        .route("/opencode/cancel-version-task", post(handlers::harness::cancel_version_task))
        .route("/opencode/source-status", post(handlers::harness::get_source_status))
        .route("/opencode/version-source", post(handlers::harness::save_version_source))
        .route("/opencode/isolated-session-db", post(handlers::harness::save_isolated_session_db))
        // Env domain (Task 11 — environment dependencies status + installs)
        .route("/env/status", get(handlers::env::status))
        .route("/env/install", post(handlers::env::install))
        .route("/env/uninstall", post(handlers::env::uninstall))
        .route("/env/select-source", post(handlers::env::select_source))
        .route("/env/set-custom-path", post(handlers::env::set_custom_path))
        .route("/env/recheck", post(handlers::env::recheck))
        .route("/env/wsl-detect", post(handlers::env::wsl_detect))
        // CI / GitHub domain
        .route("/ci/status", post(handlers::ci::get_status))
        .route("/ci/status-without-token", post(handlers::ci::get_status_without_token))
        .route("/ci/access-token", post(handlers::ci::set_access_token))
        .route("/ci/access-token/clear", post(handlers::ci::clear_access_token))
        .route("/ci/access-token/has", post(handlers::ci::has_access_token))
        .route("/ci/job-logs", post(handlers::ci::get_job_logs))
        // Workspace-sidebar domain
        .route("/sidebar/list", post(handlers::workspace_sidebar::list_recent))
        .route("/sidebar/reorder", post(handlers::workspace_sidebar::reorder))
        .route("/sidebar/remove", post(handlers::workspace_sidebar::remove_from_sidebar))
        // Workspace-git domain
        .route("/workspace/git/status", post(handlers::workspace_git::get_git_status))
        .route("/workspace/git/init", post(handlers::workspace_git::init_git_repo))
        .route("/workspace/git/branches", post(handlers::workspace_git::list_git_branches))
        .route("/workspace/git/switch", post(handlers::workspace_git::switch_git_branch))
        .route("/workspace/git/create", post(handlers::workspace_git::create_git_branch))
        .route("/workspace/git/worktrees", post(handlers::workspace_git::list_worktrees))
        .route("/workspace/git/worktree-ensure", post(handlers::workspace_git::ensure_worktree))
        .route("/workspace/git/worktree-remove", post(handlers::workspace_git::remove_worktree))
        .route("/workspace/git/worktree-prune", post(handlers::workspace_git::prune_worktrees))
        .route("/workspace/git/stage", post(handlers::workspace_git::git_stage_file))
        .route("/workspace/git/unstage", post(handlers::workspace_git::git_unstage_file))
        .route("/workspace/git/discard", post(handlers::workspace_git::git_discard_file))
        .route("/workspace/git/stage-all", post(handlers::workspace_git::git_stage_all))
        .route("/workspace/git/unstage-all", post(handlers::workspace_git::git_unstage_all))
        .route("/workspace/git/discard-all", post(handlers::workspace_git::git_discard_all))
        .route("/workspace/git/commit", post(handlers::workspace_git::git_commit))
        .route("/workspace/git/push", post(handlers::workspace_git::git_push))
        .route("/workspace/git/pull", post(handlers::workspace_git::git_pull))
        // Workspace-git-visualization domain
        .route("/workspace/git-vis/commit-stats", post(handlers::workspace_git_vis::commit_stats))
        .route(
            "/workspace/git-vis/first-commit-year",
            post(handlers::workspace_git_vis::first_commit_year),
        )
        .route(
            "/workspace/git-vis/code-evolution",
            post(handlers::workspace_git_vis::code_evolution),
        )
        .route(
            "/workspace/git-vis/contributor-modules",
            post(handlers::workspace_git_vis::contributor_modules),
        )
        .route("/workspace/git-vis/branch-graph", post(handlers::workspace_git_vis::branch_graph))
        .route(
            "/workspace/git-vis/branch-label-state",
            get(handlers::workspace_git_vis::get_branch_label_state)
                .post(handlers::workspace_git_vis::set_branch_label_state),
        )
        .route("/workspace/git-vis/file-hotspots", post(handlers::workspace_git_vis::file_hotspots))
        // Storage domain (Plan C Task 2 — browser-mode mirror of the shell
        // storage commands; B5: no `/storage/restart-backend`, adl-server never
        // restarts itself).
        .route("/storage/status", post(handlers::storage::status))
        .route("/storage/scan-foreign", post(handlers::storage::scan_foreign))
        .route("/storage/preflight", post(handlers::storage::preflight))
        .route("/storage/set-paths", post(handlers::storage::set_paths))
        .route("/storage/cancel-pending", post(handlers::storage::cancel_pending))
        .route("/storage/tree-cache/stats", post(handlers::storage::tree_cache_stats))
        .route("/storage/tree-cache/options", post(handlers::storage::tree_cache_options))
        .route("/storage/tree-cache/clear", post(handlers::storage::tree_cache_clear))
        // PTY WebSocket domain
        .route("/pty", get(crate::pty_ws::ws_handler))
        // Workspace event stream (file watcher push)
        .route("/ws/workspace", get(crate::ws_workspace::ws_handler))
        .layer(middleware::from_fn(cors_layer))
}
