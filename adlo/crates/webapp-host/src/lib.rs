use std::time::Duration;

use adl_errors::AppError;

pub use port::pick_free_port;

/// 进程句柄收敛至 hosted（与 env 侧共用同一实现；字段同名，调用方零改）。
pub use adl_hosted::HostedProcess;

/// 共享 proc-host 接口转发：端口探测 / URL 脱敏落在 `adl_hosted::proc_host`
/// （本 crate 不再保留副本），server/dsh 消费方从本 crate 取得同一函数。
pub use adl_hosted::proc_host::{check_port_fast, redact_url_for_log};

pub mod port;

/// dsh web profile 默认监听端口（`@deepseek-ai/dsh` 启动时不传 `--port` 的默认值）。
pub const DSH_DEFAULT_PORT: u16 = 3080;

/// 本地 Web 应用在 stdout 打印真实入口 URL 的行标记（通用层）。
/// dsh 0.2.x 起打印 `dsh web: http://127.0.0.1:3080/?token=xxx (LAN: …)`；
/// 未来其它智能体站点若同样打印认证 URL，只需新增各自的 marker 常量并通过
/// `adl_hosted::spawn_with_marker` 复用同一条捕获管线，无需复制实现。
pub const DSH_URL_MARKER: &str = "dsh web:";

/// dsh 0.2.3+ 的 host gate 401 页面标题与 token 登录提示。
/// 当前实现同时要求两者出现，避免仅凭通用标题 “Connect to this Host” 误判。
const DSH_AUTH_REQUIRED_TITLE: &str = "Connect to this Host";
const DSH_AUTH_REQUIRED_TOKEN_HINT: &str = "Enter a login token or link";

/// 判断 401 正文是否为“需认证，先打开打印出的 URL”的 dsh 指纹。
/// 调用方（如运行态探测）据此把“进程在运行但需认证”与“进程未运行”区分开，
/// 避免误判未运行而重复 spawn 撞上 `EADDRINUSE`。
pub fn is_auth_required_body(body: &str) -> bool {
    body.contains(DSH_AUTH_REQUIRED_TITLE) && body.contains(DSH_AUTH_REQUIRED_TOKEN_HINT)
}

/// 系统 dsh 候选端口顺序：默认端口 3080 优先，临时空闲端口兜底（保留既有顺序）。
fn wait_ready_ports(
    pick_free: impl FnOnce() -> Result<u16, AppError>,
) -> Result<Vec<u16>, AppError> {
    Ok(vec![DSH_DEFAULT_PORT, pick_free()?])
}

/// 宿主 node 直启候选端口顺序：临时空闲端口优先，默认端口兜底（保留既有 R1 口径）。
fn node_direct_ports(
    pick_free: impl FnOnce() -> Result<u16, AppError>,
) -> Result<Vec<u16>, AppError> {
    Ok(vec![pick_free()?, DSH_DEFAULT_PORT])
}

/// 系统 dsh 拉起：默认端口 3080 优先、临时空闲端口兜底的顺序探测就绪；
/// 需认证应用打印真实入口 URL 后等待并以其作为 `HostedProcess.url`。
/// 管线（spawn/URL 捕获/脱敏/Windows `.cmd` 兜底/就绪探针）由
/// `adl_hosted::spawn_with_marker` 提供；超时杀子进程返回 Timeout，spawn 失败返回 Io。
pub async fn spawn_and_wait_ready(
    program: &str,
    args: &[String],
    timeout: Duration,
) -> Result<HostedProcess, AppError> {
    let ports = wait_ready_ports(pick_free_port)?;
    adl_hosted::spawn_with_marker(program, args, DSH_URL_MARKER, &ports, timeout).await
}

/// 直接通过 node.js 启动 dsh（使用内置包路径）。
///
/// 与 `spawn_and_wait_ready` 共用 `adl_hosted::spawn_with_marker` 管线；候选端口为
/// 「空闲端口 + 默认端口」（dsh 受 loopback patch 约束恒绑 3080，空闲端口为兜底）。
pub async fn spawn_node_direct(
    node_bin: &str,
    script_path: &str,
    extra_args: &[String],
    timeout: Duration,
) -> Result<HostedProcess, AppError> {
    let mut args = vec![script_path.to_string()];
    args.extend_from_slice(extra_args);
    let ports = node_direct_ports(pick_free_port)?;
    adl_hosted::spawn_with_marker(node_bin, &args, DSH_URL_MARKER, &ports, timeout).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosted_process_fields_exist() {
        let _ = std::mem::size_of::<HostedProcess>();
    }

    /// helper 级断言：生产入口 `spawn_and_wait_ready` 直接调用 `wait_ready_ports`
    /// 与 `pick_free_port`，此处锁定它产出的候选端口顺序及取端口错误传播。
    #[test]
    fn wait_ready_ports_orders_default_port_before_free_port() {
        let ports = wait_ready_ports(|| Ok(41234)).expect("ports should resolve");
        assert_eq!(ports, vec![DSH_DEFAULT_PORT, 41234]);
        assert!(
            wait_ready_ports(|| Err(AppError::Io("no free port".into()))).is_err(),
            "picker error must propagate"
        );
    }

    /// helper 级断言：生产入口 `spawn_node_direct` 直接调用 `node_direct_ports`
    /// 与 `pick_free_port`，此处锁定它产出的候选端口顺序及取端口错误传播。
    #[test]
    fn node_direct_ports_orders_free_port_before_default_port() {
        let ports = node_direct_ports(|| Ok(41235)).expect("ports should resolve");
        assert_eq!(ports, vec![41235, DSH_DEFAULT_PORT]);
        assert!(
            node_direct_ports(|| Err(AppError::Io("no free port".into()))).is_err(),
            "picker error must propagate"
        );
    }

    #[test]
    fn is_auth_required_body_matches_known_fingerprints() {
        // dsh 0.2.3+ host gate: 标题 + token 输入提示同时出现才认作鉴权页。
        assert!(is_auth_required_body(
            r#"<title>Connect to this Host</title><body><label for="token">Enter a login token or link</label></body>"#
        ));
        assert!(!is_auth_required_body(
            r#"<title>Connect to this Host</title><body>some other page</body>"#
        ));
        // 不兼容旧版 dsh 401 文案。
        assert!(!is_auth_required_body(
            "dsh web authentication required; reopen the URL printed by dsh web."
        ));
        assert!(!is_auth_required_body("hello world"));
        assert!(!is_auth_required_body(""));
    }
}
