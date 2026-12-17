use std::time::Duration;

use adl_errors::AppError;

pub use port::pick_free_port;

/// 进程句柄收敛至 hosted（与 env 侧共用同一实现；字段同名，调用方零改）。
pub use adl_hosted::HostedProcess;

/// 共享 proc-host 接口转发：端口探测 / URL 脱敏 / launch URL 提取落在
/// `adl_hosted::proc_host`（本 crate 不再保留副本），adl-webapp-host 的
/// server/harness 消费方仍从本 crate 取得同一函数。
pub use adl_hosted::proc_host::{check_port_fast, extract_launch_url, redact_url_for_log};

pub mod port;

/// dsh web profile 默认监听端口（`@deepseek-ai/dsh` 启动时不传 `--port` 的默认值）。
pub const DSH_DEFAULT_PORT: u16 = 3080;

/// 本地 Web 应用在 stdout 打印真实入口 URL 的行标记（通用层）。
/// dsh 0.2.x 起打印 `dsh web: http://127.0.0.1:3080/?token=xxx (LAN: …)`；
/// 未来其它智能体站点若同样打印认证 URL，只需新增各自的 marker 常量并复用
/// `extract_launch_url`，无需复制捕获管线。
pub const DSH_URL_MARKER: &str = "dsh web:";

/// 需要认证的本地 Web 应用在裸 `/` 上返回的 401 指纹（通用层）。
/// 当前仅 dsh（`dsh-client-connection` 的 `writeUnauthorized`）；
/// 未来其它站点新增指纹时追加到 `is_auth_required_body` 的匹配表即可。
pub const DSH_AUTH_REQUIRED_BODY: &str = "dsh web authentication required";

