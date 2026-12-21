pub mod builtin_plugins;
pub mod engine;
pub(crate) mod env_path;
pub mod git_vis_branch_label_state;
pub mod git_vis_cache;
pub mod handlers;
pub mod ipc;
pub mod pty_ws;
pub mod router;
pub mod state;
pub mod terminal_engine;
pub(crate) mod workspace_scoped_state;
pub(crate) mod workspace_watch;
pub mod ws_workspace;

#[cfg(test)]
pub mod test_util;

pub use state::ServerState;