/// 判断 401 正文是否为“需认证，先打开打印出的 URL”的已知本地应用指纹。
/// 调用方（如运行态探测）据此把“进程在运行但需认证”与“进程未运行”区分开，
/// 避免误判未运行而重复 spawn 撞上 `EADDRINUSE`。
pub fn is_auth_required_body(body: &str) -> bool {
    body.contains(DSH_AUTH_REQUIRED_BODY)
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
    use adl_hosted::proc_host::{is_loopback_url, redact_secret_params};

    #[test]
    fn hosted_process_fields_exist() {
        let _ = std::mem::size_of::<HostedProcess>();
    }

    #[tokio::test]
    async fn check_port_fast_true_when_listening_and_false_when_refused() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let live = listener.local_addr().expect("local_addr").port();
        assert!(check_port_fast(live).await, "listening port should read live");
        let refused_listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let refused = refused_listener.local_addr().expect("local_addr").port();
        drop(refused_listener);
        assert!(!check_port_fast(refused).await, "refused port must not read live");
    }

    #[test]
    fn spawn_and_wait_ready_probes_default_port_before_free_port() {
        let ports = wait_ready_ports(|| Ok(41234)).expect("ports should resolve");
        assert_eq!(ports, vec![DSH_DEFAULT_PORT, 41234]);
        assert!(
            wait_ready_ports(|| Err(AppError::Io("no free port".into()))).is_err(),
            "picker error must propagate"
        );
    }

    #[test]
    fn spawn_node_direct_keeps_free_port_before_default_port() {
        let ports = node_direct_ports(|| Ok(41235)).expect("ports should resolve");
        assert_eq!(ports, vec![41235, DSH_DEFAULT_PORT]);
        assert!(
            node_direct_ports(|| Err(AppError::Io("no free port".into()))).is_err(),
            "picker error must propagate"
        );
    }

    #[test]
    fn extract_launch_url_parses_dsh_authenticated_url() {
        let line = "dsh web: http://127.0.0.1:3080/?token=abc123 (LAN: http://192.168.1.2:3080/?token=abc123)";
        assert_eq!(
            extract_launch_url(line, DSH_URL_MARKER).as_deref(),
            Some("http://127.0.0.1:3080/?token=abc123")
        );
    }

    #[test]
    fn extract_launch_url_supports_other_markers() {
        let line = "agent web: https://127.0.0.1:4099/?auth=xyz";
        assert_eq!(
            extract_launch_url(line, "agent web:").as_deref(),
            Some("https://127.0.0.1:4099/?auth=xyz")
        );
        // marker 不匹配时不误解析
        assert!(extract_launch_url(line, DSH_URL_MARKER).is_none());
    }

    #[test]
    fn extract_launch_url_returns_none_without_marker_or_url() {
        assert!(extract_launch_url("http://127.0.0.1:3080/?token=abc", DSH_URL_MARKER).is_none());
        assert!(extract_launch_url("dsh web: startup failed", DSH_URL_MARKER).is_none());
        assert!(extract_launch_url("", DSH_URL_MARKER).is_none());
    }

    #[test]
    fn extract_launch_url_prefers_loopback_over_lan() {
        // LAN 在前、loopback 在后也应选中 loopback（dsh 实际先打印 loopback，此处覆盖顺序变化）。
        let line =
            "dsh web: http://192.168.1.2:3080/?token=x (loopback http://127.0.0.1:3080/?token=x)";
        assert_eq!(
            extract_launch_url(line, DSH_URL_MARKER).as_deref(),
            Some("http://127.0.0.1:3080/?token=x")
        );
        // 无 loopback 时回退首个 URL。
        let line = "dsh web: http://10.0.0.5:3080/";
        assert_eq!(
            extract_launch_url(line, DSH_URL_MARKER).as_deref(),
            Some("http://10.0.0.5:3080/")
        );
    }

    #[test]
    fn extract_launch_url_trims_punctuation_and_brackets() {
        let line = "dsh web: <http://127.0.0.1:3080/?token=abc123>,";
        assert_eq!(
            extract_launch_url(line, DSH_URL_MARKER).as_deref(),
            Some("http://127.0.0.1:3080/?token=abc123")
        );
        let line = "dsh web: “http://127.0.0.1:3080/?token=abc”。";
        assert_eq!(
            extract_launch_url(line, DSH_URL_MARKER).as_deref(),
            Some("http://127.0.0.1:3080/?token=abc")
        );
    }

    #[test]
    fn redact_url_for_log_strips_query_and_fragment() {
        assert_eq!(
            redact_url_for_log("http://127.0.0.1:3080/?token=abc123&key=xyz"),
            "http://127.0.0.1:3080/"
        );
        assert_eq!(
            redact_url_for_log("http://127.0.0.1:3080/?token=abc#frag"),
            "http://127.0.0.1:3080/"
        );
        // 裸地址原样返回（仅去尾随标点）。
        assert_eq!(redact_url_for_log("http://127.0.0.1:3080/."), "http://127.0.0.1:3080/");
    }

    #[test]
    fn redacts_all_sensitive_params_in_log_lines() {
        assert_eq!(
            redact_secret_params("dsh web: http://127.0.0.1:3080/?token=abc123 (LAN: x)"),
            "dsh web: http://127.0.0.1:3080/?token=<redacted> (LAN: x)"
        );
        let line = "dsh web: http://127.0.0.1:3080/?token=abc&key=xyz&secret=s&password=p&authorization=a (LAN: x)";
        assert_eq!(
            redact_secret_params(line),
            "dsh web: http://127.0.0.1:3080/?token=<redacted>&key=<redacted>&secret=<redacted>&password=<redacted>&authorization=<redacted> (LAN: x)"
        );
        // 无敏感参数行原文返回。
        assert_eq!(redact_secret_params("listening on 3080"), "listening on 3080");
    }

    #[test]
    fn is_auth_required_body_matches_known_fingerprints() {
        assert!(is_auth_required_body(
            "dsh web authentication required; reopen the URL printed by dsh web."
        ));
        assert!(!is_auth_required_body("hello world"));
        assert!(!is_auth_required_body(""));
    }

    #[test]
    fn is_loopback_url_handles_bracket_and_port_forms() {
        // R1 复审回归：localhost:port 与 [::1]:port 曾被误判为非 loopback。
        for url in [
            "http://127.0.0.1:3080/",
            "http://127.0.0.1/",
            "http://localhost:3080/?token=x",
            "http://LOCALHOST:3080/",
            "http://[::1]:3080/",
            "http://[::1]/",
            "http://user:pw@127.0.0.1:3080/",
            "http://127.0.0.2:1/",
        ] {
            assert!(is_loopback_url(url), "{url}");
        }
        for url in [
            "http://192.168.1.10:3080/",
            "http://example.com:3080/",
            "http://[2001:db8::1]:3080/",
            "not a url",
        ] {
            assert!(!is_loopback_url(url), "{url}");
        }
    }
}
